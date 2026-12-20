//! Drum machine sintetica a sei voci (cassa, rullante, clap, hat chiusa, hat aperta, perc).
//! Solo interi, nessuna allocazione. Le voci sono sintesi "analogica": cassa con caduta di pitch,
//! rullante a due toni piu' rumore, clap a raffica, hat dai quattro quadri inarmonici, perc FM.
//! Uscita in dominio Q15 (come la catena FX), stereo.

use crate::fixed::*;

pub const VOICES: usize = 6;
pub const NAMES: [&str; VOICES] = ["KICK", "SNARE", "CLAP", "C HAT", "O HAT", "PERC"];
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const CLAP: usize = 2;
pub const CHAT: usize = 3;
pub const OHAT: usize = 4;
pub const PERC: usize = 5;

const HZ_Q32: u32 = 97_392; // 2^32 / 44100
const ONE24: i32 = 1 << 24;

#[derive(Clone, Copy, Debug)]
pub struct DrumCfg {
    /// Livello generale 0..=32767.
    pub level: u16,
    /// Intonazione, 16384 = centro (+-1 ottava).
    pub tune: u16,
    /// Durata, 16384 = centro (x0.5 .. x2).
    pub decay: u16,
    /// Livello di ogni voce.
    pub mix: [u16; VOICES],
    /// Saturazione 0..=32767.
    pub drive: u16,
    /// Ducking del granulare sulla cassa 0..=32767.
    pub duck: u16,
    /// Invio al riverbero 0..=32767.
    pub rev: u16,
    /// 0 = analogico generico, 1 = stile 808, 2 = glitch (click, ping sinusoidali, impulsi di rumore).
    pub sound: u8,
    /// 0 = solo uscita diretta, 1 = solo nel granulare, 2 = entrambi.
    pub route: u8,
}

impl DrumCfg {
    pub const fn new() -> Self {
        DrumCfg { level: 24_000, tune: 16_384, decay: 16_384, mix: [30_000, 26_000, 24_000, 20_000, 18_000, 18_000], drive: 6_000, duck: 0, rev: 8_000, sound: 0, route: 0 }
    }
}

impl Default for DrumCfg {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
struct V {
    on: bool,
    vel: i32,
    t: u32,
    ph: u32,
    ph2: u32,
    inc: u32,
    inc2: u32,
    pe: i32,
    pdec: i32,
    amp: i32,
    adec: i32,
    amp2: i32,
    adec2: i32,
    ng: i32,
    ndec: i32,
    lo: i32,
    band: i32,
    f: i32,
    q: i32,
    hph: [u32; 4],
    hinc: [u32; 4],
    tail: i32,
}

impl V {
    const OFF: V = V {
        on: false,
        vel: 0,
        t: 0,
        ph: 0,
        ph2: 0,
        inc: 0,
        inc2: 0,
        pe: 0,
        pdec: 0,
        amp: 0,
        adec: 0,
        amp2: 0,
        adec2: 0,
        ng: 0,
        ndec: 0,
        lo: 0,
        band: 0,
        f: 0,
        q: 0,
        hph: [0; 4],
        hinc: [0; 4],
        tail: 0,
    };
}

pub struct Drums {
    cfg: DrumCfg,
    v: [V; VOICES],
    rng: u32,
    duck: i32,
}

/// Moltiplicatore di decadimento per costante di tempo `tau` (campioni), Q16.
fn decay_q16(tau: i32) -> i32 {
    65_536 - 65_536 / tau.max(8)
}

#[inline]
fn mulq(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

/// Rapporto 2^((x-16384)/16384 * span_oct) in Q16.
fn ratio(x: u16, span_q12: i32) -> i32 {
    let d = ((i32::from(x) - 16_384) * span_q12) >> 14;
    (exp2_q16((4_096 + d).clamp(0, 14 * 4_096) as u32) >> 1) as i32
}

impl Drums {
    pub const fn new() -> Self {
        Drums { cfg: DrumCfg::new(), v: [V::OFF; VOICES], rng: 0x1234_5678, duck: 0 }
    }

    pub fn reset_fields(&mut self) {
        self.cfg = DrumCfg::new();
        self.rng = 0x1234_5678;
    }

    pub fn set_cfg(&mut self, cfg: &DrumCfg) {
        self.cfg = *cfg;
    }

    pub fn cfg(&self) -> &DrumCfg {
        &self.cfg
    }

    /// Inviluppo di ducking 0..=32767 (la cassa che suona), per abbassare il granulare.
    pub fn duck(&self) -> i32 {
        (self.duck * i32::from(self.cfg.duck)) >> 15
    }

    pub fn active(&self) -> bool {
        self.v.iter().any(|v| v.on)
    }

    /// Ultimo colpo di ogni voce attivo: maschera dei bit voce.
    pub fn active_mask(&self) -> u8 {
        let mut m = 0;
        for (i, v) in self.v.iter().enumerate() {
            if v.on {
                m |= 1 << i;
            }
        }
        m
    }

    fn noise(&mut self) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as i32) >> 17 // +-16383
    }

