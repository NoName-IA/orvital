//! # orv-detect
//!
//! Reglas clínicas deterministas del núcleo de ORVITAL (PLAN.md §5.2, capa 5).
//!
//! Esta primera versión vigila el ritmo cardiaco a partir de los latidos que
//! entrega `orv-dsp`:
//!
//! | Regla        | Condición                          | Nivel       |
//! |--------------|------------------------------------|-------------|
//! | `HR-ASYS`    | sin latidos durante > 4 s          | EMERGENCIA  |
//! | `HR-BRADY`   | FC media < 40 lpm                  | ADVERTENCIA |
//! | `HR-TACHY`   | FC media > 150 lpm                 | ADVERTENCIA |
//! | `HR-NORMAL`  | vuelta a 50–140 lpm tras una alerta| INFORMATIVO |
//!
//! Salir de una alarma exige superar el umbral con 10 lpm de histéresis.
//! Las alertas solo se emiten al **cambiar** de estado (no se repiten en cada
//! latido), para evitar la fatiga por alarmas (IEC 60601-1-8).
//!
//! Pendiente (fase F3): índice de calidad de señal, línea base personal y
//! confirmación por PPG antes de declarar asistolia.

#![no_std]

use orv_core::AlertLevel;

/// Número de intervalos RR promediados para la FC.
const RR_WINDOW: usize = 8;

/// Umbrales de las reglas de ritmo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RhythmThresholds {
    /// Segundos sin latido para declarar asistolia.
    pub asystole_s: f32,
    /// FC por debajo de la cual hay bradicardia (lpm).
    pub brady_bpm: f32,
    /// FC por encima de la cual hay taquicardia (lpm).
    pub tachy_bpm: f32,
    /// Histéresis (lpm): para salir de bradicardia/taquicardia la FC debe
    /// volver a superar el umbral por este margen. Evita alarmas
    /// intermitentes cuando la FC ronda el límite.
    pub hysteresis_bpm: f32,
}

impl Default for RhythmThresholds {
    fn default() -> Self {
        Self {
            asystole_s: 4.0,
            brady_bpm: 40.0,
            tachy_bpm: 150.0,
            hysteresis_bpm: 10.0,
        }
    }
}

/// Estado del ritmo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RhythmState {
    /// Aún no hay suficientes latidos.
    Learning,
    /// FC dentro de límites.
    Normal,
    /// Bradicardia.
    Bradycardia,
    /// Taquicardia.
    Tachycardia,
    /// Asistolia.
    Asystole,
}

/// Alerta generada por una regla. Contiene todo lo necesario para explicarla
/// (ORV-FR-004).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alert {
    /// Nivel.
    pub level: AlertLevel,
    /// Identificador de la regla que la disparó.
    pub rule: &'static str,
    /// Muestra en la que se disparó.
    pub at_sample: u64,
    /// Valor que la disparó (lpm, o segundos sin latido para asistolia).
    pub value: f32,
    /// Estado al que se pasa.
    pub state: RhythmState,
}

/// Monitor de ritmo cardiaco.
#[derive(Debug, Clone)]
pub struct RhythmMonitor {
    fs: f32,
    th: RhythmThresholds,
    last_beat: Option<u64>,
    rr: [f32; RR_WINDOW],
    rr_count: usize,
    rr_pos: usize,
    state: RhythmState,
}

#[allow(clippy::cast_precision_loss, reason = "índices de muestra a segundos")]
impl RhythmMonitor {
    /// Crea un monitor para `fs` Hz con los umbrales dados.
    #[must_use]
    pub fn new(fs: f32, th: RhythmThresholds) -> Self {
        Self {
            fs,
            th,
            last_beat: None,
            rr: [0.0; RR_WINDOW],
            rr_count: 0,
            rr_pos: 0,
            state: RhythmState::Learning,
        }
    }

    /// Estado actual.
    #[must_use]
    pub fn state(&self) -> RhythmState {
        self.state
    }

    /// FC media actual en lpm, si hay suficientes latidos.
    #[must_use]
    pub fn heart_rate(&self) -> Option<f32> {
        if self.rr_count < 2 {
            return None;
        }
        let n = self.rr_count.min(RR_WINDOW);
        let sum: f32 = self.rr.iter().take(n).sum();
        let mean_s = sum / n as f32;
        (mean_s > 0.0).then(|| 60.0 / mean_s)
    }

