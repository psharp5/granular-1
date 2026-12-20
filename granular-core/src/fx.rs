//! Catena effetti stereo in virgola fissa, dominio Q15 (i32 con headroom +-65535).
//! Ordine: diffuse -> filtro -> saturator -> riverbero. Nessuna allocazione.

use crate::fixed::*;

pub const FILTER_TYPES: u8 = 5; // MULTI, LP, HP, BP, COMB
pub const SAT_TYPES: u8 = 5; // DIST, SRR, CRUSH, CHORUS, FLANGER
pub const REV_TYPES: u8 = 3; // PLATE S, PLATE L, ROOM
pub const FILTER_NAMES: [&str; 6] = ["MULTI", "LOWPASS", "HIPASS", "BANDPASS", "COMB", "OFF"];
pub const SAT_NAMES: [&str; 5] = ["DIST", "SRR", "CRUSH", "CHORUS", "FLANGER"];
pub const REV_NAMES: [&str; 6] = ["PLATE", "HALL", "ROOM", "ARENA", "TUNNEL", "INFINITE"];

const COMBS: usize = 6;
const COMB_LEN: [usize; COMBS] = [1116, 1277, 1422, 1557, 1188, 1356];
const COMB_BUF: usize = 1600;
const AP_LEN: [usize; 2] = [556, 441];
const AP_BUF: usize = 600;
const SPREAD: usize = 23;
const DLY: usize = 1024; // chorus/flanger
const COMB_FILT: usize = 1024; // filtro a pettine
const DIF_LEN: [usize; 2] = [113, 171];
const SHIM: usize = 2048;
/// Delay: buffer a meta' frequenza (22.05 kHz), 9216 campioni per canale = 0.42 s.
const DL: usize = 9_216;

/// Pad LAUNCH: bit dei flag `perf`.
pub mod pf {
    pub const STUT8: u32 = 1 << 0;
    pub const STUT16: u32 = 1 << 1;
    pub const STUT32: u32 = 1 << 2;
    pub const STUT3: u32 = 1 << 3;
    pub const TAPE: u32 = 1 << 4;
    pub const THROW: u32 = 1 << 5;
    pub const LOOP4: u32 = 1 << 6;
    pub const REVT: u32 = 1 << 7;
    pub const REVF: u32 = 1 << 8;
    pub const GATE16: u32 = 1 << 9;
    pub const GATE8: u32 = 1 << 10;
    pub const CRUSH: u32 = 1 << 11;
    pub const PHONE: u32 = 1 << 12;
    pub const SWEEP: u32 = 1 << 13;
    pub const DIVE: u32 = 1 << 14;
    pub const SCATTER: u32 = 1 << 15;
    pub const OCTUP: u32 = 1 << 16;
    pub const OCTDN: u32 = 1 << 17;
    pub const FIFTH: u32 = 1 << 18;
    pub const WOBBLE: u32 = 1 << 19;
    pub const ROLL: u32 = 1 << 20;
    pub const DRCUT: u32 = 1 << 21;
    pub const FILL: u32 = 1 << 22;
    pub const COUNT: usize = 23;
    pub const NAMES: [&str; COUNT] = [
        "STUT 8", "STUT 16", "STUT 32", "STUT 3", "TAPE STOP", "DUB THROW", "ECHO LOOP", "REV THROW", "REV FREEZE", "GATE 16", "GATE 8", "CRUSH", "PHONE", "SWEEP UP", "DIVE", "SCATTER", "OCT UP", "OCT DOWN", "FIFTH", "WOBBLE", "DRUM ROLL", "DRUM CUT", "DRUM FILL",
    ];
    pub const STUTTERS: u32 = STUT8 | STUT16 | STUT32 | STUT3 | LOOP4;
}