    /// Fa suonare una voce. `vel` 1..=127.
    pub fn trigger(&mut self, voice: usize, vel: u8) {
        if voice >= VOICES {
            return;
        }
        let vel_q = (i32::from(vel.clamp(1, 127)) * 32_767) / 127;
        let tune = ratio(self.cfg.tune, 4_096); // Q16
        let dec = ratio(self.cfg.decay, 4_096); // Q16
        let hz = |h: i32| -> u32 { ((i64::from(h.max(1)) * i64::from(tune) >> 16) as u64 * u64::from(HZ_Q32)) as u32 };
        let tau = |t: i32| -> i32 { ((i64::from(t) * i64::from(dec)) >> 16) as i32 };
        let mut s = V::OFF;
        s.on = true;
        s.vel = vel_q;
        let k808 = self.cfg.sound == 1;
        let rn = self.noise(); // +-16383: piccola casualita' per il glitch
        match voice {
            KICK if self.cfg.sound == 2 => {
                // impulso grave brevissimo, quasi un "thud" digitale
                s.inc = hz(58);
                s.pe = 65_536;
                s.pdec = decay_q16(120);
                s.amp = ONE24;
                s.adec = decay_q16(tau(2_600));
                s.ng = ONE24 / 5;
                s.ndec = decay_q16(12);
            }
            SNARE if self.cfg.sound == 2 => {
                // tick di rumore filtrato, secco
                s.amp2 = ONE24;
                s.adec2 = decay_q16(tau(700));
                s.f = 11_000;
                s.q = 9_000;
                s.ng = ONE24 / 2;
                s.ndec = decay_q16(14);
            }
            CLAP if self.cfg.sound == 2 => {
                // click: pochi campioni di rumore
                s.amp = 0;
                s.amp2 = ONE24;
                s.adec2 = decay_q16(tau(160));
                s.f = 13_000;
                s.q = 9_500;
                s.ng = ONE24;
                s.ndec = decay_q16(tau(40));
            }
            CHAT if self.cfg.sound == 2 => {
                // ping sinusoidale acuto, cortissimo
                s.inc = hz(5_200 + rn / 8);
                s.amp = ONE24 * 7 / 10;
                s.adec = decay_q16(tau(420));
            }
            OHAT if self.cfg.sound == 2 => {
                // ping medio con piccola caduta
                s.inc = hz(2_400 + rn / 4);
                s.pe = 6_000;
                s.pdec = decay_q16(700);
                s.amp = ONE24 * 8 / 10;
                s.adec = decay_q16(tau(2_800));
            }
            PERC if self.cfg.sound == 2 => {
                // zap digitale FM a intonazione casuale
                s.inc = hz(900 + rn / 6 + 2_048);
                s.inc2 = ((u64::from(s.inc) * 5) >> 1) as u32;
                s.pe = 12_000;
                s.pdec = decay_q16(500);
                s.amp = ONE24 * 8 / 10;
                s.adec = decay_q16(tau(1_100));
                s.amp2 = ONE24 / 2;
                s.adec2 = decay_q16(tau(400));
            }
            KICK if k808 => {
                // 808: sinusoide lunga a ~50 Hz, breve caduta di pitch, quasi nessun click
                s.inc = hz(50);
                s.pe = 2 * 65_536;
                s.pdec = decay_q16(380);
                s.amp = ONE24;
                s.adec = decay_q16(tau(17_500));
                s.ng = ONE24 / 12;
                s.ndec = decay_q16(40);
            }
            SNARE if k808 => {
                // 808: due toni (~180/330 Hz) brevi e rumore filtrato piu' lungo
                s.inc = hz(180);
                s.inc2 = hz(330);
                s.pe = 9_000;
                s.pdec = decay_q16(180);
                s.amp = ONE24 * 5 / 10;
                s.adec = decay_q16(tau(1_900));
                s.amp2 = ONE24;
                s.adec2 = decay_q16(tau(6_800));
                s.f = 8_400;
                s.q = 8_000;
                s.ng = ONE24 / 6;
                s.ndec = decay_q16(60);
            }
            CLAP if k808 => {
                s.amp = ONE24;
                s.adec = decay_q16(tau(300));
                s.amp2 = ONE24;
                s.f = 2_600;
                s.q = 7_000;
                s.tail = decay_q16(tau(4_800));
            }
            CHAT | OHAT if k808 => {
                // 808: sei onde quadre metalliche (qui quattro) sopra i 5 kHz
                let ratios: [i32; 4] = [205, 297, 331, 395];
                for k in 0..4 {
                    s.hinc[k] = hz(ratios[k] * 4);
                }
                s.amp = ONE24;
                s.adec = if voice == CHAT { decay_q16(tau(1_300)) } else { decay_q16(tau(9_000)) };
                s.f = 12_000;
                s.q = 9_800;
                s.ng = ONE24 / 5;
                s.ndec = s.adec;
            }
            PERC if k808 => {
                // 808: tom/conga intonato con caduta di pitch
                s.inc = hz(135);
                s.inc2 = 0;
                s.pe = 28_000;
                s.pdec = decay_q16(1_800);
                s.amp = ONE24;
                s.adec = decay_q16(tau(8_000));
                s.amp2 = 0;
                s.adec2 = decay_q16(10);
            }
            KICK => {
                s.inc = hz(47);
                s.pe = 3 * 65_536; // parte a ~4x la frequenza finale
                s.pdec = decay_q16(560);
                s.amp = ONE24;
                s.adec = decay_q16(tau(9_500));
                s.ng = ONE24 / 3;
                s.ndec = decay_q16(70);
            }
            SNARE => {
                s.inc = hz(186);
                s.inc2 = hz(332);
                s.pe = 20_000;
                s.pdec = decay_q16(260);
                s.amp = ONE24 * 6 / 10;
                s.adec = decay_q16(tau(2_300));
                s.amp2 = ONE24 * 9 / 10; // rumore
                s.adec2 = decay_q16(tau(5_800));
                s.f = 7_800; // band-pass ~3.3 kHz
                s.q = 9_000;
                s.ng = ONE24 / 4; // schiocco iniziale
                s.ndec = decay_q16(90);
            }
            CLAP => {
                s.amp = ONE24;
                s.adec = decay_q16(tau(280));
                s.amp2 = ONE24;
                s.f = 3_000; // ~1.3 kHz
                s.q = 7_500;
                s.tail = decay_q16(tau(3_800));
            }
            CHAT | OHAT => {
                let ratios: [i32; 4] = [304, 370, 523, 800];
                for k in 0..4 {
                    s.hinc[k] = hz(ratios[k] * 2);
                }
                s.amp = ONE24;
                s.adec = if voice == CHAT { decay_q16(tau(1_700)) } else { decay_q16(tau(12_500)) };
                s.f = 11_500; // high-pass ~5 kHz
                s.q = 9_500;
                s.ng = ONE24 / 3;
                s.ndec = s.adec;
            }
            _ => {
                s.inc = hz(330);
                s.inc2 = ((u64::from(s.inc) * 3) >> 1) as u32;
                s.pe = 30_000;
                s.pdec = decay_q16(900);
                s.amp = ONE24;
                s.adec = decay_q16(tau(4_600));
                s.amp2 = ONE24; // indice FM (1.0 = +-mezzo ciclo)
                s.adec2 = decay_q16(tau(1_600));
            }
        }
        if voice == CHAT {
            self.v[OHAT].on = false; // la chiusa taglia l'aperta
        }
        self.v[voice] = s;
    }

