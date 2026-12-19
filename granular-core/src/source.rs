//! Sorgente interna: 80 periodi da 100 campioni (441 Hz) con timbro che evolve lungo il buffer.
//! La manopola Position fa scorrere il timbro. Il morph e' a triangolo, quindi il wrap e' continuo.

use crate::fixed::sin_q15;

pub const PERIOD: usize = 100;
pub const PERIODS: usize = 80;
pub const SOURCE_LEN: usize = PERIOD * PERIODS; // 8000 campioni i16 = 16 KB
const HARMONICS: i32 = 24;
const PEAK: i32 = 28_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceKind {
    /// Da sinusoide a dente di sega.
    Morph = 0,
    /// Dente di sega con picco formantico che si sposta.
    Formant = 1,
    /// Armoniche dispari: da sinusoide a onda quadra.
    Odd = 2,
}

impl SourceKind {
    pub const COUNT: u8 = 3;
    pub fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => SourceKind::Morph,
            1 => SourceKind::Formant,
            _ => SourceKind::Odd,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            SourceKind::Morph => "Morph",
            SourceKind::Formant => "Formant",
            SourceKind::Odd => "Odd",
        }
    }
}

/// Ampiezza Q15 dell'armonica `h` (1-based) per il periodo con morph `t` (Q15).
fn harmonic_amp(kind: SourceKind, h: i32, t: i32) -> i32 {
    match kind {
        SourceKind::Morph => {
            let fund = if h == 1 { 32_768 } else { 0 };
            (fund * (32_768 - t) + (32_768 / h) * t) >> 15
        }
        SourceKind::Formant => {
            // centro del formante da armonica 2 a 14
            let c_q8 = (2 << 8) + ((12 * 256 * t) >> 15);
            let d = ((h << 8) - c_q8).abs() >> 8;
            let w = (32_768 * 4) / (4 + d * d);
            ((32_768 / h) * w) >> 15
        }
        SourceKind::Odd => {
            if h % 2 == 0 {
                return 0;
            }
            let limit = 1 + ((HARMONICS * t) >> 15);
            if h <= limit {
                32_768 / h
            } else {
                0
            }
        }
    }
}

/// Riempie il buffer. Costo ~190k valutazioni di seno: farlo all'avvio, non nell'ISR audio.
pub fn build(kind: SourceKind, dst: &mut [i16; SOURCE_LEN]) {
    for p in 0..PERIODS {
        let m = p.min(PERIODS - p) as i32;
        let t = (m * 32_767) / (PERIODS as i32 / 2);
        let mut amps = [0i32; HARMONICS as usize];
        for (i, a) in amps.iter_mut().enumerate() {
            *a = harmonic_amp(kind, i as i32 + 1, t);
        }
        let mut tmp = [0i32; PERIOD];
        let mut peak = 1i32;
        for (i, s) in tmp.iter_mut().enumerate() {
            let mut acc = 0i32;
            for (k, a) in amps.iter().enumerate() {
                if *a == 0 {
                    continue;
                }
                let h = k as u32 + 1;
                let ph = (((h * i as u32) % PERIOD as u32) * 65_536 / PERIOD as u32) as u16;
                acc += (sin_q15(ph) * *a) >> 15;
            }
            *s = acc;
            peak = peak.max(acc.abs());
        }
        for (i, s) in tmp.iter().enumerate() {
            dst[p * PERIOD + i] = ((*s * PEAK) / peak) as i16;
        }
    }
}
