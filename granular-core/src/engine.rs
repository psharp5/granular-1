//! Motore granulare polifonico, ispirato al flusso di Evil Pet: grain -> diffuse -> filtro ->
//! saturator -> riverbero, con ADSR, 3 LFO assegnabili e scale di pitch.
//! Uscita stereo Q23. Virgola fissa, nessuna allocazione.

use crate::fixed::*;
use crate::drums::{DrumCfg, Drums};
use crate::fx::{pf, Fx, FxSettings, DLY_TWELFTHS};
use crate::lfo::Lfos;
use crate::speech::{Speech, SpeechCfg, SpeechView};
use crate::source::{self, SourceKind, PERIOD, SOURCE_LEN};

const ENV_ONE: u32 = 1 << 24;
const PERIOD_Q16: u32 = (PERIOD as u32) << 16;

pub const NP: usize = 32;
/// Indici dei parametri continui (0..=32767).
pub mod p {
    pub const SIZE: usize = 0;
    pub const GRAINS: usize = 1;
    pub const POSITION: usize = 2;
    pub const PITCH: usize = 3;
    pub const CLOUD: usize = 4;
    pub const SPREAD: usize = 5;
    pub const DETUNE: usize = 6;
    pub const SHAPE: usize = 7;
    pub const DIFFUSE: usize = 8;
    pub const REVERSE: usize = 9;
    pub const VOLUME: usize = 10;
    pub const ATTACK: usize = 11;
    pub const DECAY: usize = 12;
    pub const SUSTAIN: usize = 13;
    pub const RELEASE: usize = 14;
    pub const CUTOFF: usize = 15;
    pub const RESO: usize = 16;
    pub const ENV_MOD: usize = 17;
    pub const SATURATOR: usize = 18;
    pub const REVERB: usize = 19;
    pub const SHIMMER: usize = 20;
    pub const TAIL: usize = 21;
    pub const TONE: usize = 22;
    pub const DLY_FB: usize = 23;
    pub const DLY_TONE: usize = 24;
    pub const DLY_MIX: usize = 25;
    pub const DLY_SPREAD: usize = 26;
    pub const DLY_WOW: usize = 27;
    pub const MOD_RATE: usize = 28;
    pub const MOD_DEPTH: usize = 29;
    pub const MOD_MIX: usize = 30;
    pub const SUB: usize = 31;
}

pub const GRAIN_MODES: [&str; 3] = ["DUAL", "CONST", "RANDOM"];

/// Un patch completo: continui, tipi, LFO e matrice di modulazione.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub v: [u16; NP],
    pub filter_type: u8,
    pub sat_type: u8,
    pub rev_type: u8,
    /// Grain allineati al periodo e in fase tra loro (suono intonato).
    pub coherent: bool,
    pub scale: u8,
    pub pitch_range: u8,
    pub grain_mode: u8,
    /// Divisione del delay (indice in `DLY_NAMES`).
    pub dly_div: u8,
    /// Tipo di effetto di modulazione.
    pub mod_type: u8,
    /// 0 = nessuna, altrimenti indice parametro + 1.
    pub pressure_dest: u8,
    pub lfo_speed: [u16; 3],
    pub lfo_shape: [u8; 3],
    pub depth: [[i16; NP]; 3],
}