pub const MOD_TYPES: u8 = 6; // OFF, PHASER, TREMOLO, AUTOPAN, RINGMOD, WOBBLE
pub const MOD_NAMES: [&str; 6] = ["OFF", "PHASER", "TREMOLO", "AUTOPAN", "RINGMOD", "WOBBLE"];
pub const DLY_DIVS: u8 = 8;
pub const DLY_NAMES: [&str; 8] = ["1/16", "1/8T", "1/16D", "1/8", "1/4T", "1/8D", "1/4", "1/2T"];
/// Durata di ogni divisione in sedicesimi (x12): 1/16=12, 1/8T=16, 1/16D=18, 1/8=24, 1/4T=32, 1/8D=36, 1/4=48, 1/2T=64.
pub const DLY_TWELFTHS: [u32; 8] = [12, 16, 18, 24, 32, 36, 48, 64];

/// Parametri effetti gia' modulati, per blocco.
#[derive(Clone, Copy, Debug, Default)]
pub struct FxSettings {
    pub diffuse: u16,
    pub filter_type: u8,
    pub cutoff: u16,
    pub reso: u16,
    pub sat_type: u8,
    pub sat: u16,
    pub rev_type: u8,
    pub reverb: u16,
    pub shimmer: u16,
    pub tail: u16,
    pub tone: u16,
    // delay
    pub dly_len: u32,
    pub dly_fb: u16,
    pub dly_tone: u16,
    pub dly_mix: u16,
    pub dly_spread: u16,
    pub dly_wow: u16,
    // modulazione
    pub mod_type: u8,
    pub mod_rate: u16,
    pub mod_depth: u16,
    pub mod_mix: u16,
    // invii della batteria
    pub drum_rev: u16,
    // pad launch
    pub perf: u32,
    /// Campioni per quarto.
    pub beat: u32,
}

#[derive(Clone, Copy)]
struct Svf {
    low: i32,
    band: i32,
}

impl Svf {
    const fn new() -> Self {
        Svf { low: 0, band: 0 }
    }
    /// Chamberlin: f in Q14 (<= 16384), q in Q15 (<= 32767). Uscite: (low, band, high).
    #[inline]
    fn run(&mut self, x: i32, f: i32, q: i32) -> (i32, i32, i32) {
        self.low = clip16(self.low + ((f * self.band) >> 14));
        let high = clip16(x - self.low - ((q * self.band) >> 15));
        self.band = clip16(self.band + ((f * high) >> 14));
        (self.low, self.band, high)
    }
}

pub struct Fx {
    // diffuse: 2 allpass per canale
    dif: [[[i32; 200]; 2]; 2],
    dif_i: [[usize; 2]; 2],
    // filtro
    svf: [Svf; 2],
    comb_f: [[i16; COMB_FILT]; 2],
    comb_i: usize,
    // saturator
    srr_hold: [i32; 2],
    srr_n: u32,
    dly: [[i16; DLY]; 2],
    dly_i: usize,
    mod_ph: u32,
    fl_fb: [i32; 2],
    // riverbero
    comb: [[[i16; COMB_BUF]; COMBS]; 2],
    comb_pos: [[usize; COMBS]; 2],
    comb_lp: [[i32; COMBS]; 2],
    ap: [[[i16; AP_BUF]; 2]; 2],
    ap_pos: [[usize; 2]; 2],
    shim: [i16; SHIM],
    shim_w: usize,
    shim_ph: u32,
    // delay
    dlx: [[i16; DL]; 2],
    dlx_w: usize,
    dlx_sub: u8,
    dlx_acc: [i32; 2],
    dlx_lp: [i32; 2],
    dc_x: [i32; 2],
    dc_y: [i32; 2],
    dlx_ph: u32,
    // stutter
    fz: bool,
    fz_start: usize,
    fz_cnt: u32,
    // modulazione
    md_ph: u32,
    md_x1: [[i32; 4]; 2],
    md_y1: [[i32; 4]; 2],
    md_fb: [i32; 2],
    md_lp: [i32; 2],
    ring_ph: u32,
    // pad
    psvf: [Svf; 2],
    p_t: u32,
    gate_ph: u32,
    gate_g: i32,
    pc_hold: [i32; 2],
    pc_n: u32,
}

