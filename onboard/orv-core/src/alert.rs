//! Niveles de alerta (PLAN.md §5.3).

/// Nivel de una alerta. El orden es significativo: `Emergency` es el mayor,
/// y la pasarela DTN entrega primero los niveles más altos (ORV-FR-007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertLevel {
    /// Registro sin acción.
    Info,
    /// Recomendación; se incluye en el resumen diario.
    Caution,
    /// Aviso al CMO y al tripulante con guía clínica.
    Warning,
    /// Alarma en todo el vehículo y protocolo inmediato.
    Emergency,
}

impl AlertLevel {
    /// `true` si la alerta debe sonar en todo el vehículo.
    #[must_use]
    pub const fn is_vehicle_wide(self) -> bool {
        matches!(self, Self::Emergency)
    }

    /// `true` si requiere reconocimiento explícito de un tripulante
    /// (IEC 60601-1-8).
    #[must_use]
    pub const fn requires_ack(self) -> bool {
        matches!(self, Self::Warning | Self::Emergency)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orden_de_prioridad() {
        assert!(AlertLevel::Emergency > AlertLevel::Warning);
        assert!(AlertLevel::Warning > AlertLevel::Caution);
        assert!(AlertLevel::Caution > AlertLevel::Info);
    }

    #[test]
    fn reconocimiento() {
        assert!(AlertLevel::Emergency.requires_ack());
        assert!(!AlertLevel::Caution.requires_ack());
    }
}
