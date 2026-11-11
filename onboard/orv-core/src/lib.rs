//! # orv-core
//!
//! Tipos fundamentales compartidos por todos los componentes de ORVITAL.
//!
//! Reglas de este crate (ver `docs/decisions/ADR-0003`):
//! - `no_std` y **sin asignación dinámica**: se puede usar en el núcleo de
//!   detección (ORV-NF-005) y en firmware.
//! - Sin `unsafe` y sin `panic`: toda conversión que puede fallar devuelve `Result`.
//! - Las magnitudes físicas son *newtypes* con rango validado: un `SpO2` fuera
//!   de 0–100 % no se puede construir.

#![no_std]

pub mod alert;
pub mod crew;
pub mod signal;
pub mod time;
pub mod units;

pub use alert::AlertLevel;
pub use crew::CrewId;
pub use signal::{SignalKind, SignalQuality};
pub use time::MissionTime;
