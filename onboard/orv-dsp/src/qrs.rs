//! Detector de complejos QRS en flujo, basado en Pan & Tompkins (1985).
//!
//! Etapas: paso banda 5–15 Hz → derivada de 5 puntos → cuadrado →
//! integración en ventana móvil de 150 ms → detección de picos con umbrales
//! adaptativos, periodo refractario y búsqueda hacia atrás (*searchback*)
//! para latidos perdidos.
//!
//! Referencia: J. Pan, W. J. Tompkins, "A Real-Time QRS Detection Algorithm",
//! IEEE Trans. Biomed. Eng., BME-32(3), 1985.

use crate::biquad::Biquad;

/// Capacidad del búfer de la ventana de integración (≥ 150 ms a 1 kHz).
const MWI_CAP: usize = 256;
/// Capacidad del historial de señal filtrada (≥ 200 ms a 1 kHz).
const HIST_CAP: usize = 512;

/// Frecuencias de muestreo admitidas.
pub const FS_MIN: f32 = 100.0;
/// Frecuencias de muestreo admitidas.
pub const FS_MAX: f32 = 1000.0;

/// Error de configuración del detector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrsConfigError {
    /// Frecuencia de muestreo fuera de `FS_MIN..=FS_MAX` o no finita.
    UnsupportedSampleRate,
}

/// Detector de QRS. Entrada: ECG en mV, muestra a muestra.
/// Salida: índice de muestra del pico R detectado (con retardo).
#[derive(Debug, Clone)]
pub struct QrsDetector {
    hp: Biquad,
    lp: Biquad,
    /// x[n-1..n-4] de la entrada a la derivada.
    deriv_hist: [f32; 4],

    mwi_buf: [f32; MWI_CAP],
    mwi_len: usize,
    mwi_pos: usize,
    mwi_sum: f64,

    /// Valor absoluto de la señal filtrada, para localizar el pico R.
    bp_hist: [f32; HIST_CAP],

    /// Índice de la muestra actual.
    n: u64,
    prev_mwi: f32,
    rising: bool,

    learning_until: u64,
    learn_max: f32,
    learn_sum: f64,
    learn_count: u32,

    spki: f32,
    npki: f32,
    last_qrs: Option<u64>,
    rr_avg: Option<f32>,

    refractory: u64,
    /// Ventana tras un QRS en la que se aplica la discriminación de onda T.
    t_wave_window: u64,
    /// Valor del pico MWI del último QRS aceptado.
    last_qrs_peak: f32,
    /// Ventana de búsqueda del pico R hacia atrás desde el pico de la MWI.
    r_search: u64,
    /// Retardo de grupo aproximado del paso banda, en muestras.
    group_delay: u64,
    /// Mejor candidato por debajo del umbral, para el *searchback*:
    /// (índice R estimado, valor del pico MWI).
    candidate: Option<(u64, f32)>,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "conversiones entre tiempo (s) y muestras; rangos acotados por FS_MAX"
)]
impl QrsDetector {
    /// Crea un detector para la frecuencia de muestreo `fs` (Hz).
    ///
    /// # Errors
    /// [`QrsConfigError::UnsupportedSampleRate`] si `fs` no está en
    /// `FS_MIN..=FS_MAX`.
    pub fn new(fs: f32) -> Result<Self, QrsConfigError> {
        if !fs.is_finite() || !(FS_MIN..=FS_MAX).contains(&fs) {
            return Err(QrsConfigError::UnsupportedSampleRate);
        }
        let samples = |secs: f32| libm::roundf(secs * fs) as u64;
        Ok(Self {
            hp: Biquad::highpass(5.0, fs),
            lp: Biquad::lowpass(15.0, fs),
            deriv_hist: [0.0; 4],
            mwi_buf: [0.0; MWI_CAP],
            mwi_len: samples(0.150).max(1) as usize,
            mwi_pos: 0,
            mwi_sum: 0.0,
            bp_hist: [0.0; HIST_CAP],
            n: 0,
            prev_mwi: 0.0,
            rising: false,
            learning_until: samples(2.0),
            learn_max: 0.0,
            learn_sum: 0.0,
            learn_count: 0,
            spki: 0.0,
            npki: 0.0,
            last_qrs: None,
            rr_avg: None,
            refractory: samples(0.200),
            t_wave_window: samples(0.360),
            last_qrs_peak: 0.0,
            r_search: samples(0.200),
            group_delay: samples(0.010),
            candidate: None,
        })
    }

