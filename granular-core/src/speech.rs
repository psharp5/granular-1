//! Sintesi vocale a formanti (italiano): testo -> fonemi -> sorgente glottica + 3 risonatori.
//! Solo interi, nessuna allocazione. Pensata per essere "cantata" dai tasti o dal generatore ritmico.

use crate::fixed::*;

pub const TEXT_LEN: usize = 40;
pub const PH_MAX: usize = 200;
const LET_MAX: usize = 256;
pub const VOICE_COUNT: u8 = 8;
pub const VOICE_NAMES: [&str; 8] = ["MAN", "WOMAN", "CHILD", "GIANT", "ROBOT", "WHISPER", "ALIEN", "CHOIR"];

// fonemi
const SIL: u8 = 0;
const PAUSE: u8 = 1;
const GEM: u8 = 2;
const A: u8 = 3;
const E: u8 = 4;
const I: u8 = 5;
const O: u8 = 6;
const U: u8 = 7;
const P: u8 = 8;
const B: u8 = 9;
const T: u8 = 10;
const D: u8 = 11;
const K: u8 = 12;
const G: u8 = 13;
const M: u8 = 14;
const N: u8 = 15;
const NY: u8 = 16;
const L: u8 = 17;
const LY: u8 = 18;
const R: u8 = 19;
const F: u8 = 20;
const V: u8 = 21;
const S: u8 = 22;
const Z: u8 = 23;
const SH: u8 = 24;
const TS: u8 = 25;
const DZ: u8 = 26;
const CH: u8 = 27;
const J: u8 = 28;
// inglese
const AX: u8 = 29;
const IH: u8 = 30;
const AE: u8 = 31;
const AA: u8 = 32;
const UH: u8 = 33;
const ER: u8 = 34;
const TH: u8 = 35;
const DH: u8 = 36;
const HH: u8 = 37;
const W: u8 = 38;
const Y: u8 = 39;
const NG: u8 = 40;

const FLAG_SYL: u8 = 0x80;
const FLAG_WORD: u8 = 0x40;
const PH_MASK: u8 = 0x3F;

fn is_vowel(p: u8) -> bool {
    (A..=U).contains(&p) || (AX..=ER).contains(&p)
}

#[derive(Clone, Copy)]
struct Seg {
    d: u8,
    vo: u8,
    no: u8,
    nf: u16,
    f: [u16; 3],
}

const NONE: Seg = Seg { d: 0, vo: 0, no: 0, nf: 0, f: [500, 1500, 2500] };

const fn sg(d: u8, vo: u8, no: u8, nf: u16, f1: u16, f2: u16, f3: u16) -> Seg {
    Seg { d, vo, no, nf, f: [f1, f2, f3] }
}

fn segs(ph: u8) -> [Seg; 2] {
    let vowel = |f1, f2, f3| [sg(26, 225, 0, 0, f1, f2, f3), NONE];
    let stop = |voiced: bool, nf: u16| {
        [
            sg(5, if voiced { 90 } else { 0 }, 0, 0, 300, 1300, 2400),
            sg(3, if voiced { 120 } else { 0 }, if voiced { 120 } else { 210 }, nf, 500, 1500, 2500),
        ]
    };
    match ph {
        PAUSE => [sg(18, 0, 0, 0, 500, 1500, 2500), NONE],
        GEM => [sg(6, 0, 0, 0, 500, 1500, 2500), NONE],
        A => vowel(780, 1250, 2550),
        E => vowel(490, 1950, 2650),
        I => vowel(290, 2250, 2950),
        O => vowel(490, 860, 2500),
        U => vowel(320, 800, 2300),
        P => stop(false, 800),
        B => stop(true, 800),
        T => stop(false, 3800),
        D => stop(true, 3500),
        K => stop(false, 2000),
        G => stop(true, 1800),
        M => [sg(12, 170, 0, 0, 250, 1000, 2200), NONE],
        N => [sg(12, 170, 0, 0, 250, 1500, 2500), NONE],
        NY => [sg(14, 170, 0, 0, 260, 2000, 2700), NONE],
        L => [sg(10, 205, 0, 0, 350, 1200, 2800), NONE],
        LY => [sg(14, 205, 0, 0, 300, 2000, 2700), NONE],
        R => [sg(4, 140, 0, 0, 400, 1350, 1900), sg(2, 40, 0, 0, 420, 1400, 2000)],
        F => [sg(12, 0, 150, 4800, 500, 1500, 2500), NONE],
        V => [sg(10, 120, 115, 4800, 400, 1400, 2500), NONE],
        S => [sg(14, 0, 190, 5600, 500, 1500, 2500), NONE],
        Z => [sg(12, 120, 150, 5400, 400, 1400, 2500), NONE],
        SH => [sg(14, 0, 200, 3000, 500, 1500, 2500), NONE],
        TS => [sg(3, 0, 0, 0, 500, 1500, 2500), sg(9, 0, 190, 5400, 500, 1500, 2500)],
        DZ => [sg(3, 90, 0, 0, 300, 1300, 2400), sg(9, 120, 150, 5200, 400, 1400, 2500)],
        CH => [sg(3, 0, 0, 0, 500, 1500, 2500), sg(10, 0, 200, 3000, 500, 1500, 2500)],
        J => [sg(3, 90, 0, 0, 300, 1300, 2400), sg(10, 120, 150, 2900, 400, 1400, 2500)],
        AX => [sg(18, 225, 0, 0, 520, 1190, 2390), NONE],
        IH => vowel(400, 1900, 2550),
        AE => vowel(660, 1720, 2410),
        AA => vowel(730, 1090, 2440),
        UH => vowel(440, 1020, 2240),
        ER => [sg(30, 225, 0, 0, 490, 1350, 1690), NONE],
        TH => [sg(12, 0, 90, 4700, 500, 1500, 2500), NONE],
        DH => [sg(8, 130, 60, 4500, 350, 1400, 2500), NONE],
        HH => [sg(8, 0, 140, 2400, 500, 1500, 2500), NONE],
        W => [sg(6, 205, 0, 0, 300, 700, 2200), NONE],
        Y => [sg(6, 205, 0, 0, 280, 2200, 3000), NONE],
        NG => [sg(12, 170, 0, 0, 250, 1400, 2300), NONE],
        _ => [sg(8, 0, 0, 0, 500, 1500, 2500), NONE], // SIL
    }
}

