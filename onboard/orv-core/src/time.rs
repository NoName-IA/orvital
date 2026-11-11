//! Tiempo de misión.
//!
//! Todo dato de ORVITAL lleva una marca de tiempo en **TAI** (Tiempo Atómico
//! Internacional), contada en nanosegundos desde la época J2000
//! (2000-01-01T12:00:00 TT). TAI no tiene segundos intercalares, así que la
//! resta de dos marcas es siempre una duración física real. Es la convención
//! habitual del software de vuelo (CCSDS 301.0-B).

use core::time::Duration;

/// Instante de misión: nanosegundos TAI desde J2000.
///
/// Con `u64` el rango cubre ~584 años desde 2000, más que suficiente para
/// cualquier misión.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MissionTime(u64);

impl MissionTime {
    /// Época J2000.
    pub const EPOCH: Self = Self(0);

    /// Crea un instante a partir de nanosegundos TAI desde J2000.
    #[must_use]
    pub const fn from_nanos(nanos: u64) -> Self {
        Self(nanos)
    }

    /// Nanosegundos TAI desde J2000.
    #[must_use]
    pub const fn as_nanos(self) -> u64 {
        self.0
    }

    /// Suma una duración. Devuelve `None` si se desborda el rango.
    #[must_use]
    pub fn checked_add(self, d: Duration) -> Option<Self> {
        let nanos = u64::try_from(d.as_nanos()).ok()?;
        self.0.checked_add(nanos).map(Self)
    }

    /// Duración transcurrida desde `earlier`. Devuelve `None` si `earlier`
    /// es posterior a `self` (el reloj no puede ir hacia atrás).
    #[must_use]
    pub fn duration_since(self, earlier: Self) -> Option<Duration> {
        self.0.checked_sub(earlier.0).map(Duration::from_nanos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suma_y_resta_son_inversas() {
        let t0 = MissionTime::from_nanos(1_000);
        let t1 = t0.checked_add(Duration::from_millis(4)).unwrap();
        assert_eq!(t1.duration_since(t0), Some(Duration::from_millis(4)));
    }

    #[test]
    fn el_tiempo_no_va_hacia_atras() {
        let t0 = MissionTime::from_nanos(10);
        let t1 = MissionTime::from_nanos(5);
        assert_eq!(t1.duration_since(t0), None);
    }

    #[test]
    fn desbordamiento_detectado() {
        let t = MissionTime::from_nanos(u64::MAX);
        assert_eq!(t.checked_add(Duration::from_nanos(1)), None);
    }
}