    /// Procesa una muestra de ECG (mV). Devuelve `Some(índice)` cuando
    /// confirma un latido; el índice apunta al pico R estimado.
    pub fn push(&mut self, x: f32) -> Option<u64> {
        let x = if x.is_finite() { x } else { 0.0 };

        // 1. Paso banda.
        let bp = self.lp.process(self.hp.process(x));
        if let Some(slot) = self.bp_hist.get_mut(self.n as usize % HIST_CAP) {
            *slot = bp.abs();
        }

        // 2. Derivada de 5 puntos: (2x[n] + x[n-1] - x[n-3] - 2x[n-4]) / 8.
        let [d1, d2, d3, d4] = self.deriv_hist;
        let der = (2.0 * bp + d1 - d3 - 2.0 * d4) / 8.0;
        self.deriv_hist = [bp, d1, d2, d3];

        // 3. Cuadrado y 4. integración en ventana móvil.
        let sq = der * der;
        if let Some(old) = self.mwi_buf.get_mut(self.mwi_pos) {
            self.mwi_sum += f64::from(sq) - f64::from(*old);
            *old = sq;
        }
        self.mwi_pos = (self.mwi_pos + 1) % self.mwi_len;
        let mwi = (self.mwi_sum.max(0.0) / self.mwi_len as f64) as f32;

        let mut beat = None;

        // 5. Detección de picos en la MWI.
        if mwi < self.prev_mwi && self.rising {
            beat = self.on_peak(self.n.saturating_sub(1), self.prev_mwi);
        }
        if mwi > self.prev_mwi {
            self.rising = true;
        } else if mwi < self.prev_mwi {
            self.rising = false;
        }
        self.prev_mwi = mwi;

        if self.n < self.learning_until {
            self.learn_sum += f64::from(mwi);
            self.learn_count += 1;
        }

        // 6. Searchback: si pasa 1,66 × RR medio sin latido, aceptar el mejor
        //    candidato que superó la mitad del umbral.
        if beat.is_none() {
            beat = self.searchback();
        }

        self.n += 1;
        beat
    }

    fn threshold(&self) -> f32 {
        self.npki + 0.25 * (self.spki - self.npki)
    }

    fn on_peak(&mut self, p: u64, v: f32) -> Option<u64> {
        if self.n < self.learning_until {
            self.learn_max = self.learn_max.max(v);
            return None;
        }
        if self.learn_count > 0 {
            // Fin del aprendizaje (una sola vez).
            self.spki = self.learn_max / 3.0;
            self.npki = (self.learn_sum / f64::from(self.learn_count)) as f32 / 2.0;
            self.learn_count = 0;
        }

        if let Some(last) = self.last_qrs
            && p.saturating_sub(last) < self.refractory
        {
            return None;
        }

        let r = self.locate_r(p);

        // Discriminación de onda T: un pico < 360 ms tras el QRS con menos de
        // el 30 % de la energía de ese QRS se trata como ruido. (Valor ajustado
        // en MIT-BIH: compromiso entre +P en 105/233 y Se en 210.)
        if let Some(last) = self.last_qrs
            && (r.saturating_sub(last) as f32)
                < (self.t_wave_window as f32).min(0.6 * self.rr_avg.unwrap_or(f32::MAX))
            && v < 0.3 * self.last_qrs_peak
        {
            self.npki = 0.125 * v + 0.875 * self.npki;
            return None;
        }

        if v > self.threshold() {
            // Un artefacto enorme no debe disparar el umbral y "cegar" el
            // detector durante segundos: se limita su peso.
            let v_eff = if self.spki > 0.0 {
                v.min(3.0 * self.spki)
            } else {
                v
            };
            self.spki = 0.125 * v_eff + 0.875 * self.spki;
            self.last_qrs_peak = v_eff;
            return Some(self.accept(r));
        }
        self.npki = 0.125 * v + 0.875 * self.npki;
        if v > 0.5 * self.threshold() && self.candidate.is_none_or(|(_, cv)| v > cv) {
            self.candidate = Some((r, v));
        }
        None
    }

