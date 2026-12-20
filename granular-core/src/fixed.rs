//! Aritmetica a virgola fissa: niente libm, niente float, niente i64 nel percorso per-sample.

/// Frequenza di campionamento dell'uscita FM-1 (256 frame ~ 5.8 ms nel BSP).
pub const SAMPLE_RATE: u32 = 44_100;
/// Estremi di un campione Q23 con segno (formato di `fm1-audio`).
pub const Q23_MAX: i32 = (1 << 23) - 1;
pub const Q23_MIN: i32 = -(1 << 23);
/// 1.0 in Q16.
pub const ONE_Q16: u32 = 1 << 16;

/// 2^(x/4096) in Q16, con `x_q12` in ottave Q12 (x = 4096 -> 2.0).
/// Valido per la parte intera <= 14 (`x_q12 < 15 * 4096`).
pub fn exp2_q16(x_q12: u32) -> u32 {
    let n = x_q12 >> 12;
    debug_assert!(n <= 14);
    let t = ((x_q12 & 0xFFF) as u64) << 4; // frazione in Q16
    let t2 = (t * t) >> 16;
    let t3 = (t2 * t) >> 16;
    let t4 = (t3 * t) >> 16;
    let t5 = (t4 * t) >> 16;
    // Taylor di 2^f fino al 5 ordine, coefficienti ln2^k/k! in Q16. Errore < 0.01%.
    let y = 65_536u64
        + ((45_426 * t) >> 16)
        + ((15_744 * t2) >> 16)
        + ((3_637 * t3) >> 16)
        + ((630 * t4) >> 16)
        + ((87 * t5) >> 16);
    (y << n) as u32
}

/// Mappa una manopola 0..=32767 su un intervallo esponenziale:
/// `min * 2^(x * ottave)`, con `octaves_q12` = ottave totali in Q12.
pub fn map_exp(x_q15: u16, min: u32, octaves_q12: u32) -> u32 {
    let e = (x_q15 as u32 * octaves_q12) >> 15;
    ((min as u64 * exp2_q16(e) as u64) >> 16) as u32
}

/// Radice quadrata intera (floor).
pub fn isqrt(mut n: u64) -> u32 {
    let mut res = 0u64;
    let mut bit = 1u64 << 62;
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if n >= res + bit {
            n -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res as u32
}

/// Seno Q15 con fase u16 (65536 = 2*pi). Approssimazione parabolica corretta, errore ~0.1%.
pub fn sin_q15(phase: u16) -> i32 {
    let p = (phase & 0x7FFF) as i32;
    let y = (4 * p * (32_768 - p)) >> 15; // 0..32768
    let y = (y * (25_395 + ((7_373 * y) >> 15))) >> 15;
    if phase & 0x8000 != 0 {
        -y
    } else {
        y
    }
}

/// Rapporto di pitch in Q16 rispetto alla nota sorgente (A4 = nota MIDI 69, 441 Hz nel buffer).
/// `cents` e' uno scostamento aggiuntivo (spray).
pub fn pitch_ratio_q16(note: u8, cents: i32) -> u32 {
    let x = ((note as i32 - 69) * 4096) / 12 + 8 * 4096 + (cents * 4096) / 1200;
    let x = x.clamp(0, 14 * 4096 + 4095) as u32;
    let r = exp2_q16(x) >> 8; // tolti gli 8 ottave di offset
    // Il periodo del sorgente e' 100 campioni -> 441 Hz, non 440: compensa.
    let r = ((r as u64 * 65_685) >> 16) as u32;
    r.min(8 * ONE_Q16)
}

/// xorshift32, deterministico.
#[derive(Clone, Copy)]
pub struct Rng(u32);

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x1234_5678 } else { seed })
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// -32767..=32767
    #[inline]
    pub fn bipolar_q15(&mut self) -> i32 {
        ((self.next_u32() >> 16) as i32 & 0xFFFF) - 32_768 + 1
    }
    /// 0..=32767
    #[inline]
    pub fn uniform_q15(&mut self) -> i32 {
        (self.next_u32() >> 17) as i32
    }
}

/// Maschere (bit i = semitono i ammesso) delle scale del PITCH QUANTIZE. Indice 0 = OFF.
pub const SCALE_NAMES: [&str; 11] = [
    "OFF", "SEMITONE", "OCTAVES", "5TH", "MAJOR", "PENTA", "LYDIAN", "MINOR", "MIN PENT", "MEL MIN", "HAR MIN",
];
const SCALE_MASKS: [u16; 11] = [
    0b1111_1111_1111,
    0b1111_1111_1111,
    0b0000_0000_0001,
    0b0000_1000_0001,
    0b1010_1011_0101,
    0b0010_1001_0101,
    0b1010_1101_0101,
    0b0101_1010_1101,
    0b0100_1010_1001,
    0b1010_1010_1101,
    0b1001_1010_1101,
];

/// Porta `semis` al semitono ammesso piu' vicino (relativo alla nota suonata).
pub fn snap_semitones(semis: i32, scale: u8) -> i32 {
    let mask = SCALE_MASKS[usize::from(scale).min(SCALE_MASKS.len() - 1)];
    if scale <= 1 {
        return semis;
    }
    for d in 0..=12 {
        for s in [semis - d, semis + d] {
            if mask & (1 << s.rem_euclid(12)) != 0 {
                return s;
            }
        }
    }
    semis
}

/// Saturazione simmetrica nel dominio Q15 con headroom (+-65535).
#[inline]
pub fn clip16(x: i32) -> i32 {
    x.clamp(-65_535, 65_535)
}

/// Moltiplicazione Q15 x Q15 senza overflow per |a| <= 65535, |b| <= 32767.
#[inline]
#[track_caller]
pub fn q15(a: i32, b: i32) -> i32 {
    debug_assert!(a.abs() <= 65_535 * 2 && b.abs() <= 65_535, "q15 fuori contratto: {a} {b}");
    (a * b) >> 15
}