impl Params {
    pub const fn new() -> Self {
        let mut v = [0u16; NP];
        v[p::SIZE] = 16_000;
        v[p::GRAINS] = 20_000;
        v[p::POSITION] = 0;
        v[p::PITCH] = 16_384;
        v[p::CLOUD] = 4_000;
        v[p::SPREAD] = 12_000;
        v[p::SHAPE] = 0;
        v[p::VOLUME] = 24_000;
        v[p::ATTACK] = 1_500;
        v[p::DECAY] = 14_000;
        v[p::SUSTAIN] = 32_767;
        v[p::RELEASE] = 12_000;
        v[p::CUTOFF] = 16_384;
        v[p::ENV_MOD] = 16_384;
        v[p::TAIL] = 16_000;
        v[p::TONE] = 16_384;
        v[p::DLY_FB] = 14_000;
        v[p::DLY_TONE] = 18_000;
        v[p::DLY_SPREAD] = 12_000;
        v[p::DLY_WOW] = 3_000;
        v[p::MOD_RATE] = 14_000;
        v[p::MOD_DEPTH] = 18_000;
        Params {
            v,
            filter_type: 0,
            sat_type: 0,
            rev_type: 1,
            coherent: true,
            scale: 0,
            pitch_range: 2,
            grain_mode: 1,
            dly_div: 3,
            mod_type: 1,
            pressure_dest: 0,
            lfo_speed: [12_000, 16_000, 20_000],
            lfo_shape: [0, 1, 4],
            depth: [[0; NP]; 3],
        }
    }
}

impl Default for Params {
    fn default() -> Self {
        Params::new()
    }
}

/// Un grain visibile sul display: x 0..=239 lungo il buffer, y = fase nel periodo 0..=255, age 0..=255.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dot {
    pub x: u8,
    pub y: u8,
    pub age: u8,
}

#[derive(Clone, Copy)]
struct Grain {
    active: bool,
    pos: u32,
    inc: i32,
    env_ph: u32,
    env_inc: u32,
    gl: i32,
    gr: i32,
    pan: u16,
    /// Passa-basso anti-alias (coefficiente Q15, 0 = spento) e stati.
    lk: i32,
    f1: i32,
    f2: i32,
}

impl Grain {
    const EMPTY: Grain = Grain { active: false, pos: 0, inc: 0, env_ph: 0, env_inc: 0, gl: 0, gr: 0, pan: 0, lk: 0, f1: 0, f2: 0 };
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    gate: bool,
    stage: u8, // 0 A, 1 D, 2 S, 3 R
    note: u8,
    vel: i32,
    level: u32,
    timer: u32,
    age: u32,
    ratio: u32,
    osc: u32,
    sub: u32,
    sub_inc: u32,
}

impl Voice {
    const EMPTY: Voice = Voice { active: false, gate: false, stage: 3, note: 0, vel: 0, level: 0, timer: 0, age: 0, ratio: 0, osc: 0, sub: 0, sub_inc: 0 };
}

pub struct GranularEngine<const GRAINS: usize, const VOICES: usize> {
    src: [i16; SOURCE_LEN],
    grains: [Grain; GRAINS],
    voices: [Voice; VOICES],
    fx: Fx,
    speech: Speech,
    drums: Drums,
    dbuf: [[i32; 2]; 128],
    kick: [i32; 2],
    kind: SourceKind,
    beat: u32,
    perf: u32,
    tape: i32,
    scatter: u32,
    rec: usize,
    rec_hold: u32,
    vox_src: bool,
    lfos: Lfos,
    rng: Rng,
    params: Params,
    pe: [u16; NP],
    reverb_on: bool,
    pressure: i32,
    last_peak: i32,
    // derivati per blocco
    size_samples: u32,
    interval_q16: u32,
    jitter: i32,
    att_inc: u32,
    dec_dec: u32,
    rel_dec: u32,
    sustain: u32,
    level_q15: i32,
    norm_q15: i32,
    shape: i32,
    age_counter: u32,
}

impl<const GRAINS: usize, const VOICES: usize> GranularEngine<GRAINS, VOICES> {
    pub const fn new(seed: u32) -> Self {
        GranularEngine {
            src: [0; SOURCE_LEN],
            grains: [Grain::EMPTY; GRAINS],
            voices: [Voice::EMPTY; VOICES],
            fx: Fx::new(),
            speech: Speech::new(),
            drums: Drums::new(),
            dbuf: [[0; 2]; 128],
            kick: [0; 2],
            kind: SourceKind::Morph,
            beat: 22_050,
            perf: 0,
            tape: 65_536,
            scatter: 0,
            rec: 0,
            rec_hold: 0,
            vox_src: false,
            lfos: Lfos::new(),
            rng: Rng::new(seed),
            params: Params::new(),
            pe: [0; NP],
            reverb_on: true,
            pressure: 0,
            last_peak: 0,
            size_samples: 4_000,
            interval_q16: 1 << 24,
            jitter: 0,
            att_inc: 100,
            dec_dec: 10,
            rel_dec: 10,
            sustain: 32_767,
            level_q15: 16_000,
            norm_q15: 32_767,
            shape: 0,
            age_counter: 0,
        }
    }