impl Fx {
    pub const fn new() -> Self {
        Fx {
            dif: [[[0; 200]; 2]; 2],
            dif_i: [[0; 2]; 2],
            svf: [Svf::new(); 2],
            comb_f: [[0; COMB_FILT]; 2],
            comb_i: 0,
            srr_hold: [0; 2],
            srr_n: 0,
            dly: [[0; DLY]; 2],
            dly_i: 0,
            mod_ph: 0,
            fl_fb: [0; 2],
            comb: [[[0; COMB_BUF]; COMBS]; 2],
            comb_pos: [[0; COMBS]; 2],
            comb_lp: [[0; COMBS]; 2],
            ap: [[[0; AP_BUF]; 2]; 2],
            ap_pos: [[0; 2]; 2],
            shim: [0; SHIM],
            shim_w: 0,
            shim_ph: 0,
            dlx: [[0; DL]; 2],
            dlx_w: 0,
            dlx_sub: 0,
            dlx_acc: [0; 2],
            dlx_lp: [0; 2],
            dc_x: [0; 2],
            dc_y: [0; 2],
            dlx_ph: 0,
            fz: false,
            fz_start: 0,
            fz_cnt: 0,
            md_ph: 0,
            md_x1: [[0; 4]; 2],
            md_y1: [[0; 4]; 2],
            md_fb: [0; 2],
            md_lp: [0; 2],
            ring_ph: 0,
            psvf: [Svf::new(); 2],
            p_t: 0,
            gate_ph: 0,
            gate_g: 32_767,
            pc_hold: [0; 2],
            pc_n: 0,
        }
    }

