//! Tipos de señal y calidad de señal.

use core::time::Duration;

/// Señales que adquiere el sistema (PLAN.md §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalKind {
    /// Electrocardiograma.
    Ecg,
    /// Fotopletismografía (rojo/IR).
    Ppg,
    /// Respiración por impedancia torácica.
    Respiration,
    /// Temperatura de piel.
    SkinTemperature,
    /// Acelerómetro + giroscopio.
    Imu,
    /// Dosis de radiación personal.
    Dosimetry,
}

impl SignalKind {
    /// Periodo de muestreo nominal (inverso de la frecuencia).
    ///
    /// Se usa periodo y no Hz porque la dosimetría (1 muestra/min) no es
    /// representable como frecuencia entera.
    #[must_use]
    pub const fn nominal_period(self) -> Duration {
        match self {
            Self::Ecg => Duration::from_millis(2),           // 500 Hz
            Self::Ppg => Duration::from_millis(10),          // 100 Hz
            Self::Imu => Duration::from_millis(20),          // 50 Hz
            Self::Respiration => Duration::from_millis(40),  // 25 Hz
            Self::SkinTemperature => Duration::from_secs(1), // 1 Hz
            Self::Dosimetry => Duration::from_secs(60),      // 1/min
        }
    }
}

/// Índice de calidad de señal (SQI), de 0 (inutilizable) a 100 (perfecta).
///
/// Ninguna regla clínica puede dispararse con datos por debajo de su umbral
/// de SQI (PLAN.md §5.2, capa 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignalQuality(u8);

/// Error: SQI fuera de 0–100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSignalQuality(pub u8);

impl SignalQuality {
    /// Calidad mínima posible.
    pub const UNUSABLE: Self = Self(0);

    /// Crea un SQI validando el rango.
    ///
    /// # Errors
    /// Devuelve [`InvalidSignalQuality`] si `v > 100`.
    pub const fn new(v: u8) -> Result<Self, InvalidSignalQuality> {
        if v <= 100 {
            Ok(Self(v))
        } else {
            Err(InvalidSignalQuality(v))
        }
    }

    /// Valor 0–100.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// `true` si la calidad alcanza el umbral dado.
    #[must_use]
    pub const fn meets(self, threshold: Self) -> bool {
        self.0 >= threshold.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqi_rango() {
        assert!(SignalQuality::new(100).is_ok());
        assert_eq!(SignalQuality::new(101), Err(InvalidSignalQuality(101)));
    }

    #[test]
    fn sqi_umbral() {
        let q = SignalQuality::new(70).unwrap();
        assert!(q.meets(SignalQuality::new(70).unwrap()));
        assert!(!q.meets(SignalQuality::new(71).unwrap()));
    }
}
