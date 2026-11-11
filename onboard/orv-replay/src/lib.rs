//! # orv-replay
//!
//! Lectura de registros en formato WFDB (PhysioNet), para reproducir señales
//! clínicas reales a través del sistema.
//!
//! Soporta lo necesario para MIT-BIH Arrhythmia Database y similares:
//! - cabecera `.hea`,
//! - señal en formato **212** (dos muestras de 12 bits en 3 bytes),
//! - anotaciones en formato MIT (`.atr`).
//!
//! Especificación: <https://physionet.org/physiotools/wag/header-5.htm>,
//! `signal-5`, `annot-5`.
//!
//! Este crate es de herramientas de prueba (SIL): usa `std`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Error de lectura de un registro.
#[derive(Debug)]
pub enum WfdbError {
    /// Error de E/S al leer un archivo.
    Io(PathBuf, std::io::Error),
    /// Cabecera mal formada.
    Header(String),
    /// Formato de señal no soportado.
    UnsupportedFormat(u16),
}

impl fmt::Display for WfdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(p, e) => write!(f, "no se pudo leer {}: {e}", p.display()),
            Self::Header(m) => write!(f, "cabecera WFDB inválida: {m}"),
            Self::UnsupportedFormat(n) => write!(f, "formato de señal {n} no soportado (solo 212)"),
        }
    }
}

impl std::error::Error for WfdbError {}

/// Descripción de un canal.
#[derive(Debug, Clone, PartialEq)]
pub struct SignalSpec {
    /// Archivo de datos.
    pub file: String,
    /// Formato de almacenamiento.
    pub format: u16,
    /// Ganancia (unidades ADC por unidad física).
    pub gain: f32,
    /// Línea base en unidades ADC.
    pub baseline: i32,
    /// Unidades físicas (p. ej. `mV`).
    pub units: String,
    /// Descripción (p. ej. `MLII`).
    pub description: String,
}

/// Cabecera de un registro.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    /// Nombre del registro.
    pub name: String,
    /// Frecuencia de muestreo (Hz).
    pub fs: f32,
    /// Número de muestras por canal (si se indica).
    pub n_samples: Option<u64>,
    /// Canales.
    pub signals: Vec<SignalSpec>,
}

/// Registro completo en memoria.
#[derive(Debug, Clone)]
pub struct Record {
    /// Cabecera.
    pub header: Header,
    /// Muestras crudas (ADC) por canal.
    pub samples: Vec<Vec<i16>>,
}

impl Record {
    /// Lee `<base>.hea` y su archivo de datos. `base` es la ruta sin extensión.
    ///
    /// # Errors
    /// [`WfdbError`] si falta un archivo o el formato no es válido.
    pub fn open(base: &Path) -> Result<Self, WfdbError> {
        let hea_path = base.with_extension("hea");
        let text = fs::read_to_string(&hea_path).map_err(|e| WfdbError::Io(hea_path.clone(), e))?;
        let header = parse_header(&text)?;
        let dir = base.parent().unwrap_or_else(|| Path::new("."));

        let n_sig = header.signals.len();
        let first = header
            .signals
            .first()
            .ok_or_else(|| WfdbError::Header("sin canales".into()))?;
        if header.signals.iter().any(|s| s.format != 212) {
            return Err(WfdbError::UnsupportedFormat(
                header
                    .signals
                    .iter()
                    .map(|s| s.format)
                    .find(|&f| f != 212)
                    .unwrap_or(0),
            ));
        }
        if header.signals.iter().any(|s| s.file != first.file) {
            return Err(WfdbError::Header(
                "canales en archivos distintos no soportados".into(),
            ));
        }
        let dat_path = dir.join(&first.file);
        let bytes = fs::read(&dat_path).map_err(|e| WfdbError::Io(dat_path, e))?;
        let interleaved = decode_212(&bytes);

        let mut samples = vec![Vec::with_capacity(interleaved.len() / n_sig.max(1)); n_sig];
        for (i, v) in interleaved.into_iter().enumerate() {
            if let Some(ch) = samples.get_mut(i % n_sig) {
                ch.push(v);
            }
        }
        if let Some(n) = header.n_samples {
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            for ch in &mut samples {
                ch.truncate(n);
            }
        }
        Ok(Self { header, samples })
    }

    /// Convierte una muestra ADC del canal `ch` a unidades físicas.
    #[must_use]
    pub fn to_physical(&self, ch: usize, adc: i16) -> Option<f32> {
        let s = self.header.signals.get(ch)?;
        #[allow(clippy::cast_precision_loss, reason = "valores ADC de 12 bits")]
        Some((i32::from(adc) - s.baseline) as f32 / s.gain)
    }
}