    /// Processa un blocco in place. `out` entra come Q23 (somma dei grain) ed esce Q23 saturato.
    /// `env` = livello 0..32767 dell'inviluppo piu' alto, per la modulazione del filtro (gia' in `s.cutoff`).
    /// `reverb_on` = false salta il riverbero (variante lite).
    pub fn process(&mut self, out: &mut [[i32; 2]], drums: &[[i32; 2]], s: &FxSettings, reverb_on: bool) {
        // -- coefficienti per blocco --
        let dif_g = ((i32::from(s.diffuse) * 24_000) >> 15).min(24_000);
        let (ftype, f_q14, q_q15, bypass_f) = filter_coeffs(s);
        let sat = i32::from(s.sat);
        let rev_amt = i32::from(s.reverb);
        let perf = s.perf;
        let rev_amt = if perf & pf::REVT != 0 {
            rev_amt.max(26_000)
        } else if perf & pf::REVF != 0 {
            rev_amt.max(20_000)
        } else {
            rev_amt
        };
        let rev_on = reverb_on && (rev_amt > 200 || perf & (pf::REVT | pf::REVF) != 0);
        let rev_frozen = perf & pf::REVF != 0;
        let (lens, fb, damp) = reverb_coeffs(s);
        let (fb, damp) = if rev_frozen { (31_900, damp.min(4_000)) } else { (fb, damp) };
        let rev_in_gain = if perf & pf::REVT != 0 { 5_000 } else { 2_500 };
        let shim = i32::from(s.shimmer);
        let comb_len = if ftype == 4 {
            let e = (u32::from(s.cutoff) * 9 * 4096) >> 15;
            ((1000u64 << 16) / u64::from(exp2_q16(e).max(1))).clamp(2, (COMB_FILT - 1) as u64) as usize
        } else {
            2
        };
        let comb_fb = (i32::from(s.reso) * 31_000) >> 15;

        // ---- delay, modulazione e pad: coefficienti per blocco ----
        let beat = s.beat.clamp(4_000, 60_000);
        let stut_len = if perf & pf::STUT8 != 0 {
            beat / 2
        } else if perf & pf::STUT16 != 0 {
            beat / 4
        } else if perf & pf::STUT32 != 0 {
            beat / 8
        } else if perf & pf::STUT3 != 0 {
            beat / 3
        } else if perf & pf::LOOP4 != 0 {
            beat
        } else {
            0
        };
        let stut_half = ((stut_len / 2) as usize).clamp(32, DL - 8);
        let throw = perf & pf::THROW != 0;
        let dly_mix = if throw { i32::from(s.dly_mix).max(24_000) } else { i32::from(s.dly_mix) };
        let dly_fb = {
            let f = (i32::from(s.dly_fb) * 28_500) >> 15;
            if throw { f.max(24_500) } else { f }
        };
        let tap = s.dly_len.clamp(80, 2 * DL as u32 - 400);
        let spread = i32::from(s.dly_spread);
        let tap_q8 = [tap << 8, (tap - ((tap * spread as u32) >> 17)) << 8];
        let wow_depth = (i32::from(s.dly_wow) * 36) >> 15; // campioni
        let lp_k = (map_exp(s.dly_tone, 2_500, 14_746)).min(32_000) as i32;
        let dly_active = dly_mix > 30 || dly_fb > 30;
        let md_type = if s.mod_mix > 100 || s.mod_type == 5 && s.mod_depth > 100 { s.mod_type } else { 0 };
        let md_inc = ((u64::from(map_exp(s.mod_rate, 26, 31_293)) * 97_392) >> 8) as u32;
        let ring_inc = ((u64::from(map_exp(s.mod_rate, 30, 27_034)) * 97_392) >> 0) as u32;
        let md_depth = i32::from(s.mod_depth);
        let md_mix = i32::from(s.mod_mix);
        let psvf_on = perf & (pf::PHONE | pf::SWEEP | pf::DIVE | pf::WOBBLE) != 0;
        if psvf_on {
            self.p_t = self.p_t.saturating_add(out.len() as u32);
        } else {
            self.p_t = 0;
        }
        let gate_len = if perf & pf::GATE8 != 0 { beat / 2 } else if perf & pf::GATE16 != 0 { beat / 4 } else { 0 };
        let crush_on = perf & pf::CRUSH != 0;
        let (pf_type, pf_f, pf_q) = if perf & pf::PHONE != 0 {
            (3u8, 3_700, 10_000)
        } else if perf & pf::SWEEP != 0 {
            let e = (self.p_t.min(66_000) * 14_000 / 66_000) as u32; // 0..14000 -> ~3.4 ottave
            (2, (map_exp(((e * 32_767) / 14_000).min(32_767) as u16, 300, 17_000)).min(16_000) as i32, 9_000)
        } else if perf & pf::DIVE != 0 {
            let e = 32_767 - (self.p_t.min(44_000) * 32_767 / 44_000) as i32;
            (1, (map_exp(e as u16, 90, 28_000)).min(16_000) as i32, 7_000)
        } else if perf & pf::WOBBLE != 0 {
            let ph = (u64::from(self.p_t) * 65_536 * 2_u64) / u64::from((beat / 2).max(1));
            let l = sin_q15(ph as u16); // +-32767
            let e = 16_384 + (l >> 1);
            (1, (map_exp(e as u16, 140, 26_000)).min(16_000) as i32, 9_500)
        } else {
            (0, 0, 0)
        };
        let drum_rev = i32::from(s.drum_rev);

        for (fi, frame) in out.iter_mut().enumerate() {
            let mut x = [clip16(frame[0] >> 8), clip16(frame[1] >> 8)];
            let xd = if fi < drums.len() { drums[fi] } else { [0, 0] };

            // diffuse
            if dif_g > 0 {
                for c in 0..2 {
                    for st in 0..2 {
                        let len = DIF_LEN[st];
                        let i = self.dif_i[c][st];
                        let d = self.dif[c][st][i];
                        let y = clip16(d - q15(x[c], dif_g));
                        self.dif[c][st][i] = clip16(x[c] + q15(y, dif_g));
                        self.dif_i[c][st] = if i + 1 >= len { 0 } else { i + 1 };
                        x[c] = y;
                    }
                }
            }

            // filtro
            if !bypass_f {
                for c in 0..2 {
                    if ftype == 4 {
                        let i = self.comb_i;
                        let rd = (i + COMB_FILT - comb_len) % COMB_FILT;
                        let delayed = i32::from(self.comb_f[c][rd]);
                        let y = clip16(x[c] + q15(delayed, comb_fb));
                        self.comb_f[c][i] = y.clamp(-32_767, 32_767) as i16;
                        x[c] = y;
                    } else {
                        let (lo, bd, hi) = self.svf[c].run(x[c], f_q14, q_q15);
                        x[c] = match ftype {
                            1 => lo,
                            2 => hi,
                            _ => clip16((bd * (32_767 - q_q15 / 2)) >> 14),
                        };
                    }
                }
                self.comb_i = (self.comb_i + 1) % COMB_FILT;
            }

            // saturator
            if sat > 200 {
                match s.sat_type {
                    0 => {
                        let gain = 32_768 + (sat * 12) ; // fino a x12
                        for c in 0..2 {
                            let z = (x[c] * (gain >> 4)) >> 11; // x * gain/32768
                            let z = z.clamp(-32_767, 32_767);
                            let z3 = (((z * z) >> 15) * z) >> 15;
                            let y = (3 * z - z3) >> 1;
                            x[c] = clip16(y);
                        }
                    }
                    1 => {
                        let n = 1 + ((sat as u32 * 31) >> 15);
                        if self.srr_n == 0 {
                            self.srr_hold = x;
                        }
                        self.srr_n = (self.srr_n + 1) % n;
                        x = self.srr_hold;
                    }
                    2 => {
                        let k = (sat as u32 * 12) >> 15; // bit da togliere su 16
                        for c in 0..2 {
                            x[c] = (x[c] >> k) << k;
                        }
                    }
                    t => {
                        self.mod_ph = self.mod_ph.wrapping_add(if t == 3 { 58_400 } else { 24_000 });
                        let i = self.dly_i;
                        for c in 0..2 {
                            let ph = self.mod_ph.wrapping_add(if c == 1 { 1 << 30 } else { 0 });
                            let lfo = sin_q15((ph >> 16) as u16); // +-32767
                            let (base, depth, fbk) = if t == 3 { (500, (sat * 400) >> 15, 0) } else { (60, (sat * 50) >> 15, 20_000) };
                            let delay = (base + ((depth * lfo) >> 15)).clamp(2, (DLY - 2) as i32);
                            let rd = (i as i32 - delay).rem_euclid(DLY as i32) as usize;
                            let wet = i32::from(self.dly[c][rd]);
                            let input = clip16(x[c] + q15(self.fl_fb[c], fbk));
                            self.dly[c][i] = input.clamp(-32_767, 32_767) as i16;
                            self.fl_fb[c] = wet;
                            x[c] = clip16((x[c] + wet) >> 1) + ((x[c] - ((x[c] + wet) >> 1)) * (32_767 - sat) >> 15);
                        }
                        self.dly_i = (i + 1) % DLY;
                    }
                }
            }

            // batteria: dopo filtro e saturatore, prima di modulazione, delay e riverbero
            let drum_mono = (xd[0] + xd[1]) >> 1;
            x = [clip16(x[0] + xd[0]), clip16(x[1] + xd[1])];

            // modulazione
            if md_type != 0 {
                self.md_ph = self.md_ph.wrapping_add(md_inc);
                let lfo = sin_q15((self.md_ph >> 16) as u16); // +-32767
                match md_type {
                    1 => {
                        // phaser a 4 stadi
                        let a = 14_000 + ((lfo * md_depth) >> 16) + (md_depth >> 3);
                        let a = a.clamp(1_500, 30_000);
                        for c in 0..2 {
                            let mut v = clip16(x[c] + q15(self.md_fb[c], 14_000));
                            for st in 0..4 {
                                let y = clip16(q15(-v, a) + self.md_x1[c][st] + q15(self.md_y1[c][st], a));
                                self.md_x1[c][st] = v;
                                self.md_y1[c][st] = y;
                                v = y;
                            }
                            self.md_fb[c] = v;
                            x[c] = clip16(((x[c] * (32_768 - md_mix / 2)) >> 15) + ((v * (md_mix / 2)) >> 15));
                        }
                    }
                    2 => {
                        let g = 32_767 - ((((lfo + 32_767) >> 1) * md_depth) >> 15);
                        let g = 32_767 + (((g - 32_767) * md_mix) >> 15);
                        x = [q15(x[0], g), q15(x[1], g)];
                    }
                    3 => {
                        let d = (md_depth * md_mix) >> 15;
                        let gl = 32_767 - ((((32_767 + lfo) >> 1) * d) >> 15);
                        let gr = 32_767 - ((((32_767 - lfo) >> 1) * d) >> 15);
                        x = [q15(x[0], gl), q15(x[1], gr)];
                    }
                    4 => {
                        self.ring_ph = self.ring_ph.wrapping_add(ring_inc);
                        let car = sin_q15((self.ring_ph >> 16) as u16);
                        for c in 0..2 {
                            let r = q15(x[c], car);
                            x[c] = clip16(x[c] - q15(x[c], md_mix) + q15(r, md_mix));
                        }
                    }
                    _ => {
                        // wobble: passa-basso modulato
                        let e = ((16_384 + (lfo >> 1)) * md_depth) >> 15;
                        let k = (map_exp((e + (16_384 - (md_depth >> 1))).clamp(0, 32_767) as u16, 600, 20_000)).min(30_000) as i32;
                        for c in 0..2 {
                            self.md_lp[c] += (((x[c] - self.md_lp[c]) >> 1) * k) >> 14;
                            x[c] = clip16(x[c] - q15(x[c], md_mix) + q15(self.md_lp[c], md_mix));
                        }
                    }
                }
            }

            // delay (il buffer scrive sempre: lo stutter ripete cio' che ha appena sentito)
            if stut_len > 0 {
                if !self.fz {
                    self.fz = true;
                    self.fz_start = self.dlx_w;
                    self.fz_cnt = 0;
                }
                let idx = (self.fz_start + DL - stut_half + ((self.fz_cnt >> 1) as usize % stut_half)) % DL;
                let idx2 = (self.fz_start + DL - stut_half + (((self.fz_cnt >> 1) as usize + 1) % stut_half)) % DL;
                let odd = (self.fz_cnt & 1) as i32;
                for c in 0..2 {
                    let a = i32::from(self.dlx[c][idx]);
                    let b = i32::from(self.dlx[c][idx2]);
                    x[c] = a + (((b - a) * odd) >> 1);
                }
                self.fz_cnt = self.fz_cnt.wrapping_add(1);
            } else {
                self.fz = false;
                self.dlx_ph = self.dlx_ph.wrapping_add(68_000);
                let wow = (sin_q15((self.dlx_ph >> 16) as u16) * wow_depth) >> 7; // Q8 campioni, fino a ~+-36
                let cur_q8 = ((self.dlx_w as i32) << 8) + (i32::from(self.dlx_sub) << 7);
                let mut wet = [0i32; 2];
                if dly_active || self.dlx_acc[0] != 0 {
                    for c in 0..2 {
                        let t = (tap_q8[c] as i32 + wow) >> 1;
                        let rd = (cur_q8 - t).rem_euclid((DL as i32) << 8);
                        let i0 = (rd >> 8) as usize;
                        let fr = rd & 255;
                        let a = i32::from(self.dlx[c][i0]);
                        let b = i32::from(self.dlx[c][if i0 + 1 == DL { 0 } else { i0 + 1 }]);
                        let d = a + (((b - a) * fr) >> 8);
                        self.dlx_lp[c] += ((d - self.dlx_lp[c]) * lp_k) >> 15;
                        let hp = self.dlx_lp[c] - self.dc_x[c] + ((self.dc_y[c] * 32_600) >> 15);
                        self.dc_x[c] = self.dlx_lp[c];
                        self.dc_y[c] = hp;
                        wet[c] = hp;
                    }
                }
                let mut wi = [0i32; 2];
                for c in 0..2 {
                    let mixed = ((wet[c] * (32_767 - spread)) + (wet[1 - c] * spread)) >> 15;
                    let fbk = soft_limit(q15(mixed, dly_fb));
                    wi[c] = clip16(x[c] + fbk);
                    self.dlx_acc[c] += wi[c];
                }
                if self.dlx_sub == 1 {
                    for c in 0..2 {
                        self.dlx[c][self.dlx_w] = (self.dlx_acc[c] >> 1).clamp(-32_767, 32_767) as i16;
                        self.dlx_acc[c] = 0;
                    }
                    self.dlx_w = if self.dlx_w + 1 == DL { 0 } else { self.dlx_w + 1 };
                    self.dlx_sub = 0;
                } else {
                    self.dlx_sub = 1;
                }
                if dly_mix > 30 {
                    x = [clip16(x[0] + q15(wet[0], dly_mix)), clip16(x[1] + q15(wet[1], dly_mix))];
                }
            }

            // pad: filtri momentanei, gate, crush
            if pf_type != 0 {
                for c in 0..2 {
                    let (lo, bd, hi) = self.psvf[c].run(x[c], pf_f, 32_767 - pf_q);
                    x[c] = match pf_type {
                        1 => lo,
                        2 => hi,
                        _ => clip16((bd * 18_000) >> 14),
                    };
                }
            }
            if gate_len > 0 {
                self.gate_ph += 1;
                if self.gate_ph >= gate_len {
                    self.gate_ph = 0;
                }
                let target = if self.gate_ph < gate_len / 2 { 32_767 } else { 0 };
                self.gate_g += (target - self.gate_g) / 64;
                x = [q15(x[0], self.gate_g), q15(x[1], self.gate_g)];
            } else {
                self.gate_g = 32_767;
            }
            if crush_on {
                if self.pc_n == 0 {
                    self.pc_hold = [(x[0] >> 10) << 10, (x[1] >> 10) << 10];
                }
                self.pc_n = (self.pc_n + 1) % 6;
                x = self.pc_hold;
            }

            // riverbero (send)
            if rev_on {
                let mono = ((x[0] + x[1]) >> 1) - ((drum_mono * (32_767 - drum_rev)) >> 15);
                let mut inp = if rev_frozen { 0 } else { (mono * rev_in_gain) >> 15 };
                if shim > 200 {
                    self.shim[self.shim_w] = mono.clamp(-32_767, 32_767) as i16;
                    self.shim_ph = (self.shim_ph + 1) % 1024;
                    let d1 = (1024 - self.shim_ph as usize).max(1);
                    let ph2 = (self.shim_ph as usize + 512) % 1024;
                    let d2 = (1024 - ph2).max(1);
                    let g1 = if (self.shim_ph as usize) < 512 { self.shim_ph as i32 * 64 } else { (1024 - self.shim_ph as i32) * 64 };
                    let a = i32::from(self.shim[(self.shim_w + SHIM - d1) % SHIM]);
                    let b = i32::from(self.shim[(self.shim_w + SHIM - d2) % SHIM]);
                    let up = q15(a, g1.min(32_767)) + q15(b, (32_767 - g1).max(0));
                    inp += (up * 2_500 >> 15) * shim >> 15;
                    self.shim_w = (self.shim_w + 1) % SHIM;
                }
                let mut wet = [0i32; 2];
                for c in 0..2 {
                    let mut sum = 0;
                    for k in 0..COMBS {
                        let len = lens[k] + if c == 1 { SPREAD * lens[k] / 1500 } else { 0 };
                        let i = self.comb_pos[c][k];
                        let y = i32::from(self.comb[c][k][i]);
                        let lp = self.comb_lp[c][k] + (((y - self.comb_lp[c][k]) * (32_767 - damp)) >> 15);
                        self.comb_lp[c][k] = lp;
                        self.comb[c][k][i] = clip16(inp + q15(lp, fb)).clamp(-32_767, 32_767) as i16;
                        self.comb_pos[c][k] = if i + 1 >= len { 0 } else { i + 1 };
                        sum += y;
                    }
                    let mut v = clip16(sum);
                    for st in 0..2 {
                        let len = (AP_LEN[st] * lens[1] / COMB_LEN[1]).clamp(8, AP_BUF - 1);
                        let i = self.ap_pos[c][st];
                        let d = i32::from(self.ap[c][st][i]);
                        let y = clip16(d - (v >> 1));
                        self.ap[c][st][i] = clip16(v + (y >> 1)).clamp(-32_767, 32_767) as i16;
                        self.ap_pos[c][st] = if i + 1 >= len { 0 } else { i + 1 };
                        v = y;
                    }
                    wet[c] = v;
                }
                for c in 0..2 {
                    x[c] = clip16(x[c] + q15(wet[c], rev_amt));
                }
            }

            frame[0] = soft_limit(x[0]) << 8;
            frame[1] = soft_limit(x[1]) << 8;
        }
    }
}