    /// Riempie `out` (stereo Q15, sovrascrive).
    pub fn render(&mut self, out: &mut [[i32; 2]]) {
        for f in out.iter_mut() {
            *f = [0, 0];
        }
        if !self.active() {
            self.duck -= self.duck >> 3;
            return;
        }
        let lvl = i32::from(self.cfg.level);
        let mut kick_env = 0;
        for vi in 0..VOICES {
            if !self.v[vi].on {
                continue;
            }
            let g = (i32::from(self.cfg.mix[vi]) * lvl) >> 15;
            let (pl, pr) = match vi {
                CHAT => (24_000, 30_000),
                OHAT => (30_000, 22_000),
                PERC => (20_000, 32_767),
                _ => (28_000, 28_000),
            };
            for j in 0..out.len() {
                if !self.v[vi].on {
                    break;
                }
                let nz = self.noise();
                let s = &mut self.v[vi];
                let x = s.step(vi, nz);
                if vi == KICK {
                    kick_env = kick_env.max(s.amp >> 9);
                }
                let x = (((x * s.vel) >> 15) * g) >> 15;
                out[j][0] += (x * pl) >> 15;
                out[j][1] += (x * pr) >> 15;
            }
        }
        // saturazione morbida cubica
        let gain = 32_768 + i32::from(self.cfg.drive) * 3;
        for f in out.iter_mut() {
            for c in 0..2 {
                let z = ((f[c] * (gain >> 3)) >> 12).clamp(-32_767, 32_767);
                let z3 = (((z * z) >> 15) * z) >> 15;
                f[c] = (3 * z - z3) >> 1;
            }
        }
        self.duck = if kick_env > self.duck { kick_env } else { self.duck - (self.duck >> 6) };
    }
}