    /// Registra un latido en la muestra `idx`.
    pub fn on_beat(&mut self, idx: u64) -> Option<Alert> {
        if let Some(last) = self.last_beat
            && idx > last
        {
            let rr_s = (idx - last) as f32 / self.fs;
            if let Some(slot) = self.rr.get_mut(self.rr_pos) {
                *slot = rr_s;
            }
            self.rr_pos = (self.rr_pos + 1) % RR_WINDOW;
            self.rr_count = self.rr_count.saturating_add(1);
        }
        self.last_beat = Some(idx);

        let hr = self.heart_rate()?;
        // Con histéresis: el umbral para *seguir* en alarma es más laxo que
        // el umbral para *entrar*.
        let h = self.th.hysteresis_bpm;
        let brady_limit = match self.state {
            RhythmState::Bradycardia => self.th.brady_bpm + h,
            _ => self.th.brady_bpm,
        };
        let tachy_limit = match self.state {
            RhythmState::Tachycardia => self.th.tachy_bpm - h,
            _ => self.th.tachy_bpm,
        };
        let (next, level, rule) = if hr < brady_limit {
            (RhythmState::Bradycardia, AlertLevel::Warning, "HR-BRADY")
        } else if hr > tachy_limit {
            (RhythmState::Tachycardia, AlertLevel::Warning, "HR-TACHY")
        } else {
            (RhythmState::Normal, AlertLevel::Info, "HR-NORMAL")
        };
        self.transition(next, level, rule, idx, hr)
    }

    /// Se llama en cada muestra (o periódicamente) para vigilar la asistolia.
    pub fn on_tick(&mut self, now: u64) -> Option<Alert> {
        let last = self.last_beat?;
        let silent_s = now.saturating_sub(last) as f32 / self.fs;
        if silent_s > self.th.asystole_s {
            // Tras una asistolia, la FC previa ya no es válida.
            self.rr_count = 0;
            return self.transition(
                RhythmState::Asystole,
                AlertLevel::Emergency,
                "HR-ASYS",
                now,
                silent_s,
            );
        }
        None
    }

    fn transition(
        &mut self,
        next: RhythmState,
        level: AlertLevel,
        rule: &'static str,
        at: u64,
        value: f32,
    ) -> Option<Alert> {
        let prev = self.state;
        if next == prev {
            return None;
        }
        self.state = next;
        // Pasar de "aprendiendo" a normal no merece alerta.
        if prev == RhythmState::Learning && next == RhythmState::Normal {
            return None;
        }
        Some(Alert {
            level,
            rule,
            at_sample: at,
            value,
            state: next,
        })
    }
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod tests {
    use super::*;

    const FS: f32 = 360.0;

    fn feed(m: &mut RhythmMonitor, bpm: f32, beats: u32, start: u64) -> (u64, Option<Alert>) {
        let step = (60.0 / bpm * FS) as u64;
        let mut t = start;
        let mut last = None;
        for _ in 0..beats {
            if let Some(a) = m.on_beat(t) {
                last = Some(a);
            }
            t += step;
        }
        (t, last)
    }

    #[test]
    fn ritmo_normal_sin_alertas() {
        let mut m = RhythmMonitor::new(FS, RhythmThresholds::default());
        let (_, a) = feed(&mut m, 72.0, 20, 0);
        assert_eq!(a, None);
        assert_eq!(m.state(), RhythmState::Normal);
        let hr = m.heart_rate().unwrap();
        assert!((hr - 72.0).abs() < 1.0, "FC = {hr}");
    }

    #[test]
    fn taquicardia_y_recuperacion() {
        let mut m = RhythmMonitor::new(FS, RhythmThresholds::default());
        let (t, _) = feed(&mut m, 72.0, 10, 0);
        let (t, a) = feed(&mut m, 180.0, 20, t);
        assert_eq!(a.map(|a| a.rule), Some("HR-TACHY"));
        let (_, a) = feed(&mut m, 72.0, 20, t);
        assert_eq!(a.map(|a| a.rule), Some("HR-NORMAL"));
    }

    #[test]
    fn histeresis_evita_alarmas_intermitentes() {
        let mut m = RhythmMonitor::new(FS, RhythmThresholds::default());
        let (t, _) = feed(&mut m, 72.0, 10, 0);
        let (t, a) = feed(&mut m, 160.0, 20, t);
        assert_eq!(a.map(|a| a.rule), Some("HR-TACHY"));
        // 145 lpm: por debajo de 150 pero por encima de 140 → sigue en taquicardia.
        let (_, a) = feed(&mut m, 145.0, 20, t);
        assert_eq!(a, None);
        assert_eq!(m.state(), RhythmState::Tachycardia);
    }

    #[test]
    fn asistolia_es_emergencia_y_no_se_repite() {
        let mut m = RhythmMonitor::new(FS, RhythmThresholds::default());
        let (t, _) = feed(&mut m, 72.0, 10, 0);
        assert_eq!(m.on_tick(t + (3.0 * FS) as u64), None);
        let a = m.on_tick(t + (5.0 * FS) as u64).unwrap();
        assert_eq!(a.level, AlertLevel::Emergency);
        assert_eq!(a.rule, "HR-ASYS");
        assert_eq!(m.on_tick(t + (6.0 * FS) as u64), None);
    }
}