    /// Costruisce il motore direttamente in `slot` (RAM statica), senza copie sullo stack.
    /// Serve su hardware: il motore pesa decine di KB e `new()` li metterebbe sullo stack.
    #[inline(never)]
    pub fn init_in_place(slot: &mut core::mem::MaybeUninit<Self>, seed: u32) -> &mut Self {
        let p = slot.as_mut_ptr();
        // SAFETY: ogni campo accetta lo zero come valore valido (interi, bool, array di interi);
        // i campi con valore iniziale diverso da zero sono scritti subito dopo, uno a uno.
        unsafe {
            core::ptr::write_bytes(p, 0, 1);
            core::ptr::addr_of_mut!((*p).rng).write(Rng::new(seed));
            (*p).speech.reset_fields();
            (*p).drums.reset_fields();
            core::ptr::addr_of_mut!((*p).beat).write(22_050);
            core::ptr::addr_of_mut!((*p).tape).write(65_536);
            core::ptr::addr_of_mut!((*p).params).write(Params::new());
            core::ptr::addr_of_mut!((*p).reverb_on).write(true);
            core::ptr::addr_of_mut!((*p).size_samples).write(4_000);
            core::ptr::addr_of_mut!((*p).interval_q16).write(1 << 24);
            core::ptr::addr_of_mut!((*p).att_inc).write(100);
            core::ptr::addr_of_mut!((*p).dec_dec).write(10);
            core::ptr::addr_of_mut!((*p).rel_dec).write(10);
            core::ptr::addr_of_mut!((*p).sustain).write(32_767);
            core::ptr::addr_of_mut!((*p).level_q15).write(16_000);
            core::ptr::addr_of_mut!((*p).norm_q15).write(32_767);
            for v in 0..VOICES {
                core::ptr::addr_of_mut!((*p).voices[v]).write(Voice::EMPTY);
            }
            slot.assume_init_mut()
        }
    }

    /// Configurazione della voce parlante.
    pub fn set_speech_cfg(&mut self, cfg: &SpeechCfg) {
        self.speech.set_cfg(cfg);
    }

    pub fn set_speech_text(&mut self, text: &[u8]) {
        self.speech.set_text(text);
    }

    /// Una nota ha avviato la prossima sillaba/parola (modi KEY).
    pub fn speech_trigger(&mut self, note: u8) {
        self.speech.trigger(note);
    }

    /// Intonazione della voce in modo LOOP.
    pub fn speech_pitch(&mut self, note: u8) {
        self.speech.set_pitch_note(note);
    }

    /// Tempo per delay, stutter e gate (BPM).
    pub fn set_tempo(&mut self, bpm: u32) {
        self.beat = (SAMPLE_RATE * 60) / bpm.clamp(30, 300);
    }

    /// Flag dei pad LAUNCH attivi (`fx::pf`).
    pub fn set_perf(&mut self, flags: u32) {
        self.perf = flags;
    }

    pub fn set_drum_cfg(&mut self, cfg: &DrumCfg) {
        self.drums.set_cfg(cfg);
    }

    pub fn drum_trigger(&mut self, voice: usize, vel: u8) {
        self.drums.trigger(voice, vel);
    }

    /// Bit delle voci batteria che stanno suonando.
    pub fn drum_active(&self) -> u8 {
        self.drums.active_mask()
    }

    pub fn speech_view(&self) -> SpeechView {
        self.speech.view()
    }

