//! Magnitudes fisiológicas con rango validado.
//!
//! Cada tipo rechaza valores físicamente imposibles (no "anormales": un valor
//! anormal pero posible debe poder representarse para poder alarmar).

/// Error al construir una magnitud.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnitError {
    /// El valor no es un número finito.
    NotFinite,
    /// El valor está fuera del rango físicamente posible.
    OutOfRange,
}

macro_rules! bounded_f32 {
    ($(#[$doc:meta])* $name:ident, $min:expr, $max:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(f32);

        impl $name {
            /// Límite inferior físicamente posible.
            pub const MIN: f32 = $min;
            /// Límite superior físicamente posible.
            pub const MAX: f32 = $max;

            /// Crea el valor validando que sea finito y esté en rango.
            ///
            /// # Errors
            /// [`UnitError::NotFinite`] o [`UnitError::OutOfRange`].
            pub fn new(v: f32) -> Result<Self, UnitError> {
                if !v.is_finite() {
                    Err(UnitError::NotFinite)
                } else if v < Self::MIN || v > Self::MAX {
                    Err(UnitError::OutOfRange)
                } else {
                    Ok(Self(v))
                }
            }

            /// Valor numérico.
            #[must_use]
            pub const fn get(self) -> f32 {
                self.0
            }
        }
    };
}

bounded_f32!(
    /// Frecuencia cardiaca en latidos por minuto.
    HeartRate, 0.0, 350.0
);
bounded_f32!(
    /// Saturación periférica de oxígeno en %.
    SpO2, 0.0, 100.0
);
bounded_f32!(
    /// Frecuencia respiratoria en respiraciones por minuto.
    RespiratoryRate, 0.0, 120.0
);
bounded_f32!(
    /// Temperatura corporal o de piel en °C.
    Temperature, 15.0, 45.0
);
bounded_f32!(
    /// Presión parcial de CO₂ en cabina, en mmHg.
    CabinPpCo2, 0.0, 50.0
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valores_anormales_pero_posibles_se_aceptan() {
        // Una SpO₂ de 75 % es una emergencia, pero debe poder representarse.
        assert!(SpO2::new(75.0).is_ok());
        assert!(HeartRate::new(220.0).is_ok());
    }

    #[test]
    fn valores_imposibles_se_rechazan() {
        assert_eq!(SpO2::new(101.0), Err(UnitError::OutOfRange));
        assert_eq!(HeartRate::new(-1.0), Err(UnitError::OutOfRange));
        assert_eq!(Temperature::new(f32::NAN), Err(UnitError::NotFinite));
        assert_eq!(Temperature::new(f32::INFINITY), Err(UnitError::NotFinite));
    }
}