/// Limitatore morbido: lineare fino a 22000, poi tende asintoticamente a 32767.
#[inline]
fn soft_limit(x: i32) -> i32 {
    const KNEE: i32 = 22_000;
    const ROOM: i32 = 32_767 - KNEE;
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let e = (a - KNEE).min(1 << 20);
    let y = KNEE + (e * ROOM) / (e + ROOM);
    if x < 0 { -y } else { y }
}

/// (tipo effettivo 0..4, f Q14, q Q15, bypass)
fn filter_coeffs(s: &FxSettings) -> (u8, i32, i32, bool) {
    let c = i32::from(s.cutoff);
    let q = (32_767 - ((i32::from(s.reso) * 31_900) >> 15)).max(300);
    let (ty, cut, bypass) = match s.filter_type {
        0 => {
            if c < 16_384 {
                (1, (c * 2).min(32_767), c * 2 > 31_500)
            } else {
                (2, ((c - 16_384) * 2).min(32_767), (c - 16_384) * 2 < 1_500)
            }
        }
        1 => (1, c, c > 32_000),
        2 => (2, c, c < 900),
        3 => (3, c, false),
        4 => (4, c, false),
        _ => (1, c, true),
    };
    let f = (map_exp(cut as u16, 46, 34_693)).min(16_384) as i32;
    (ty, f, q, bypass)
}

/// (lunghezze combs, feedback Q15, damping Q15)
fn reverb_coeffs(s: &FxSettings) -> ([usize; COMBS], i32, i32) {
    let scale = match s.rev_type {
        0 => 115,
        1 => 256,
        2 => 180,
        3 => 300,
        4 => 340,
        _ => 256,
    };
    let mut lens = [0usize; COMBS];
    for k in 0..COMBS {
        lens[k] = (COMB_LEN[k] * scale / 256).clamp(8, COMB_BUF - SPREAD - 1);
    }
    let base_damp = match s.rev_type {
        2 => 14_000,
        3 => 5_000,
        4 => 3_500,
        5 => 9_000,
        _ => 7_000,
    };
    let damp = (base_damp - ((i32::from(s.tone) - 16_384) >> 1)).clamp(500, 30_000);
    let extra = match s.rev_type {
        3 => 1_200,
        4 => 2_000,
        _ => 0,
    };
    let fb = if s.rev_type == 5 { 32_500 } else { (20_000 + extra + ((i32::from(s.tail) * 11_800) >> 15)).min(32_300) };
    (lens, fb, damp)
}
