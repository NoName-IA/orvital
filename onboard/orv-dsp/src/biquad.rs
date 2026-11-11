//! Filtros IIR de segundo orden (biquad), forma directa II transpuesta.
//!
//! Coeficientes según el *Audio EQ Cookbook* (R. Bristow-Johnson) con
//! Q = 1/√2, es decir, respuesta Butterworth.

use core::f32::consts::{FRAC_1_SQRT_2, PI};

/// Filtro biquad con estado.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn from_raw(b: [f32; 3], a: [f32; 3]) -> Self {
        let [b0, b1, b2] = b;
        let [a0, a1, a2] = a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Paso bajo Butterworth de 2.º orden con corte `fc` Hz a `fs` Hz.
    #[must_use]
    pub fn lowpass(fc: f32, fs: f32) -> Self {
        let w0 = 2.0 * PI * fc / fs;
        let (sin, cos) = (libm::sinf(w0), libm::cosf(w0));
        let alpha = sin / (2.0 * FRAC_1_SQRT_2);
        let b1 = 1.0 - cos;
        Self::from_raw(
            [b1 / 2.0, b1, b1 / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Paso alto Butterworth de 2.º orden con corte `fc` Hz a `fs` Hz.
    #[must_use]
    pub fn highpass(fc: f32, fs: f32) -> Self {
        let w0 = 2.0 * PI * fc / fs;
        let (sin, cos) = (libm::sinf(w0), libm::cosf(w0));
        let alpha = sin / (2.0 * FRAC_1_SQRT_2);
        let b0 = f32::midpoint(1.0, cos);
        Self::from_raw(
            [b0, -(1.0 + cos), b0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Procesa una muestra.
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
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

    /// Amplitud de salida en régimen permanente para una senoidal de `f` Hz.
    fn gain(mut filt: Biquad, f: f32, fs: f32) -> f32 {
        let n = (fs * 4.0) as usize;
        let mut peak = 0.0_f32;
        for i in 0..n {
            let x = libm::sinf(2.0 * PI * f * i as f32 / fs);
            let y = filt.process(x);
            if i > n / 2 {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    #[test]
    fn paso_bajo_atenua_alta_frecuencia() {
        let fs = 360.0;
        assert!(gain(Biquad::lowpass(15.0, fs), 2.0, fs) > 0.95);
        assert!(gain(Biquad::lowpass(15.0, fs), 60.0, fs) < 0.1);
    }

    #[test]
    fn paso_alto_elimina_linea_base() {
        let fs = 360.0;
        assert!(gain(Biquad::highpass(5.0, fs), 0.3, fs) < 0.01);
        assert!(gain(Biquad::highpass(5.0, fs), 20.0, fs) > 0.95);
    }

    #[test]
    fn corte_a_menos_3_db() {
        let fs = 360.0;
        let g = gain(Biquad::lowpass(15.0, fs), 15.0, fs);
        assert!((g - FRAC_1_SQRT_2).abs() < 0.02, "ganancia en fc = {g}");
    }
}