#[derive(Clone, Copy)]
struct Voice {
    semi: i8,
    fscale: u16, // Q8
    breath: u8,
    vib: u8, // centesimi
    vib_rate: u8,
    ring: bool,
    detune: u8,
}

const VOICES: [Voice; 8] = [
    Voice { semi: 0, fscale: 256, breath: 10, vib: 10, vib_rate: 1, ring: false, detune: 0 },
    Voice { semi: 0, fscale: 300, breath: 14, vib: 14, vib_rate: 1, ring: false, detune: 0 },
    Voice { semi: 5, fscale: 345, breath: 16, vib: 8, vib_rate: 2, ring: false, detune: 0 },
    Voice { semi: -5, fscale: 190, breath: 10, vib: 6, vib_rate: 1, ring: false, detune: 0 },
    Voice { semi: 0, fscale: 256, breath: 0, vib: 0, vib_rate: 1, ring: true, detune: 0 },
    Voice { semi: 0, fscale: 270, breath: 255, vib: 0, vib_rate: 1, ring: false, detune: 0 },
    Voice { semi: 3, fscale: 335, breath: 20, vib: 70, vib_rate: 4, ring: false, detune: 0 },
    Voice { semi: 0, fscale: 275, breath: 30, vib: 18, vib_rate: 2, ring: false, detune: 14 },
];

/// Configurazione scelta dall'interfaccia.
#[derive(Clone, Copy, Debug)]
pub struct SpeechCfg {
    pub on: bool,
    /// 0 = LOOP continuo, 1 = una sillaba per nota, 2 = una parola per nota
    pub trig: u8,
    pub voice: u8,
    pub level: u16,
    pub speed: u16,
    /// 16384 = nessun trasporto, +-12 semitoni
    pub pitch: u16,
    pub formant: u16,
    pub speech_only: bool,
    /// 0 = italiano, 1 = inglese
    pub lang: u8,
    /// 0 = solo uscita diretta, 1 = solo nel granulare, 2 = entrambi (letto dal motore)
    pub route: u8,
}

impl SpeechCfg {
    pub const fn new() -> Self {
        SpeechCfg { on: false, trig: 0, voice: 0, level: 24_000, speed: 24_000, pitch: 16_384, formant: 16_384, speech_only: false, lang: 0, route: 0 }
    }
}

#[derive(Clone, Copy)]
struct Svf {
    low: i32,
    band: i32,
}

