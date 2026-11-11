//! # orv-dsp
//!
//! Procesamiento de señal fisiológica para el núcleo de ORVITAL.
//!
//! - `no_std`, sin asignación dinámica (ORV-NF-005): todos los búferes son
//!   arreglos de tamaño fijo.
//! - Procesamiento **en flujo** (muestra a muestra), como en vuelo: no se
//!   necesita el registro completo en memoria.

#![no_std]

pub mod biquad;
pub mod qrs;

pub use qrs::{QrsConfigError, QrsDetector};