/// Interpreta el texto de una cabecera `.hea`.
///
/// # Errors
/// [`WfdbError::Header`] si falta un campo obligatorio.
pub fn parse_header(text: &str) -> Result<Header, WfdbError> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let rec = lines
        .next()
        .ok_or_else(|| WfdbError::Header("vacía".into()))?;
    let mut f = rec.split_whitespace();
    let name = f
        .next()
        .ok_or_else(|| WfdbError::Header("sin nombre".into()))?
        .to_owned();
    let n_sig: usize = f
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| WfdbError::Header("número de canales".into()))?;
    // La frecuencia puede venir como "360" o "360/1" (frecuencia de contador).
    let fs: f32 = f
        .next()
        .and_then(|s| s.split('/').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(250.0);
    let n_samples = f.next().and_then(|s| s.parse().ok());

    let mut signals = Vec::with_capacity(n_sig);
    for _ in 0..n_sig {
        let line = lines
            .next()
            .ok_or_else(|| WfdbError::Header("faltan canales".into()))?;
        signals.push(parse_signal_line(line)?);
    }
    Ok(Header {
        name,
        fs,
        n_samples,
        signals,
    })
}

fn parse_signal_line(line: &str) -> Result<SignalSpec, WfdbError> {
    let mut f = line.split_whitespace();
    let file = f
        .next()
        .ok_or_else(|| WfdbError::Header("archivo".into()))?
        .to_owned();
    // Formato: "212", "212x2", "212:off"...
    let fmt_field = f
        .next()
        .ok_or_else(|| WfdbError::Header("formato".into()))?;
    let format: u16 = fmt_field
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| WfdbError::Header(format!("formato '{fmt_field}'")))?;

    // Ganancia: "200", "200/mV", "200(0)/mV".
    let gain_field = f.next().unwrap_or("200");
    let (gain_part, units) = match gain_field.split_once('/') {
        Some((g, u)) => (g, u.to_owned()),
        None => (gain_field, "mV".to_owned()),
    };
    let (gain_str, explicit_baseline) = match gain_part.split_once('(') {
        Some((g, b)) => (g, b.trim_end_matches(')').parse::<i32>().ok()),
        None => (gain_part, None),
    };
    let mut gain: f32 = gain_str.parse().unwrap_or(200.0);
    if gain <= 0.0 || !gain.is_finite() {
        gain = 200.0; // valor por defecto de WFDB
    }
    let _adc_res = f.next();
    let adc_zero: i32 = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let _init = f.next();
    let _checksum = f.next();
    let _block = f.next();
    let description = f.collect::<Vec<_>>().join(" ");
    Ok(SignalSpec {
        file,
        format,
        gain,
        baseline: explicit_baseline.unwrap_or(adc_zero),
        units,
        description,
    })
}

/// Decodifica formato 212: cada 3 bytes contienen dos muestras de 12 bits
/// en complemento a dos.
#[must_use]
pub fn decode_212(bytes: &[u8]) -> Vec<i16> {
    let sign = |v: u16| -> i16 {
        // Extiende el signo de 12 a 16 bits.
        let shifted = (v << 4).cast_signed();
        shifted >> 4
    };
    let mut out = Vec::with_capacity(bytes.len() / 3 * 2);
    for &[b0, b1, b2] in bytes.as_chunks::<3>().0 {
        let s0 = u16::from(b0) | (u16::from(b1 & 0x0F) << 8);
        let s1 = u16::from(b2) | (u16::from(b1 & 0xF0) << 4);
        out.push(sign(s0));
        out.push(sign(s1));
    }
    out
}

/// Anotación MIT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Annotation {
    /// Muestra.
    pub sample: u64,
    /// Código de anotación (1 = N, 5 = V, ...).
    pub code: u8,
}

impl Annotation {
    /// `true` si la anotación es un latido (según ANSI/AAMI EC57).
    #[must_use]
    pub fn is_beat(self) -> bool {
        matches!(self.code, 1..=13 | 25 | 34 | 35 | 38)
    }

    /// Símbolo de la anotación (subconjunto habitual).
    #[must_use]
    pub fn symbol(self) -> char {
        match self.code {
            1 => 'N',
            2 => 'L',
            3 => 'R',
            4 => 'a',
            5 => 'V',
            6 => 'F',
            7 => 'J',
            8 => 'A',
            9 => 'S',
            10 => 'E',
            11 => 'j',
            12 => '/',
            13 => 'Q',
            14 => '~',
            28 => '+',
            _ => '?',
        }
    }
}

/// Lee un archivo de anotaciones en formato MIT (p. ej. `100.atr`).
///
/// # Errors
/// [`WfdbError::Io`] si no se puede leer.
pub fn read_annotations(path: &Path) -> Result<Vec<Annotation>, WfdbError> {
    let bytes = fs::read(path).map_err(|e| WfdbError::Io(path.to_path_buf(), e))?;
    Ok(parse_annotations(&bytes))
}