impl Svf {
    #[inline]
    fn band(&mut self, x: i32, f: i32, q: i32) -> i32 {
        self.low = clip16(self.low + ((f * self.band) >> 14));
        let high = clip16(x - self.low - ((q * self.band) >> 15));
        self.band = clip16(self.band + ((f * high) >> 14));
        (self.band * q) >> 15
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SpeechView {
    pub on: bool,
    pub f: [u16; 3],
    pub amp: u8,
    pub pos: u8,
}

pub struct Speech {
    cfg: SpeechCfg,
    text: [u8; TEXT_LEN],
    text_len: u8,
    ph: [u8; PH_MAX],
    cidx: [u8; PH_MAX],
    len: usize,
    letters: [u8; LET_MAX],
    lsrc: [u8; LET_MAX],
    // riproduzione
    active: bool,
    idx: usize,
    seg: u8,
    left: u16,
    until: usize,
    next_pos: usize,
    note: u8,
    // sintesi
    f_cur: [i32; 3],
    f_tgt: [u16; 3],
    nf_cur: i32,
    vo_cur: i32,
    no_cur: i32,
    vo_tgt: i32,
    no_tgt: i32,
    phase: u32,
    phase2: u32,
    vib_ph: u32,
    ring_ph: u32,
    lp: i32,
    svf: [Svf; 3],
    nsvf: Svf,
    rng: Rng,
}

impl Speech {
    pub const fn new() -> Self {
        Speech {
            cfg: SpeechCfg::new(),
            text: [b' '; TEXT_LEN],
            text_len: 0,
            ph: [0; PH_MAX],
            cidx: [0; PH_MAX],
            len: 0,
            letters: [0; LET_MAX],
            lsrc: [0; LET_MAX],
            active: false,
            idx: 0,
            seg: 0,
            left: 0,
            until: 0,
            next_pos: 0,
            note: 48,
            f_cur: [500, 1500, 2500],
            f_tgt: [500, 1500, 2500],
            nf_cur: 4000,
            vo_cur: 0,
            no_cur: 0,
            vo_tgt: 0,
            no_tgt: 0,
            phase: 0,
            phase2: 0,
            vib_ph: 0,
            ring_ph: 0,
            lp: 0,
            svf: [Svf { low: 0, band: 0 }; 3],
            nsvf: Svf { low: 0, band: 0 },
            rng: Rng::new(0x5EED_1234),
        }
    }

    /// Per la costruzione sul posto: la memoria e' gia' azzerata, qui solo i valori non nulli.
    pub fn reset_fields(&mut self) {
        self.note = 48;
        self.f_cur = [500, 1500, 2500];
        self.f_tgt = [500, 1500, 2500];
        self.nf_cur = 4000;
        self.rng = Rng::new(0x5EED_1234);
    }

    pub fn cfg(&self) -> &SpeechCfg {
        &self.cfg
    }

    pub fn phoneme_count(&self) -> usize {
        self.len
    }

    pub fn set_cfg(&mut self, cfg: &SpeechCfg) {
        let was_loop = self.cfg.on && self.cfg.trig == 0;
        let lang_changed = self.cfg.lang != cfg.lang;
        self.cfg = *cfg;
        if lang_changed {
            self.convert();
            self.idx = 0;
            self.next_pos = 0;
            self.seg = 0;
            self.left = 0;
            self.until = self.len;
            self.active = cfg.on && cfg.trig == 0 && self.len > 0;
        }
        if cfg.on && cfg.trig == 0 && !was_loop && self.len > 0 {
            self.idx = 0;
            self.until = self.len;
            self.seg = 0;
            self.left = 0;
            self.active = true;
        }
        if !cfg.on || (cfg.trig != 0 && was_loop) {
            self.active = false;
        }
    }

    /// Imposta il testo (maiuscole, cifre, spazio, - + * /) e lo converte in fonemi.
    pub fn set_text(&mut self, text: &[u8]) {
        let n = text.len().min(TEXT_LEN);
        self.text[..n].copy_from_slice(&text[..n]);
        self.text_len = n as u8;
        self.convert();
        self.next_pos = 0;
        if self.idx >= self.len {
            self.idx = 0;
            self.active = false;
        }
    }

    pub fn set_pitch_note(&mut self, note: u8) {
        self.note = note;
    }

    /// Una nota: parla la prossima sillaba o parola (in modo LOOP ignora).
    pub fn trigger(&mut self, note: u8) {
        self.note = note;
        if !self.cfg.on || self.cfg.trig == 0 || self.len == 0 {
            return;
        }
        if self.next_pos >= self.len {
            self.next_pos = 0;
        }
        self.idx = self.next_pos;
        let mask = if self.cfg.trig == 1 { FLAG_SYL } else { FLAG_WORD };
        let mut e = self.idx + 1;
        while e < self.len && self.ph[e] & mask == 0 {
            e += 1;
        }
        self.until = e;
        self.next_pos = e;
        self.seg = 0;
        self.left = 0;
        self.active = true;
    }

    pub fn view(&self) -> SpeechView {
        let at = if self.active && self.idx < self.until { self.idx } else { self.idx.saturating_sub(1) };
        let pos = if self.len == 0 { 0 } else { self.cidx[at.min(self.len - 1)] };
        SpeechView {
            on: self.cfg.on,
            f: [self.f_cur[0] as u16, self.f_cur[1] as u16, self.f_cur[2] as u16],
            amp: ((self.vo_cur.max(self.no_cur)).min(255)) as u8,
            pos,
        }
    }

    // ---------------------------------------------------------------- testo -> fonemi
    fn push_letters(&mut self, n: &mut usize, word: &[u8], src: u8) {
        for &c in word {
            if *n < LET_MAX {
                self.letters[*n] = c;
                self.lsrc[*n] = src;
                *n += 1;
            }
        }
    }

    fn put(s: &mut Self, out: &mut usize, ph: u8, src: u8) {
        if *out < PH_MAX {
            s.ph[*out] = ph;
            s.cidx[*out] = src;
            *out += 1;
        }
    }

    fn g2p_en(&mut self, n: usize) -> usize {
        let mut out = 0usize;
        let mut i = 0usize;
        while i < n {
            let c = self.letters[i];
            if !c.is_ascii_uppercase() {
                let src = self.lsrc[i];
                match c {
                    b' ' => Self::put(self, &mut out, SIL, src),
                    b'-' | b'/' | b'#' => Self::put(self, &mut out, PAUSE, src),
                    _ => {}
                }
                i += 1;
                continue;
            }
            let mut j = i;
            while j < n && self.letters[j].is_ascii_uppercase() {
                j += 1;
            }
            self.en_word(i, j, &mut out);
            i = j;
        }
        out
    }

    /// Regole approssimate lettera -> suono per l'inglese (parole singole, senza accento).
    fn en_word(&mut self, a: usize, b: usize, out: &mut usize) {
        const TABLE: [(&[u8], &[u8]); 16] = [
            (b"THE", &[DH, AX]),
            (b"A", &[AX]),
            (b"OF", &[AX, V]),
            (b"TO", &[T, U]),
            (b"TWO", &[T, U]),
            (b"DO", &[D, U]),
            (b"WHO", &[HH, U]),
            (b"YOU", &[Y, U]),
            (b"I", &[A, Y]),
            (b"IS", &[IH, Z]),
            (b"AS", &[AE, Z]),
            (b"HAS", &[HH, AE, Z]),
            (b"WAS", &[W, AX, Z]),
            (b"HIS", &[HH, IH, Z]),
            (b"ARE", &[AA, R]),
            (b"ONE", &[W, AX, N]),
        ];
        const TABLE2: [(&[u8], &[u8]); 6] = [
            (b"AND", &[AE, N, D]),
            (b"WORLD", &[W, ER, L, D]),
            (b"WORD", &[W, ER, D]),
            (b"MUSIC", &[M, Y, U, Z, IH, K]),
            (b"LOVE", &[L, AX, V]),
            (b"MACHINE", &[M, AX, SH, I, N]),
        ];
        const DH_WORDS: [&[u8]; 11] = [b"THIS", b"THAT", b"THEN", b"THEY", b"THEM", b"THERE", b"THESE", b"THOSE", b"THAN", b"THOUGH", b"WITH"];
        let m = (b - a).min(24);
        let mut w = [0u8; 24];
        let mut sr = [0u8; 24];
        for k in 0..m {
            w[k] = self.letters[a + k];
            sr[k] = self.lsrc[a + k];
        }
        let word = &w[..m];
        for (k, ph) in TABLE.iter().chain(TABLE2.iter()) {
            if word == *k {
                for &p in ph.iter() {
                    Self::put(self, out, p, sr[0]);
                }
                return;
            }
        }
        let dh = DH_WORDS.contains(&word);
        let at = |k: isize| -> u8 { if k >= 0 && (k as usize) < m { w[k as usize] } else { 0 } };
        let vow = |c: u8| matches!(c, b'A' | b'E' | b'I' | b'O' | b'U');
        let mut k = 0usize;
        while k < m {
            let ki = k as isize;
            let c = at(ki);
            let n1 = at(ki + 1);
            let n2 = at(ki + 2);
            let p1 = at(ki - 1);
            let src = sr[k];
            let mut adv = 1usize;
            let mut ph = [0u8; 3];
            let mut np = 0usize;
            let mut put = |p: u8, ph: &mut [u8; 3], np: &mut usize| {
                ph[*np] = p;
                *np += 1;
            };
            // vocale lunga con "e muta": V C E finale
            let magic = |kk: isize| -> bool { at(kk + 2) == b'E' && (kk + 3) as usize == m && !vow(at(kk + 1)) && at(kk + 1) != 0 };
            if !vow(c) && c != b'Y' && c != b'C' && n1 == c {
                k += 1;
                continue;
            }
            match c {
                b'A' => {
                    if n1 == b'I' || n1 == b'Y' {
                        adv = 2;
                        put(E, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else if n1 == b'U' || n1 == b'W' {
                        adv = 2;
                        put(O, &mut ph, &mut np);
                    } else if magic(ki) {
                        put(E, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else if n1 == b'R' {
                        put(AA, &mut ph, &mut np);
                    } else if k == m - 1 {
                        put(AX, &mut ph, &mut np);
                    } else {
                        put(AE, &mut ph, &mut np);
                    }
                }
                b'E' => {
                    if k == m - 1 && m > 2 && p1 != 0 && !vow(p1) {
                        // e muta
                    } else if n1 == b'E' || n1 == b'A' {
                        adv = 2;
                        put(I, &mut ph, &mut np);
                    } else if n1 == b'Y' {
                        adv = 2;
                        put(E, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else if n1 == b'W' {
                        adv = 2;
                        put(Y, &mut ph, &mut np);
                        put(U, &mut ph, &mut np);
                    } else if n1 == b'R' && k + 2 >= m {
                        adv = 2;
                        put(ER, &mut ph, &mut np);
                    } else if k == m - 1 {
                        put(I, &mut ph, &mut np);
                    } else {
                        put(E, &mut ph, &mut np);
                    }
                }
                b'I' => {
                    if n1 == b'G' && n2 == b'H' {
                        adv = 3;
                        put(A, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else if n1 == b'E' {
                        adv = 2;
                        put(I, &mut ph, &mut np);
                    } else if magic(ki) {
                        put(A, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else {
                        put(IH, &mut ph, &mut np);
                    }
                }
                b'O' => {
                    if n1 == b'O' {
                        adv = 2;
                        put(U, &mut ph, &mut np);
                    } else if n1 == b'U' {
                        adv = 2;
                        put(A, &mut ph, &mut np);
                        put(W, &mut ph, &mut np);
                    } else if n1 == b'W' || n1 == b'A' {
                        adv = 2;
                        put(O, &mut ph, &mut np);
                        put(W, &mut ph, &mut np);
                    } else if n1 == b'I' || n1 == b'Y' {
                        adv = 2;
                        put(O, &mut ph, &mut np);
                        put(Y, &mut ph, &mut np);
                    } else if magic(ki) || k == m - 1 {
                        put(O, &mut ph, &mut np);
                        put(W, &mut ph, &mut np);
                    } else if n1 == b'R' {
                        put(O, &mut ph, &mut np);
                    } else {
                        put(AA, &mut ph, &mut np);
                    }
                }
                b'U' => {
                    if magic(ki) {
                        put(Y, &mut ph, &mut np);
                        put(U, &mut ph, &mut np);
                    } else if n1 == b'R' {
                        adv = 2;
                        put(ER, &mut ph, &mut np);
                    } else {
                        put(AX, &mut ph, &mut np);
                    }
                }
                b'Y' => {
                    if k == 0 {
                        put(Y, &mut ph, &mut np);
                    } else if k == m - 1 {
                        if m <= 3 {
                            put(A, &mut ph, &mut np);
                            put(Y, &mut ph, &mut np);
                        } else {
                            put(I, &mut ph, &mut np);
                        }
                    } else {
                        put(IH, &mut ph, &mut np);
                    }
                }
                b'B' => {
                    if !(k == m - 1 && p1 == b'M') {
                        put(B, &mut ph, &mut np);
                    }
                }
                b'C' => {
                    if n1 == b'K' {
                        adv = 2;
                        put(K, &mut ph, &mut np);
                    } else if n1 == b'H' {
                        adv = 2;
                        put(CH, &mut ph, &mut np);
                    } else if matches!(n1, b'E' | b'I' | b'Y') {
                        put(S, &mut ph, &mut np);
                    } else {
                        put(K, &mut ph, &mut np);
                    }
                }
                b'D' => {
                    if n1 == b'G' && matches!(n2, b'E' | b'I') {
                        adv = 2;
                        put(J, &mut ph, &mut np);
                    } else {
                        put(D, &mut ph, &mut np);
                    }
                }
                b'F' => put(F, &mut ph, &mut np),
                b'G' => {
                    if n1 == b'H' {
                        adv = 2;
                        if !(k > 0 && vow(p1)) {
                            put(G, &mut ph, &mut np);
                        }
                    } else if p1 == b'N' && k == m - 1 {
                    } else if matches!(n1, b'E' | b'I' | b'Y') && k + 2 < m + 1 && k != 0 {
                        put(J, &mut ph, &mut np);
                    } else {
                        put(G, &mut ph, &mut np);
                    }
                }
                b'H' => put(HH, &mut ph, &mut np),
                b'J' => put(J, &mut ph, &mut np),
                b'K' => {
                    if !(k == 0 && n1 == b'N') {
                        put(K, &mut ph, &mut np);
                    }
                }
                b'L' => put(L, &mut ph, &mut np),
                b'M' => put(M, &mut ph, &mut np),
                b'N' => {
                    if n1 == b'G' && (k + 2 >= m || !vow(n2)) {
                        adv = 2;
                        put(NG, &mut ph, &mut np);
                    } else if n1 == b'K' {
                        put(NG, &mut ph, &mut np);
                    } else {
                        put(N, &mut ph, &mut np);
                    }
                }
                b'P' => {
                    if n1 == b'H' {
                        adv = 2;
                        put(F, &mut ph, &mut np);
                    } else {
                        put(P, &mut ph, &mut np);
                    }
                }
                b'Q' => {
                    if n1 == b'U' {
                        adv = 2;
                    }
                    put(K, &mut ph, &mut np);
                    put(W, &mut ph, &mut np);
                }
                b'R' => put(R, &mut ph, &mut np),
                b'S' => {
                    if n1 == b'H' {
                        adv = 2;
                        put(SH, &mut ph, &mut np);
                    } else if vow(p1) && vow(n1) {
                        put(Z, &mut ph, &mut np);
                    } else {
                        put(S, &mut ph, &mut np);
                    }
                }
                b'T' => {
                    if n1 == b'H' {
                        adv = 2;
                        put(if dh { DH } else { TH }, &mut ph, &mut np);
                    } else if n1 == b'I' && n2 == b'O' && at(ki + 3) == b'N' {
                        adv = 3;
                        put(SH, &mut ph, &mut np);
                        put(AX, &mut ph, &mut np);
                    } else if n1 == b'C' && n2 == b'H' {
                        adv = 3;
                        put(CH, &mut ph, &mut np);
                    } else {
                        put(T, &mut ph, &mut np);
                    }
                }
                b'V' => put(V, &mut ph, &mut np),
                b'W' => {
                    if n1 == b'H' {
                        adv = 2;
                        put(W, &mut ph, &mut np);
                    } else if n1 != b'R' {
                        put(W, &mut ph, &mut np);
                    }
                }
                b'X' => {
                    put(K, &mut ph, &mut np);
                    put(S, &mut ph, &mut np);
                }
                b'Z' => put(Z, &mut ph, &mut np),
                _ => {}
            }
            for q in 0..np {
                Self::put(self, out, ph[q], src);
            }
            k += adv;
        }
    }

    fn g2p_it(&mut self, n: usize) -> usize {
        let mut out = 0usize;
        let vowel_l = |c: u8| matches!(c, b'A' | b'E' | b'I' | b'O' | b'U');
        let mut i = 0usize;
        while i < n {
            let l = |k: usize| if k < n { self.letters[k] } else { 0 };
            let c = l(i);
            let nx = l(i + 1);
            let nn = l(i + 2);
            let pv = if i > 0 { l(i - 1) } else { 0 };
            let src = self.lsrc[i];
            let mut adv = 1;
            let ph: Option<u8> = match c {
                b' ' => Some(SIL),
                b'-' | b'/' | b'#' => Some(PAUSE),
                b'A' => Some(A),
                b'E' => Some(E),
                b'I' | b'Y' | b'J' => Some(I),
                b'O' => Some(O),
                b'U' | b'W' => Some(U),
                b'C' => {
                    if nx == b'C' {
                        Self::put(self, &mut out, GEM, src);
                        None
                    } else if nx == b'I' && matches!(nn, b'A' | b'O' | b'U') {
                        adv = 2;
                        Some(CH)
                    } else if nx == b'H' {
                        adv = 2;
                        Some(K)
                    } else if nx == b'E' || nx == b'I' {
                        Some(CH)
                    } else {
                        Some(K)
                    }
                }
                b'G' => {
                    if nx == b'G' {
                        Self::put(self, &mut out, GEM, src);
                        None
                    } else if nx == b'N' {
                        adv = 2;
                        Some(NY)
                    } else if nx == b'L' && nn == b'I' {
                        adv = if vowel_l(l(i + 3)) { 3 } else { 2 };
                        Some(LY)
                    } else if nx == b'H' {
                        adv = 2;
                        Some(G)
                    } else if nx == b'I' && matches!(nn, b'A' | b'O' | b'U') {
                        adv = 2;
                        Some(J)
                    } else if nx == b'E' || nx == b'I' {
                        Some(J)
                    } else {
                        Some(G)
                    }
                }
                b'S' => {
                    if nx == b'S' {
                        Self::put(self, &mut out, GEM, src);
                        None
                    } else if nx == b'C' && nn == b'I' && matches!(l(i + 3), b'A' | b'O' | b'U') {
                        adv = 3;
                        Some(SH)
                    } else if nx == b'C' && (nn == b'E' || nn == b'I') {
                        adv = 2;
                        Some(SH)
                    } else if (vowel_l(pv) && vowel_l(nx)) || matches!(nx, b'B' | b'D' | b'G' | b'L' | b'M' | b'N' | b'R' | b'V') {
                        Some(Z)
                    } else {
                        Some(S)
                    }
                }
                b'Z' => {
                    if nx == b'Z' {
                        Self::put(self, &mut out, GEM, src);
                        None
                    } else if vowel_l(pv) && vowel_l(nx) {
                        Some(DZ)
                    } else {
                        Some(TS)
                    }
                }
                b'Q' | b'K' => Some(K),
                b'X' => {
                    Self::put(self, &mut out, K, src);
                    Some(S)
                }
                b'H' => None,
                b'B' | b'D' | b'F' | b'L' | b'M' | b'N' | b'P' | b'R' | b'T' | b'V' => {
                    if nx == c {
                        Self::put(self, &mut out, GEM, src);
                        None
                    } else {
                        Some(match c {
                            b'B' => B,
                            b'D' => D,
                            b'F' => F,
                            b'L' => L,
                            b'M' => M,
                            b'N' => N,
                            b'P' => P,
                            b'R' => R,
                            b'T' => T,
                            _ => V,
                        })
                    }
                }
                _ => None,
            };
            if let Some(p) = ph {
                Self::put(self, &mut out, p, src);
            }
            i += adv;
        }
        out
    }

    fn convert(&mut self) {
        let mut n = 0usize;
        let len = self.text_len as usize;
        for i in 0..len {
            let c = self.text[i].to_ascii_uppercase();
            let src = i as u8;
            let en = self.cfg.lang == 1;
            match c {
                b'0' if en => self.push_letters(&mut n, b"ZIRO", src),
                b'1' if en => self.push_letters(&mut n, b"WUN", src),
                b'2' if en => self.push_letters(&mut n, b"TU", src),
                b'3' if en => self.push_letters(&mut n, b"THREE", src),
                b'4' if en => self.push_letters(&mut n, b"FOR", src),
                b'5' if en => self.push_letters(&mut n, b"FIGHV", src),
                b'6' if en => self.push_letters(&mut n, b"SIX", src),
                b'7' if en => self.push_letters(&mut n, b"SEVEN", src),
                b'8' if en => self.push_letters(&mut n, b"EYT", src),
                b'9' if en => self.push_letters(&mut n, b"NIGHN", src),
                b'+' if en => self.push_letters(&mut n, b"PLUS", src),
                b'*' if en => self.push_letters(&mut n, b"TIGHMZ", src),
                b'0' => self.push_letters(&mut n, b"ZERO", src),
                b'1' => self.push_letters(&mut n, b"UNO", src),
                b'2' => self.push_letters(&mut n, b"DUE", src),
                b'3' => self.push_letters(&mut n, b"TRE", src),
                b'4' => self.push_letters(&mut n, b"QUATTRO", src),
                b'5' => self.push_letters(&mut n, b"CINQUE", src),
                b'6' => self.push_letters(&mut n, b"SEI", src),
                b'7' => self.push_letters(&mut n, b"SETTE", src),
                b'8' => self.push_letters(&mut n, b"OTTO", src),
                b'9' => self.push_letters(&mut n, b"NOVE", src),
                b'+' => self.push_letters(&mut n, b"PIU", src),
                b'*' => self.push_letters(&mut n, b"PER", src),
                _ => self.push_letters(&mut n, &[c], src),
            }
            if c.is_ascii_digit() || c == b'+' || c == b'*' {
                self.push_letters(&mut n, b" ", src);
            }
        }
        let out = if self.cfg.lang == 1 { self.g2p_en(n) } else { self.g2p_it(n) };
        // toglie pause iniziali e doppie
        let mut w = 0usize;
        for r in 0..out {
            let p = self.ph[r];
            if (p == SIL || p == PAUSE) && (w == 0 || matches!(self.ph[w - 1], SIL | PAUSE)) {
                continue;
            }
            self.ph[w] = p;
            self.cidx[w] = self.cidx[r];
            w += 1;
        }
        while w > 0 && matches!(self.ph[w - 1], SIL | PAUSE) {
            w -= 1;
        }
        self.len = w;
        self.syllabify();
    }

    fn syllabify(&mut self) {
        let len = self.len;
        let mut word_start = true;
        let mut prev_vowel: Option<usize> = None;
        for i in 0..len {
            let p = self.ph[i] & PH_MASK;
            self.ph[i] = p;
            if matches!(p, SIL | PAUSE) {
                word_start = true;
                prev_vowel = None;
                continue;
            }
            if word_start {
                self.ph[i] |= FLAG_WORD | FLAG_SYL;
                word_start = false;
            }
            if is_vowel(p) {
                if let Some(pv) = prev_vowel {
                    let between = i - pv - 1;
                    let boundary = if between == 0 {
                        i
                    } else {
                        let last = self.ph[i - 1] & PH_MASK;
                        let before = if between >= 2 { self.ph[i - 2] & PH_MASK } else { 0 };
                        if between >= 2 && matches!(last, L | R) && matches!(before, P | B | T | D | K | G | F | V) {
                            i - 2
                        } else {
                            i - 1
                        }
                    };
                    self.ph[boundary] |= FLAG_SYL;
                }
                prev_vowel = Some(i);
            }
        }
    }

    // ---------------------------------------------------------------- riproduzione e sintesi
    fn advance(&mut self) {
        // velocita': da 0.5x (max) a ~10x piu' lenta (min), curva esponenziale
        let inv = (32_767 - i32::from(self.cfg.speed)) as u32;
        let scale = ((96u64 * u64::from(exp2_q16((inv * 17_612) >> 15))) >> 16) as i32;
        // sicurezza: se per piu' di due giri completi non esce nessun segmento (testo fatto solo di pause)
        // si ferma, invece di girare per sempre dentro l'interrupt audio
        let mut guard = 3 * (self.len as u32 + 2);
        loop {
            if guard == 0 {
                self.active = false;
                self.vo_tgt = 0;
                self.no_tgt = 0;
                return;
            }
            guard -= 1;
            if !self.active || self.len == 0 {
                self.vo_tgt = 0;
                self.no_tgt = 0;
                return;
            }
            if self.idx >= self.until || self.idx >= self.len {
                if self.cfg.on && self.cfg.trig == 0 {
                    self.idx = 0;
                    self.until = self.len;
                    self.seg = 0;
                    continue;
                }
                self.active = false;
                continue;
            }
            let ph = self.ph[self.idx] & PH_MASK;
            let s = segs(ph)[usize::from(self.seg.min(1))];
            if s.d == 0 {
                self.idx += 1;
                self.seg = 0;
                continue;
            }
            if self.left == 0 {
                // entra nel segmento
                self.left = ((i32::from(s.d) * scale) >> 8).clamp(1, 4_000) as u16;
                self.vo_tgt = i32::from(s.vo);
                self.no_tgt = i32::from(s.no);
                self.f_tgt = s.f;
                if s.nf != 0 {
                    self.nf_cur = i32::from(s.nf);
                }
            }
            self.left -= 1;
            if self.left == 0 {
                if self.seg == 0 && segs(ph)[1].d != 0 {
                    self.seg = 1;
                } else {
                    self.seg = 0;
                    self.idx += 1;
                }
            }
            return;
        }
    }

    /// Aggiunge la voce al bus stereo (Q23).
    pub fn render_add(&mut self, out: &mut [[i32; 2]]) {
        self.render_each(out.len(), |j, o| {
            out[j][0] += o;
            out[j][1] += o;
        });
    }

    /// Scrive la voce mono (Q23) in `out`; azzera se spenta.
    pub fn render_mono(&mut self, out: &mut [i32]) {
        for o in out.iter_mut() {
            *o = 0;
        }
        self.render_each(out.len(), |j, o| out[j] = o);
    }

    fn render_each(&mut self, n: usize, mut sink: impl FnMut(usize, i32)) {
        if !self.cfg.on {
            self.vo_cur = 0;
            self.no_cur = 0;
            return;
        }
        self.advance();
        let glide = |cur: i32, tgt: i32| if (tgt - cur).abs() <= 1 { tgt } else { cur + (tgt - cur) / 2 };
        self.vo_cur = glide(self.vo_cur, self.vo_tgt);
        self.no_cur = glide(self.no_cur, self.no_tgt);
        let voice = VOICES[usize::from(self.cfg.voice % VOICE_COUNT)];
        let fshift = 256 + (((i32::from(self.cfg.formant) - 16_384) * 100) >> 14); // +-39%
        let fscale = (i32::from(voice.fscale) * fshift) >> 8;
        let mut fc = [0i32; 3];
        let mut qc = [0i32; 3];
        let bw = [90, 130, 220];
        for k in 0..3 {
            self.f_cur[k] = glide(self.f_cur[k], i32::from(self.f_tgt[k]));
            let f = ((self.f_cur[k] * fscale) >> 8).clamp(120, 6_000);
            fc[k] = ((f * 2390) >> 10).min(15_000);
            qc[k] = ((bw[k] * 32_768) / f).clamp(1_800, 32_000);
        }
        let nfreq = (self.nf_cur * fscale >> 8).clamp(500, 7_000);
        let nf = ((nfreq * 2390) >> 10).min(15_000);
        // intonazione
        let semis = i32::from(voice.semi) + (((i32::from(self.cfg.pitch) - 16_384) * 12) >> 14);
        let cents = semis * 100;
        let ratio = pitch_ratio_q16(self.note, cents);
        self.vib_ph = self.vib_ph.wrapping_add(u32::from(voice.vib_rate) * 3_000_000);
        let vib = (sin_q15((self.vib_ph >> 16) as u16) * i32::from(voice.vib)) >> 15; // centesimi
        let ratio = (i64::from(ratio) + (i64::from(ratio) * i64::from(vib) * 58) / 100_000).max(1) as u32;
        let inc = ((u64::from(ratio) * 4_294_967_296) / (100 * 65_536)) as u32;
        let inc2 = inc + ((u64::from(inc) * u64::from(voice.detune) * 58) / 100_000) as u32;
        let breath = i32::from(voice.breath);
        let gains = [32_767i32, 24_000, 12_000];
        let level = i32::from(self.cfg.level);
        let vo = self.vo_cur;
        let no = self.no_cur;
        let amp = if voice.breath == 255 { 0 } else { vo };
        for j in 0..n {
            self.phase = self.phase.wrapping_add(inc);
            let mut saw = (self.phase >> 16) as i32 - 32_768;
            if voice.detune > 0 {
                self.phase2 = self.phase2.wrapping_add(inc2);
                saw = (saw + ((self.phase2 >> 16) as i32 - 32_768)) >> 1;
            }
            // tilt spettrale
            self.lp += (saw - self.lp) >> 2;
            let glottal = self.lp;
            let noise = self.rng.bipolar_q15();
            let exc_v = (glottal * amp * (255 - breath)) >> 16;
            let exc_b = (noise * vo * (if breath == 255 { 255 } else { breath })) >> 16;
            let exc = clip16((exc_v >> 1) + (exc_b >> 1));
            let mut y = 0;
            for k in 0..3 {
                y += (self.svf[k].band(exc, fc[k], qc[k]) * gains[k]) >> 15;
            }
            let fric = self.nsvf.band((noise * no) >> 8, nf, 11_000);
            let mut s = (y * 2 + fric).clamp(-32_767, 32_767);
            if voice.ring {
                self.ring_ph = self.ring_ph.wrapping_add(6_400_000);
                s = if self.ring_ph & 0x8000_0000 == 0 { s } else { -s };
            }
            let o = ((s * level) >> 15) << 8;
            sink(j, o);
        }
    }
}