impl V {
    #[inline]
    fn bp(&mut self, x: i32) -> (i32, i32) {
        self.lo = clip16(self.lo + ((self.f * self.band) >> 14));
        let hi = clip16(x - self.lo - ((self.q * self.band) >> 15));
        self.band = clip16(self.band + ((self.f * hi) >> 14));
        ((self.band * self.q) >> 15, hi)
    }

    /// Un campione della voce `vi`, rumore `nz` (+-16383). Ritorna +-~20000.
    #[inline]
    fn step(&mut self, vi: usize, nz: i32) -> i32 {
        match vi {
            KICK => {
                let inc = self.inc.wrapping_add(((i64::from(self.inc) * i64::from(self.pe)) >> 16) as u32);
                self.ph = self.ph.wrapping_add(inc);
                self.pe = mulq(self.pe, self.pdec);
                let mut x = (sin_q15((self.ph >> 16) as u16) * (self.amp >> 9)) >> 15;
                x += (nz * (self.ng >> 9)) >> 14;
                self.ng = mulq(self.ng, self.ndec);
                self.amp = mulq(self.amp, self.adec);
                if self.amp < 40_000 {
                    self.on = false;
                }
                (x * 22_000) >> 15
            }
            SNARE => {
                let pf = 65_536 + self.pe;
                self.ph = self.ph.wrapping_add(((u64::from(self.inc) * pf as u64) >> 16) as u32);
                self.ph2 = self.ph2.wrapping_add(((u64::from(self.inc2) * pf as u64) >> 16) as u32);
                self.pe = mulq(self.pe, self.pdec);
                let body = ((sin_q15((self.ph >> 16) as u16) + sin_q15((self.ph2 >> 16) as u16) * 3 / 4) * (self.amp >> 9)) >> 15;
                let (bpf, _) = self.bp(nz * 2);
                let wires = (bpf * (self.amp2 >> 9)) >> 15;
                let snap = (nz * (self.ng >> 9)) >> 14;
                self.amp = mulq(self.amp, self.adec);
                self.amp2 = mulq(self.amp2, self.adec2);
                self.ng = mulq(self.ng, self.ndec);
                if self.amp2 < 60_000 && self.amp < 60_000 {
                    self.on = false;
                }
                ((body * 2 / 3 + wires * 2 + snap) * 20_000) >> 15
            }
            CLAP => {
                const GAP: u32 = 480;
                if self.t % GAP == 0 && self.t <= 3 * GAP {
                    self.amp = ONE24;
                }
                let (bpf, _) = self.bp(nz * 2);
                let x = (bpf * (self.amp >> 9)) >> 15;
                self.amp = if self.t < 3 * GAP { mulq(self.amp, self.adec) } else { mulq(self.amp, self.tail) };
                self.t += 1;
                if self.t > 3 * GAP && self.amp < 50_000 {
                    self.on = false;
                }
                (x * 3) >> 1
            }
            CHAT | OHAT => {
                let mut m = 0i32;
                for k in 0..4 {
                    self.hph[k] = self.hph[k].wrapping_add(self.hinc[k]);
                    m += if self.hph[k] >> 31 == 0 { 4_500 } else { -4_500 };
                }
                m += (nz * (self.ng >> 9)) >> 15;
                let (_, hi) = self.bp(m);
                let x = (hi * (self.amp >> 9)) >> 15;
                self.amp = mulq(self.amp, self.adec);
                self.ng = mulq(self.ng, self.ndec);
                if self.amp < 60_000 {
                    self.on = false;
                }
                (x * 3) >> 2
            }
            _ => {
                let pf = 65_536 + self.pe;
                self.ph = self.ph.wrapping_add(((u64::from(self.inc) * pf as u64) >> 16) as u32);
                self.ph2 = self.ph2.wrapping_add(((u64::from(self.inc2) * pf as u64) >> 16) as u32);
                self.pe = mulq(self.pe, self.pdec);
                let md = (sin_q15((self.ph2 >> 16) as u16) * (self.amp2 >> 9)) >> 15;
                let ph = ((self.ph >> 16) as i32 + md) as u16;
                let x = (sin_q15(ph) * (self.amp >> 9)) >> 15;
                self.amp = mulq(self.amp, self.adec);
                self.amp2 = mulq(self.amp2, self.adec2);
                if self.amp < 40_000 {
                    self.on = false;
                }
                (x * 20_000) >> 15
            }
        }
    }
}
