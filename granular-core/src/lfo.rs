//! Tre LFO a velocita' di blocco, con inseguitore di inviluppo.
use crate::fixed::*;

pub const LFO_SHAPES: u8 = 19;
pub const LFO_NAMES: [&str; 19] = [
    "SINE", "TRI", "SAW", "SQUARE", "STEP RND", "FLUCT RND", "ENV FOLL", "RSAW", "PULSE10", "PULSE25", "PULSE75", "PULSE90", "LOG", "RLOG", "STEP3", "STEP4", "STEP6", "STEP UP", "STEP DN",
];

#[derive(Clone, Copy, Debug)]
pub struct Lfos {
    phase: [u32; 3],
    held: [i32; 3],
    target: [i32; 3],
    pub value: [i32; 3], // -32767..=32767 (unipolare per ENV FOLL)
    env: i32,
    /// Fade-in (0..=32767) applicato a tutte le modulazioni.
    pub gain: i32,
}

impl Lfos {
    pub const fn new() -> Self {
        Lfos { phase: [0; 3], held: [0; 3], target: [0; 3], value: [0; 3], env: 0, gain: 32_767 }
    }

    pub fn reset_phase(&mut self) {
        self.phase = [0; 3];
    }

    /// Riparte da capo (retrigger): fase a zero e fade-in da zero.
    pub fn retrigger(&mut self) {
        self.phase = [0; 3];
        self.gain = 0;
    }

    /// Avanza di `frames` campioni. `peak` = picco Q15 dell'uscita del blocco precedente.
    pub fn step(&mut self, frames: u32, speed: &[u16; 3], shape: &[u8; 3], peak: i32, rng: &mut Rng, sync_beat: Option<u32>, fade_ms: u32) {
        if self.gain < 32_767 {
            // fade-in: 0..fade_ms; senza fade scatta subito
            let blocks = (fade_ms * 44_100 / 1_000 / frames.max(1)).max(1) as i32;
            self.gain = if fade_ms == 0 { 32_767 } else { (self.gain + 32_767 / blocks).min(32_767) };
        }
        // inseguitore: attacco veloce, rilascio lento
        let k = if peak > self.env { 20_000 } else { 1_500 };
        self.env += ((peak - self.env) * k) >> 15;
        for i in 0..3 {
            if shape[i] == 6 {
                let gain = map_exp(speed[i], 256, 13_605) as i64; // 1x .. 10x (+20 dB)
                self.value[i] = ((i64::from(self.env) * gain) >> 8).clamp(0, 32_767) as i32;
                continue;
            }
            let inc = if let Some(beat) = sync_beat {
                // 4/1 .. 1/32: cicli per quarto = 1/16 .. 8
                let num = 1u64 << ((u32::from(speed[i]) * 8 >> 15).min(7));
                ((u64::from(frames) * 4_294_967_296 * num) / (u64::from(beat.max(1)) * 16)).min(u64::from(u32::MAX)) as u32
            } else {
                let hz_q16 = map_exp(speed[i], 655, 50_380);
                ((u64::from(hz_q16) * u64::from(frames) * 4_294_967_296) / (44_100u64 * 65_536)) as u32
            };
            let (ph, wrapped) = self.phase[i].overflowing_add(inc);
            self.phase[i] = ph;
            let t = (ph >> 16) as i32; // 0..65535
            self.value[i] = match shape[i] {
                0 => sin_q15((ph >> 16) as u16),
                1 => (32_767 - 2 * (t - 32_768).abs()).clamp(-32_767, 32_767),
                2 => (32_767 - t).clamp(-32_767, 32_767),
                3 => if t < 32_768 { 32_767 } else { -32_767 },
                7 => (t - 32_768).clamp(-32_767, 32_767),
                8 => if t < 6_554 { 32_767 } else { -32_767 },
                9 => if t < 16_384 { 32_767 } else { -32_767 },
                10 => if t < 49_152 { 32_767 } else { -32_767 },
                11 => if t < 58_982 { 32_767 } else { -32_767 },
                12 => (sin_q15((t >> 2) as u16) * 2 - 32_767).clamp(-32_767, 32_767),
                13 => (32_767 - sin_q15((t >> 2) as u16) * 2).clamp(-32_767, 32_767),
                14 => ((t * 3) >> 16) * 32_767 - 32_767 * 1,
                15 => (((t * 4) >> 16) * 21_845 - 32_767).clamp(-32_767, 32_767),
                16 => (((t * 6) >> 16) * 13_107 - 32_767).clamp(-32_767, 32_767),
                17 => (((t * 4) >> 16) * 21_845 - 32_767).clamp(-32_767, 32_767),
                18 => (32_767 - ((t * 4) >> 16) * 21_845).clamp(-32_767, 32_767),
                4 => {
                    if wrapped {
                        self.held[i] = rng.bipolar_q15();
                    }
                    self.held[i]
                }
                _ => {
                    if wrapped {
                        self.target[i] = rng.bipolar_q15();
                    }
                    self.held[i] += (self.target[i] - self.held[i]) >> 3;
                    self.held[i]
                }
            };
        }
    }
}