    fn searchback(&mut self) -> Option<u64> {
        let (last, rr) = (self.last_qrs?, self.rr_avg?);
        if (self.n.saturating_sub(last) as f32) <= 1.66 * rr {
            return None;
        }
        let (r, v) = self.candidate.take()?;
        if r <= last {
            return None;
        }
        self.spki = 0.25 * v + 0.75 * self.spki;
        self.last_qrs_peak = v;
        Some(self.accept(r))
    }

    fn accept(&mut self, r: u64) -> u64 {
        if let Some(last) = self.last_qrs {
            let rr = r.saturating_sub(last) as f32;
            self.rr_avg = Some(self.rr_avg.map_or(rr, |avg| 0.875 * avg + 0.125 * rr));
        }
        self.last_qrs = Some(r);
        self.candidate = None;
        r
    }

    /// Busca el máximo de |señal filtrada| en la ventana previa al pico MWI.
    fn locate_r(&self, p: u64) -> u64 {
        let start = p.saturating_sub(self.r_search);
        let mut best = (p, f32::MIN);
        for i in start..=p {
            if let Some(&v) = self.bp_hist.get(i as usize % HIST_CAP)
                && v > best.1
            {
                best = (i, v);
            }
        }
        best.0.saturating_sub(self.group_delay)
    }

    /// RR medio actual en muestras, si ya hay al menos dos latidos.
    #[must_use]
    pub fn rr_average(&self) -> Option<f32> {
        self.rr_avg
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
mod tests {
    use super::*;

    /// ECG sintético: pulsos gaussianos estrechos (QRS) a `bpm` latidos/min
    /// sobre línea base que deriva lentamente.
    fn synthetic_ecg(fs: f32, bpm: f32, secs: f32) -> impl Iterator<Item = (u64, f32, bool)> {
        let period = (60.0 / bpm * fs) as u64;
        let n = (secs * fs) as u64;
        (0..n).map(move |i| {
            let phase = (i % period) as f32;
            let center = period as f32 / 2.0;
            let sigma = 0.012 * fs;
            let qrs =
                1.2 * libm::expf(-((phase - center) * (phase - center)) / (2.0 * sigma * sigma));
            let baseline = 0.3 * libm::sinf(2.0 * core::f32::consts::PI * 0.2 * i as f32 / fs);
            (i, qrs + baseline, i % period == period / 2)
        })
    }

    #[test]
    fn frecuencia_no_admitida() {
        assert!(QrsDetector::new(50.0).is_err());
        assert!(QrsDetector::new(f32::NAN).is_err());
        assert!(QrsDetector::new(360.0).is_ok());
    }

    #[test]
    fn detecta_todos_los_latidos_sinteticos() {
        let fs = 360.0;
        let mut det = QrsDetector::new(fs).unwrap();
        let mut truth = 0_u32;
        let mut found = 0_u32;
        let mut max_err = 0_u64;
        let mut last_true = 0_u64;
        for (i, x, is_r) in synthetic_ecg(fs, 72.0, 60.0) {
            if is_r && i > 3 * fs as u64 {
                truth += 1;
                last_true = i;
            }
            if let Some(r) = det.push(x)
                && r > 3 * fs as u64
            {
                found += 1;
                max_err = max_err.max(r.abs_diff(last_true));
            }
        }
        assert!(
            found.abs_diff(truth) <= 1,
            "verdad={truth} detectados={found}"
        );
        // Tolerancia de emparejamiento estándar EC57: 150 ms.
        assert!(
            max_err < (0.150 * fs) as u64,
            "error máximo {max_err} muestras"
        );
    }

    #[test]
    fn senal_plana_no_produce_latidos() {
        let mut det = QrsDetector::new(250.0).unwrap();
        let beats = (0..250 * 30).filter_map(|_| det.push(0.0)).count();
        assert_eq!(beats, 0);
    }
}
