//! Identificación de tripulantes.

use core::fmt;

/// Número máximo de tripulantes que el sistema gestiona a la vez
/// (dimensionamiento de ORV-NF-001).
pub const MAX_CREW: u8 = 6;

/// Identificador de tripulante dentro de la misión (`1..=MAX_CREW`).
///
/// No contiene datos personales: la correspondencia ID → persona vive solo
/// en el segmento tierra con acceso restringido (ORV-NF-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CrewId(u8);

/// Error al construir un [`CrewId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCrewId(pub u8);

impl CrewId {
    /// Crea un identificador validando el rango `1..=MAX_CREW`.
    ///
    /// # Errors
    /// Devuelve [`InvalidCrewId`] si `n` está fuera de rango.
    pub const fn new(n: u8) -> Result<Self, InvalidCrewId> {
        if n >= 1 && n <= MAX_CREW {
            Ok(Self(n))
        } else {
            Err(InvalidCrewId(n))
        }
    }

    /// Valor numérico.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl fmt::Display for CrewId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CM{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rango_valido() {
        assert!(CrewId::new(1).is_ok());
        assert!(CrewId::new(MAX_CREW).is_ok());
    }

    #[test]
    fn rango_invalido() {
        assert_eq!(CrewId::new(0), Err(InvalidCrewId(0)));
        assert_eq!(CrewId::new(MAX_CREW + 1), Err(InvalidCrewId(MAX_CREW + 1)));
    }
}