    /// Colpo di modulazione: sposta position e cutoff e poi rientra (generatore ritmico).
    pub fn kick(&mut self, position: i32, cutoff: i32) {
        self.kick = [position, cutoff];
    }

    /// Disattiva riverbero e shimmer (variante lite).
    pub fn set_reverb_enabled(&mut self, on: bool) {
        self.reverb_on = on;
    }

    pub fn build_source(&mut self, kind: SourceKind) {
        self.kind = kind;
        self.vox_src = false;
        source::build(kind, &mut self.src);
    }

    /// Copia dalla flash la sorgente precalcolata (nessun calcolo di seni).
    pub fn load_source(&mut self, kind: SourceKind) {
        self.kind = kind;
        self.src.copy_from_slice(&crate::tables::SOURCES[kind as usize]);
    }

    pub fn source(&self) -> &[i16; SOURCE_LEN] {
        &self.src
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    pub fn set_params(&mut self, p: &Params) {
        self.params = *p;
    }

    /// Pressione dei tasti 0..=32767, applicata alla destinazione scelta in `pressure_dest`.
    pub fn set_pressure(&mut self, pressure: i32) {
        self.pressure = pressure.clamp(0, 32_767);
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) {
        let vel = (velocity.min(127) as i32 * 32_767) / 127;
        let mut idx = self.voices.iter().position(|v| v.active && v.note == note);
        if idx.is_none() {
            idx = self.voices.iter().position(|v| !v.active);
        }
        let i = idx.unwrap_or_else(|| {
            let mut best = 0;
            let mut best_key = (true, u32::MAX);
            for (i, v) in self.voices.iter().enumerate() {
                let key = (v.gate, v.age);
                if key < best_key {
                    best_key = key;
                    best = i;
                }
            }
            best
        });
        self.age_counter = self.age_counter.wrapping_add(1);
        self.voices[i] = Voice {
            active: true,
            gate: true,
            stage: 0,
            note,
            vel,
            level: 0,
            timer: 0,
            age: self.age_counter,
            ratio: pitch_ratio_q16(note, 0),
            osc: 0,
            sub: 0,
            sub_inc: ((u64::from(pitch_ratio_q16(note, 0)) * 4_294_967_296) / (PERIOD as u64 * 65_536 * 2)) as u32,
        };
    }

    pub fn note_off(&mut self, note: u8) {
        for v in self.voices.iter_mut() {
            if v.active && v.gate && v.note == note {
                v.gate = false;
                v.stage = 3;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in self.voices.iter_mut() {
            v.gate = false;
            v.stage = 3;
        }
    }

    pub fn active_grains(&self) -> usize {
        self.grains.iter().filter(|g| g.active).count()
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// Picco Q15 dell'ultimo blocco.
    pub fn peak(&self) -> i32 {
        self.last_peak
    }

    /// Valori correnti dei 3 LFO.
    pub fn lfo_values(&self) -> [i32; 3] {
        self.lfos.value
    }

    /// Parametri effettivi (base + LFO + pressione) dell'ultimo blocco.
    pub fn effective(&self) -> &[u16; NP] {
        &self.pe
    }

    /// Copia i grain attivi per il display. Ritorna quanti ne ha scritti.
    pub fn dots(&self, out: &mut [Dot]) -> usize {
        let mut n = 0;
        for g in self.grains.iter().filter(|g| g.active) {
            if n == out.len() {
                break;
            }
            let idx = (g.pos >> 16) as u32;
            out[n] = Dot {
                x: ((idx * 240) / SOURCE_LEN as u32).min(239) as u8,
                y: (((idx % PERIOD as u32) * 256) / PERIOD as u32) as u8,
                age: (g.env_ph >> 16).min(255) as u8,
            };
            n += 1;
        }
        n
    }

    fn effective_params(&mut self) {
        let prm = &self.params;
        for i in 0..NP {
            let mut x = i32::from(prm.v[i]);
            for l in 0..3 {
                x += (i32::from(prm.depth[l][i]) * self.lfos.value[l]) >> 15;
            }
            if usize::from(prm.pressure_dest) == i + 1 {
                x += self.pressure;
            }
            self.pe[i] = x.clamp(0, 32_767) as u16;
        }
        self.pe[p::POSITION] = (i32::from(self.pe[p::POSITION]) + self.kick[0]).rem_euclid(32_768) as u16;
        self.pe[p::CUTOFF] = (i32::from(self.pe[p::CUTOFF]) + self.kick[1]).clamp(0, 32_767) as u16;
        self.kick[0] -= self.kick[0] >> 3;
        self.kick[1] -= self.kick[1] >> 3;
    }

    /// Effetti dei pad che agiscono sui grani: tape stop e scatter.
    fn perf_step(&mut self, frames: u32) {
        let blocks_down = 413; // ~1.2 s per fermarsi
        if self.perf & pf::TAPE != 0 {
            self.tape = (self.tape - 65_536 / blocks_down).max(1_500);
        } else if self.tape < 65_536 {
            self.tape = (self.tape + 65_536 / 60).min(65_536);
        }
        if self.perf & pf::SCATTER != 0 {
            self.scatter += frames;
            if self.scatter >= self.beat / 4 {
                self.scatter = 0;
                let r = self.rng.bipolar_q15();
                self.kick = [(r * 12_000) >> 15, 6_000];
            }
        } else {
            self.scatter = 0;
        }
    }

    fn derive(&mut self) {
        let pe = &self.pe;
        let prm = &self.params;
        self.size_samples = map_exp(pe[p::SIZE], 220, 31_293).max(1);
        let g = pe[p::GRAINS];
        let (rate_q8, jitter) = match prm.grain_mode {
            0 => {
                if g >= 16_384 {
                    (map_exp(((u32::from(g) - 16_384) * 2).min(32_767) as u16, 256, 27_238), 0)
                } else {
                    (256 * 8, (16_384 - i32::from(g)) * 2)
                }
            }
            1 => (map_exp(g, 256, 27_238), 0),
            _ => (map_exp(g, 256, 27_238), 24_000),
        };
        self.jitter = jitter;
        let rate_q8 = rate_q8.max(256);
        self.interval_q16 = ((u64::from(SAMPLE_RATE) * 65_536 * 256) / u64::from(rate_q8)) as u32;
        let att = map_exp(pe[p::ATTACK], 44, 44_933).max(1);
        let dec = map_exp(pe[p::DECAY], 441, 36_044).max(1);
        let rel = map_exp(pe[p::RELEASE], 441, 36_044).max(1);
        self.sustain = u32::from(pe[p::SUSTAIN]);
        self.att_inc = (32_767 / att).max(1);
        self.dec_dec = (32_767 / dec).max(1);
        self.rel_dec = (32_767 / rel).max(1);
        let l = i32::from(pe[p::VOLUME]);
        self.level_q15 = (l * l) >> 15;
        self.shape = i32::from(pe[p::SHAPE]);
    }

    fn update_norm(&mut self) {
        let nv = self.active_voices().max(1) as u64;
        let rate_q8 = (u64::from(SAMPLE_RATE) * 65_536 * 256) / u64::from(self.interval_q16.max(1));
        let ov_q8 = (rate_q8 * u64::from(self.size_samples) * nv) / u64::from(SAMPLE_RATE);
        let ov_q8 = ov_q8.clamp(256, GRAINS as u64 * 256);
        let n = (32_768u64 * 4_096) / u64::from(isqrt(ov_q8 << 16).max(1));
        self.norm_q15 = ((n * 22_938) >> 15).min(32_767) as i32;
    }

    fn spawn(&mut self, vi: usize) {
        let v = self.voices[vi];
        let pe = self.pe;
        let prm = self.params;

        let mut gi = 0;
        let mut best = 0u32;
        for (i, g) in self.grains.iter().enumerate() {
            if !g.active {
                gi = i;
                break;
            }
            if g.env_ph >= best {
                best = g.env_ph;
                gi = i;
            }
        }

        // posizione
        let base = (u32::from(pe[p::POSITION]) * SOURCE_LEN as u32) >> 15;
        let jitter = self.rng.bipolar_q15().clamp(-32_767, 32_767);
        let off = (((jitter * i32::from(pe[p::CLOUD])) >> 15) * (SOURCE_LEN as i32 / 2)) >> 15;
        let mut idx = (base as i32 + off).rem_euclid(SOURCE_LEN as i32) as u32;
        let mut start = idx << 16;
        if prm.coherent && !self.vox_src {
            idx = (idx / PERIOD as u32) * PERIOD as u32;
            start = (idx << 16) + v.osc;
        }

        // pitch: manopola (+-range ottave) + detune casuale (+-1 ottava), poi quantizzato
        let range = i32::from(prm.pitch_range.clamp(1, 3));
        let off_q8 = ((i32::from(pe[p::PITCH]) - 16_384) * range * 12 * 256) / 16_384;
        let cj = self.rng.bipolar_q15().clamp(-32_767, 32_767);
        let det_q8 = (((cj * i32::from(pe[p::DETUNE])) >> 15) * 12 * 256) >> 15;
        let semis_q8 = off_q8 + det_q8;
        let cents = if prm.scale > 0 {
            snap_semitones((semis_q8 + 128) >> 8, prm.scale) * 100
        } else {
            (semis_q8 * 100) >> 8
        };
        let mut ratio = pitch_ratio_q16(v.note, cents) as i32;
        if self.perf & pf::OCTUP != 0 {
            ratio *= 2;
        }
        if self.perf & pf::OCTDN != 0 {
            ratio /= 2;
        }
        if self.perf & pf::FIFTH != 0 {
            ratio = ratio * 3 / 2;
        }
        if self.tape < 65_536 {
            ratio = ((i64::from(ratio) * i64::from(self.tape)) >> 16) as i32;
        }
        let rev = (self.rng.uniform_q15() as u32) < u32::from(pe[p::REVERSE]);
        let inc = if rev { -ratio } else { ratio };

        let amp = {
            let a = (v.level as i32 * v.vel) >> 15;
            let a = (a * self.level_q15) >> 15;
            (a * self.norm_q15) >> 15
        };
        let pj = self.rng.bipolar_q15().clamp(-32_767, 32_767);
        let pan = (16_384 + ((pj * i32::from(pe[p::SPREAD])) >> 16)).clamp(0, 32_767);
        let wl = (2 * (32_767 - pan)).min(32_767);
        let wr = (2 * pan).min(32_767);

        self.grains[gi] = Grain {
            active: true,
            pos: start,
            inc,
            env_ph: 0,
            env_inc: ENV_ONE / self.size_samples.max(1),
            gl: (amp * wl) >> 15,
            gr: (amp * wr) >> 15,
            pan: pan as u16,
            lk: if ratio.abs() > 80_000 { ((51_400i64 * 65_536) / i64::from(ratio.abs())).clamp(3_000, 32_767) as i32 } else { 0 },
            f1: 0,
            f2: 0,
        };
    }

    /// Riempie `out` con frame stereo Q23 (blocchi da 128 nel BSP).
    pub fn render(&mut self, out: &mut [[i32; 2]]) {
        let frames = out.len() as u32;
        let speed = self.params.lfo_speed;
        let shape = self.params.lfo_shape;
        self.lfos.step(frames, &speed, &shape, self.last_peak, &mut self.rng);
        self.effective_params();
        self.perf_step(frames);
        self.derive();
        self.update_norm();
        const M: i32 = (SOURCE_LEN as i32) << 16;

        let sub_g = (i32::from(self.pe[p::SUB]) * 16_000) >> 15;
        for frame in out.iter_mut() {
            let mut sub_acc = 0i32;
            for vi in 0..VOICES {
                if !self.voices[vi].active {
                    continue;
                }
                {
                    let (att, dec, rel, sus) = (self.att_inc, self.dec_dec, self.rel_dec, self.sustain);
                    let v = &mut self.voices[vi];
                    match v.stage {
                        0 => {
                            v.level = (v.level + att).min(32_767);
                            if v.level >= 32_767 {
                                v.stage = 1;
                            }
                        }
                        1 => {
                            v.level = v.level.saturating_sub(dec).max(sus);
                            if v.level <= sus {
                                v.stage = 2;
                            }
                        }
                        2 => v.level = sus,
                        _ => {
                            v.level = v.level.saturating_sub(rel);
                            if v.level == 0 {
                                v.active = false;
                                continue;
                            }
                        }
                    }
                    v.osc += v.ratio;
                    if v.osc >= PERIOD_Q16 {
                        v.osc -= PERIOD_Q16;
                    }
                    if sub_g > 0 {
                        v.sub = v.sub.wrapping_add(v.sub_inc);
                        let a = (((v.level as i32 * v.vel) >> 15) * self.level_q15) >> 15;
                        sub_acc += (sin_q15((v.sub >> 16) as u16) * ((a * sub_g) >> 15)) >> 8;
                    }
                }
                if self.voices[vi].timer < ONE_Q16 {
                    self.spawn(vi);
                    let mut iv = self.interval_q16;
                    if self.jitter > 0 {
                        let r = self.rng.bipolar_q15();
                        let f = 32_768 + ((r * self.jitter) >> 15) * 9 / 10;
                        iv = ((u64::from(iv) * f.max(3_000) as u64) >> 15).min(u64::from(u32::MAX / 2)) as u32;
                    }
                    self.voices[vi].timer += iv;
                }
                self.voices[vi].timer -= ONE_Q16;
            }

            let mut l = 0i32;
            let mut r = 0i32;
            for g in self.grains.iter_mut() {
                if !g.active {
                    continue;
                }
                let i0 = (g.pos >> 16) as usize;
                let fr = (g.pos & 0xFFFF) as i32;
                let im = if i0 == 0 { SOURCE_LEN - 1 } else { i0 - 1 };
                let i1 = if i0 + 1 == SOURCE_LEN { 0 } else { i0 + 1 };
                let i2 = if i1 + 1 == SOURCE_LEN { 0 } else { i1 + 1 };
                let (y0, y1) = (self.src[i0] as i32, self.src[i1] as i32);
                let mut s;
                if g.inc.abs() < 58_000 {
                    // lettura lenta (grano ripetuto o trasposto in basso): Hermite a 4 punti (Catmull-Rom)
                    let (ym, y2) = (self.src[im] as i32, self.src[i2] as i32);
                    let c1 = (y1 - ym) >> 1;
                    let c2 = ym - ((5 * y0) >> 1) + 2 * y1 - (y2 >> 1);
                    let c3 = ((y2 - ym) >> 1) + ((3 * (y0 - y1)) >> 1);
                    let f = fr >> 1; // Q15
                    s = y0 + ((((((c3 * f) >> 15) + c2) * f >> 15) + c1) * f >> 15);
                } else {
                    // lettura a velocita' normale o veloce: lineare (il filtro per grano limita gli alias)
                    s = y0 + (((y1 - y0) * (fr >> 1)) >> 15);
                }
                if g.lk != 0 {
                    g.f1 += ((s - g.f1) * g.lk) >> 15;
                    g.f2 += ((g.f1 - g.f2) * g.lk) >> 15;
                    s = g.f2;
                }

                let t = (g.env_ph >> 9) as i32;
                let w = (4 * t * (32_768 - t)) >> 15;
                let w2 = (w * w) >> 15;
                let sq = (16 * t.min(32_768 - t)).min(32_768);
                let w3 = w2 + (((sq - w2) * self.shape) >> 15);
                let sw = (s * w3) >> 15;
                l += (sw * g.gl) >> 7;
                r += (sw * g.gr) >> 7;

                let mut pp = g.pos as i32 + g.inc;
                if pp < 0 {
                    pp += M;
                } else if pp >= M {
                    pp -= M;
                }
                g.pos = pp as u32;
                g.env_ph += g.env_inc;
                if g.env_ph >= ENV_ONE {
                    g.active = false;
                }
            }
            frame[0] = l + sub_acc;
            frame[1] = r + sub_acc;
        }

        // voce parlante: diretta, nel granulare (buffer sorgente) o entrambe
        let sp = *self.speech.cfg();
        if sp.speech_only {
            for f in out.iter_mut() {
                *f = [0, 0];
            }
        }
        let vox = sp.on && sp.route != 0;
        if vox != self.vox_src {
            self.vox_src = vox;
            if !vox {
                let k = self.kind;
                self.load_source(k);
            } else {
                self.rec = 0;
                self.rec_hold = 0;
            }
        }
        if vox {
            let mut mono = [0i32; 128];
            for chunk in out.chunks_mut(128) {
                let n = chunk.len();
                self.speech.render_mono(&mut mono[..n]);
                for j in 0..n {
                    let x = mono[j];
                    if x.abs() > 4_000 {
                        self.rec_hold = 7_000;
                    }
                    if self.rec_hold > 0 {
                        self.rec_hold -= 1;
                        self.src[self.rec] = (x >> 7).clamp(-32_000, 32_000) as i16;
                        self.rec = if self.rec + 1 == SOURCE_LEN { 0 } else { self.rec + 1 };
                    }
                    if sp.route == 2 {
                        chunk[j][0] += x;
                        chunk[j][1] += x;
                    }
                }
            }
        } else {
            self.speech.render_add(out);
        }

        // sidechain: la cassa abbassa il granulare
        let duck = self.drums.duck();
        if duck > 200 {
            let g = 32_767 - duck.min(32_000);
            for f in out.iter_mut() {
                f[0] = ((f[0] >> 8) * g >> 7) as i32;
                f[1] = ((f[1] >> 8) * g >> 7) as i32;
            }
        }

        // effetti
        let env_max = self.voices.iter().filter(|v| v.active).map(|v| v.level).max().unwrap_or(0) as i32;
        let pe = &self.pe;
        let prm = &self.params;
        let cutoff = i32::from(pe[p::CUTOFF]) + (((i32::from(pe[p::ENV_MOD]) - 16_384) * env_max) >> 14);
        let dcfg = *self.drums.cfg();
        let fxs = FxSettings {
            diffuse: pe[p::DIFFUSE],
            filter_type: prm.filter_type,
            cutoff: cutoff.clamp(0, 32_767) as u16,
            reso: pe[p::RESO],
            sat_type: prm.sat_type,
            sat: pe[p::SATURATOR],
            rev_type: prm.rev_type,
            reverb: pe[p::REVERB],
            shimmer: pe[p::SHIMMER],
            tail: pe[p::TAIL],
            tone: pe[p::TONE],
            dly_len: (u64::from(self.beat) * u64::from(DLY_TWELFTHS[usize::from(prm.dly_div) % DLY_TWELFTHS.len()]) / 48) as u32,
            dly_fb: pe[p::DLY_FB],
            dly_tone: pe[p::DLY_TONE],
            dly_mix: pe[p::DLY_MIX],
            dly_spread: pe[p::DLY_SPREAD],
            dly_wow: pe[p::DLY_WOW],
            mod_type: prm.mod_type,
            mod_rate: pe[p::MOD_RATE],
            mod_depth: pe[p::MOD_DEPTH],
            mod_mix: pe[p::MOD_MIX],
            drum_rev: dcfg.rev,
            perf: self.perf,
            beat: self.beat,
        };
        let reverb_on = self.reverb_on;
        for chunk in out.chunks_mut(128) {
            let n = chunk.len();
            self.drums.render(&mut self.dbuf[..n]);
            self.fx.process(chunk, &self.dbuf[..n], &fxs, reverb_on);
        }
        let mut peak = 0;
        for f in out.iter() {
            peak = peak.max(f[0].abs().max(f[1].abs()));
        }
        self.last_peak = (peak >> 8).min(32_767);
    }
}