/// Interpreta anotaciones MIT desde bytes.
#[must_use]
pub fn parse_annotations(bytes: &[u8]) -> Vec<Annotation> {
    const SKIP: u8 = 59;
    const AUX: u8 = 63;

    let word = |i: usize| -> Option<u16> {
        Some(u16::from_le_bytes([*bytes.get(i)?, *bytes.get(i + 1)?]))
    };

    let mut out = Vec::new();
    let mut time: u64 = 0;
    let mut i = 0;
    while let Some(w) = word(i) {
        i += 2;
        #[allow(clippy::cast_possible_truncation, reason = "6 bits")]
        let code = (w >> 10) as u8;
        let interval = u64::from(w & 0x03FF);
        match code {
            0 if interval == 0 => break,
            SKIP => {
                // Intervalo largo de 32 bits en orden PDP-11 (palabra alta primero).
                let (Some(hi), Some(lo)) = (word(i), word(i + 2)) else {
                    break;
                };
                i += 4;
                let skip = (i32::from(hi.cast_signed()) << 16) | i32::from(lo);
                time = time.saturating_add_signed(i64::from(skip));
            }
            AUX => {
                let len = usize::try_from(interval).unwrap_or(0);
                i += len + (len % 2);
            }
            60..=62 => {} // NUM, SUB, CHN: modificadores de la anotación anterior
            _ => {
                time += interval;
                out.push(Annotation { sample: time, code });
            }
        }
    }
    out
}

/// Resultado de comparar latidos detectados con la referencia (EC57).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BeatMatch {
    /// Verdaderos positivos.
    pub tp: u64,
    /// Falsos negativos (latidos perdidos).
    pub fn_: u64,
    /// Falsos positivos (detecciones de más).
    pub fp: u64,
}

impl BeatMatch {
    /// Sensibilidad Se = TP / (TP + FN).
    #[must_use]
    pub fn sensitivity(&self) -> f64 {
        ratio(self.tp, self.tp + self.fn_)
    }

    /// Valor predictivo positivo +P = TP / (TP + FP).
    #[must_use]
    pub fn ppv(&self) -> f64 {
        ratio(self.tp, self.tp + self.fp)
    }
}

#[allow(clippy::cast_precision_loss, reason = "conteos de latidos")]
fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 { 1.0 } else { a as f64 / b as f64 }
}

/// Empareja detecciones y referencia con tolerancia `tol` muestras (ambas
/// listas ordenadas). Cada referencia se empareja como mucho una vez.
#[must_use]
pub fn match_beats(reference: &[u64], detected: &[u64], tol: u64) -> BeatMatch {
    let mut m = BeatMatch::default();
    let (mut i, mut j) = (0, 0);
    while let (Some(&r), Some(&d)) = (reference.get(i), detected.get(j)) {
        if r.abs_diff(d) <= tol {
            m.tp += 1;
            i += 1;
            j += 1;
        } else if d < r {
            m.fp += 1;
            j += 1;
        } else {
            m.fn_ += 1;
            i += 1;
        }
    }
    m.fn_ += (reference.len() - i.min(reference.len())) as u64;
    m.fp += (detected.len() - j.min(detected.len())) as u64;
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabecera_mitbih() {
        let h = parse_header(
            "100 2 360 650000\n\
             100.dat 212 200 11 1024 995 -22131 0 MLII\n\
             100.dat 212 200 11 1024 1011 20052 0 V5\n\
             # comentario\n",
        )
        .unwrap();
        assert_eq!(h.name, "100");
        assert!((h.fs - 360.0).abs() < f32::EPSILON);
        assert_eq!(h.n_samples, Some(650_000));
        assert_eq!(h.signals.len(), 2);
        let s0 = h.signals.first().unwrap();
        assert_eq!(s0.baseline, 1024);
        assert_eq!(s0.description, "MLII");
    }

    #[test]
    fn ganancia_con_linea_base_explicita() {
        let s = parse_signal_line("x.dat 212 100(-5)/mV 12 0 0 0 0 ECG").unwrap();
        assert!((s.gain - 100.0).abs() < f32::EPSILON);
        assert_eq!(s.baseline, -5);
    }

    #[test]
    fn formato_212() {
        // s0 = 0x123 (291), s1 = 0xFFF (-1).
        assert_eq!(decode_212(&[0x23, 0xF1, 0xFF]), vec![0x123, -1]);
        // s0 = 0x800 (-2048), s1 = 0x7FF (2047).
        assert_eq!(decode_212(&[0x00, 0x78, 0xFF]), vec![-2048, 2047]);
    }

    #[test]
    fn anotaciones_basicas() {
        // N en 18, V en 18+300, AUX de 3 bytes (relleno a 4), fin.
        let w = |code: u16, i: u16| ((code << 10) | i).to_le_bytes();
        let mut b = Vec::new();
        b.extend(w(1, 18));
        b.extend(w(5, 300));
        b.extend(w(63, 3));
        b.extend([b'(', b'N', 0, 0]);
        b.extend(w(0, 0));
        let a = parse_annotations(&b);
        assert_eq!(
            a,
            vec![
                Annotation {
                    sample: 18,
                    code: 1
                },
                Annotation {
                    sample: 318,
                    code: 5
                }
            ]
        );
        assert!(a.iter().all(|x| x.is_beat()));
    }

    #[test]
    fn emparejamiento() {
        let m = match_beats(&[100, 200, 300, 400], &[102, 250, 305, 500], 10);
        assert_eq!(
            m,
            BeatMatch {
                tp: 2,
                fn_: 2,
                fp: 2
            }
        );
    }
}
