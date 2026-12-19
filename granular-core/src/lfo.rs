//! Tre LFO a velocita' di blocco, con inseguitore di inviluppo.
use crate::fixed::*;

pub const LFO_SHAPES: u8 = 7;
pub const LFO_NAMES: [&str; 7] = ["SINE", "TRI", "SAW", "SQUARE", "STEP RND", "FLUCT RND", "ENV FOLL"];

#[derive(Clone, Copy, Debug)]
pub struct Lfos {
    phase: [u32; 3],
    held: [i32; 3],
    target: [i32; 3],
    pub value: [i32; 3], // -32767..=32767 (unipolare per ENV FOLL)
    env: i32,
}

impl Lfos {
    pub const fn new() -> Self {
        Lfos { phase: [0; 3], held: [0; 3], target: [0; 3], value: [0; 3], env: 0 }
    }

    pub fn reset_phase(&mut self) {
        self.phase = [0; 3];
    }

    /// Avanza di `frames` campioni. `peak` = picco Q15 dell'uscita del blocco precedente.
    pub fn step(&mut self, frames: u32, speed: &[u16; 3], shape: &[u8; 3], peak: i32, rng: &mut Rng) {
        // inseguitore: attacco veloce, rilascio lento
        let k = if peak > self.env { 20_000 } else { 1_500 };
        self.env += ((peak - self.env) * k) >> 15;
        for i in 0..3 {
            if shape[i] == 6 {
                let gain = map_exp(speed[i], 256, 13_605) as i64; // 1x .. 10x (+20 dB)
                self.value[i] = ((i64::from(self.env) * gain) >> 8).clamp(0, 32_767) as i32;
                continue;
            }
            let hz_q16 = map_exp(speed[i], 655, 50_380);
            let inc = ((u64::from(hz_q16) * u64::from(frames) * 4_294_967_296) / (44_100u64 * 65_536)) as u32;
            let (ph, wrapped) = self.phase[i].overflowing_add(inc);
            self.phase[i] = ph;
            let t = (ph >> 16) as i32; // 0..65535
            self.value[i] = match shape[i] {
                0 => sin_q15((ph >> 16) as u16),
                1 => (32_767 - 2 * (t - 32_768).abs()).clamp(-32_767, 32_767),
                2 => (32_767 - t).clamp(-32_767, 32_767),
                3 => if t < 32_768 { 32_767 } else { -32_767 },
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
