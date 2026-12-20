//! Stato dell'interfaccia del synth granulare: pagine, preset, slot, arpeggiatore.
//! Logica pura, testabile su PC. Nessuna dipendenza dal BSP.
use granular_core::engine::{p, NP};
use granular_core::fixed::SCALE_NAMES;
use granular_core::drums::{DrumCfg, VOICES as DRUM_VOICES};
use granular_core::fx::{pf, DLY_DIVS, DLY_NAMES, FILTER_NAMES, MOD_NAMES, MOD_TYPES, REV_NAMES, SAT_NAMES};
use granular_core::lfo::LFO_NAMES;
use granular_core::speech::{SpeechCfg, TEXT_LEN, VOICE_NAMES, VOICE_COUNT};
use granular_core::engine::{DIR_NAMES, VOICE_MODES};
use granular_core::{GranularEngine, Params, SourceKind, GRAIN_MODES};

pub(super) const KEYS: usize = 27;
/// Prima nota MIDI della tastiera FM-1 (F3).
const FIRST_NOTE: i32 = 53;
/// Nota della voce manuale PLAY (C3).
const PLAY_NOTE: u8 = 60;
pub(super) const FACTORY: u8 = 14;
pub(super) const USER: u8 = 4;
pub(super) const PRESETS: u8 = FACTORY + USER;
const KNOB_STEP: i32 = 512; // 64 scatti per tutta la corsa
const DEPTH_STEP: i32 = 1024;
pub(super) const OCT_MIN: i8 = -2;
pub(super) const OCT_MAX: i8 = 1;

#[cfg(not(feature = "granular-lite"))]
pub(super) type Engine = GranularEngine<12, 8>;
#[cfg(feature = "granular-lite")]
pub(super) type Engine = GranularEngine<6, 4>;
#[cfg(not(feature = "granular-lite"))]
pub(super) const REVERB: bool = true;
#[cfg(feature = "granular-lite")]
pub(super) const REVERB: bool = false;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ch {
    GrainMode,
    PitchRange,
    Scale,
    Touch,
    FilterType,
    SatType,
    RevType,
    ArpMode,
    Coherent,
    Source,
    LfoShape(u8),
    GenMode,
    GenSteps,
    GenHits,
    GenRot,
    GenNote,
    GenBSteps,
    GenBHits,
    GenBRot,
    GenBNote,
    GenStyle,
    GenDiv,
    GenDir,
    GenRatchet,
    VoiceSel,
    VoiceTrig,
    VoiceMix,
    TextCur,
    TextChar,
    TextLen,
    TextPhrase,
    TextEdit,
    DlyDiv,
    ModType,
    VoiceLang,
    VoiceRoute,
    DrumKit,
    LaunchLatch,
    DrumSound,
    DrumRoute,
    Direction,
    VoiceMode,
    Freeze,
    LfoSync,
    LfoRetrig,
    ArmDrum,
    ArmGen,
    ArmVoice,
    VoiceOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    None,
    P(u8),
    C(Ch),
    LfoSpeed(u8),
    ArpRate,
    Gen(u8),
    Voice(u8),
    Drum(u8),
}

const N: Slot = Slot::None;
const fn c(ch: Ch) -> Slot {
    Slot::C(ch)
}

pub(super) const PAGES: u8 = 23;
pub(super) const PAGE_GRAIN2: u8 = 20;
pub(super) const PAGE_SAMPLE: u8 = 21;
pub(super) const PAGE_RUN: u8 = 22;
pub(super) const PAGE_DELAY: u8 = 15;
pub(super) const PAGE_MOD: u8 = 16;
pub(super) const PAGE_LAUNCH: u8 = 17;
pub(super) const PAGE_DRUM: u8 = 18;
pub(super) const PAGE_RHYTHM: u8 = 10;
pub(super) const PAGE_VOICE: u8 = 13;
pub(super) const PAGE_TEXT: u8 = 14;
pub(super) const PAGE_TITLES: [&[u8; 8]; PAGES as usize] = [
    b"GRAIN   ", b"SEL     ", b"FILTER  ", b"SATURATE", b"REVERB  ", b"ENVELOPE", b"LFO 1   ", b"LFO 2   ", b"LFO 3   ", b"GLOBAL  ", b"RHYTHM A", b"RHYTHM B", b"RHYTHM C", b"VOICE   ", b"TEXT    ", b"DELAY   ", b"MOD FX  ", b"LAUNCH  ", b"DRUM A  ", b"DRUM B  ", b"GRAIN 2 ", b"SAMPLE  ", b"START   ",
];
pub(super) const PAGE_FILTER: u8 = 2;
pub(super) const PAGE_LFO: u8 = 6;

const fn pp(i: usize) -> Slot {
    Slot::P(i as u8)
}

/// 4 manopole base + 4 manopole con EDIT premuto, per ogni pagina.
const SLOTS: [[Slot; 8]; PAGES as usize] = [
    [pp(p::SIZE), pp(p::GRAINS), pp(p::POSITION), pp(p::PITCH), pp(p::CLOUD), pp(p::SPREAD), pp(p::DETUNE), pp(p::SHAPE)],
    [pp(p::REVERSE), pp(p::DIFFUSE), pp(p::VOLUME), c(Ch::GrainMode), c(Ch::PitchRange), c(Ch::Scale), c(Ch::Touch), pp(p::SUB)],
    [pp(p::CUTOFF), pp(p::RESO), pp(p::ENV_MOD), c(Ch::FilterType), N, N, N, N],
    [pp(p::SATURATOR), c(Ch::SatType), pp(p::DIFFUSE), N, N, N, N, N],
    [pp(p::REVERB), pp(p::TAIL), pp(p::TONE), c(Ch::RevType), pp(p::SHIMMER), N, N, N],
    [pp(p::ATTACK), pp(p::DECAY), pp(p::SUSTAIN), pp(p::RELEASE), pp(p::ENV_MOD), pp(p::CUTOFF), N, N],
    [Slot::LfoSpeed(0), c(Ch::LfoShape(0)), c(Ch::LfoSync), pp(p::LFO_FADE), c(Ch::LfoRetrig), N, N, N],
    [Slot::LfoSpeed(1), c(Ch::LfoShape(1)), c(Ch::LfoSync), pp(p::LFO_FADE), c(Ch::LfoRetrig), N, N, N],
    [Slot::LfoSpeed(2), c(Ch::LfoShape(2)), c(Ch::LfoSync), pp(p::LFO_FADE), c(Ch::LfoRetrig), N, N, N],
    [c(Ch::Source), c(Ch::Coherent), c(Ch::ArpMode), Slot::ArpRate, c(Ch::Touch), c(Ch::GenNote), Slot::Gen(4), N],
    [Slot::Gen(0), c(Ch::GenMode), c(Ch::GenSteps), c(Ch::GenHits), c(Ch::GenRot), Slot::Gen(1), Slot::Gen(2), Slot::Gen(3)],
    [c(Ch::GenBSteps), c(Ch::GenBHits), c(Ch::GenBRot), c(Ch::GenBNote), c(Ch::GenStyle), c(Ch::GenDiv), c(Ch::GenDir), c(Ch::GenRatchet)],
    [Slot::Gen(5), Slot::Gen(6), Slot::Gen(7), Slot::Gen(4), c(Ch::GenNote), Slot::Gen(8), N, N],
    [c(Ch::VoiceOn), c(Ch::TextPhrase), c(Ch::VoiceSel), Slot::Voice(1), Slot::Voice(0), Slot::Voice(2), c(Ch::VoiceLang), c(Ch::VoiceTrig)],
    [c(Ch::TextCur), c(Ch::TextChar), c(Ch::TextLen), c(Ch::TextPhrase), c(Ch::TextEdit), c(Ch::VoiceMix), c(Ch::VoiceRoute), Slot::Voice(3)],
    [c(Ch::DlyDiv), pp(p::DLY_FB), pp(p::DLY_TONE), pp(p::DLY_MIX), pp(p::DLY_SPREAD), pp(p::DLY_WOW), N, N],
    [c(Ch::ModType), pp(p::MOD_RATE), pp(p::MOD_DEPTH), pp(p::MOD_MIX), N, N, N, N],
    [c(Ch::LaunchLatch), Slot::Gen(0), pp(p::DLY_MIX), pp(p::REVERB), pp(p::DLY_FB), pp(p::SATURATOR), pp(p::CUTOFF), pp(p::RESO)],
    [c(Ch::DrumKit), Slot::Drum(0), Slot::Drum(1), Slot::Drum(2), Slot::Drum(3), Slot::Drum(4), Slot::Drum(5), Slot::Drum(6)],
    [Slot::Drum(8), Slot::Drum(9), Slot::Drum(10), Slot::Drum(11), Slot::Drum(12), Slot::Drum(13), Slot::Drum(7), Slot::Gen(3)],
    [pp(p::TIMING), pp(p::JITTER), pp(p::SPEED), c(Ch::Direction), pp(p::BLEND), pp(p::SIZE_RND), pp(p::SHAPE_RND), c(Ch::Freeze)],
    [pp(p::SMP_START), pp(p::SMP_END), pp(p::POS_RATE), pp(p::POS_DEPTH), pp(p::GLIDE), c(Ch::VoiceMode), N, N],
    [c(Ch::ArmDrum), c(Ch::ArmGen), c(Ch::ArmVoice), c(Ch::DrumSound), c(Ch::DrumKit), Slot::Gen(0), Slot::Drum(0), c(Ch::DrumRoute)],
];

pub(super) const PARAM_NAMES: [&[u8; 8]; NP] = [
    b"SIZE    ", b"GRAINS  ", b"POSITION", b"PITCH   ", b"CLOUD   ", b"SPREAD  ", b"DETUNE  ", b"SHAPE   ", b"DIFFUSE ",
    b"REVERSE ", b"VOLUME  ", b"ATTACK  ", b"DECAY   ", b"SUSTAIN ", b"RELEASE ", b"CUTOFF  ", b"RESO    ", b"ENV-FILT",
    b"SATURATE", b"REVERB  ", b"SHIMMER ", b"TAIL    ", b"TONE    ",
    b"FEEDBACK", b"DLY TONE", b"DLY MIX ", b"WIDTH   ", b"WOW     ", b"MOD RATE", b"MOD DEPT", b"MOD MIX ", b"SUB     ",
    b"BLEND   ", b"SPEED   ", b"TIMING  ", b"JITTER  ", b"POS RATE", b"POS DEPT", b"SIZE RND", b"SHAPE RN", b"SMP STRT", b"SMP END ", b"GLIDE   ", b"LFO FADE",
];
fn choice_name(ch: Ch) -> [u8; 8] {
    *match ch {
        Ch::GrainMode => b"MODE    ",
        Ch::PitchRange => b"RANGE   ",
        Ch::Scale => b"SCALE   ",
        Ch::Touch => b"TOUCH   ",
        Ch::FilterType | Ch::SatType | Ch::RevType => b"TYPE    ",
        Ch::ArpMode => b"ARP MODE",
        Ch::Coherent => b"PHASE   ",
        Ch::Source => b"SOURCE  ",
        Ch::LfoShape(_) => b"SHAPE   ",
        Ch::GenMode => b"PATTERN ",
        Ch::GenSteps => b"STEPS   ",
        Ch::GenHits => b"HITS    ",
        Ch::GenRot => b"ROTATE  ",
        Ch::GenNote => b"NOTES   ",
        Ch::GenBSteps => b"B STEPS ",
        Ch::GenBHits => b"B HITS  ",
        Ch::GenBRot => b"B ROTATE",
        Ch::GenBNote => b"B NOTE  ",
        Ch::GenStyle => b"STYLE   ",
        Ch::GenDiv => b"DIVISION",
        Ch::GenDir => b"DIRECT  ",
        Ch::GenRatchet => b"RATCHET ",
        Ch::VoiceSel => b"VOICE   ",
        Ch::VoiceTrig => b"TRIGGER ",
        Ch::VoiceMix => b"MIX     ",
        Ch::TextCur => b"CURSOR  ",
        Ch::TextChar => b"CHAR    ",
        Ch::TextLen => b"LENGTH  ",
        Ch::TextPhrase => b"PHRASE  ",
        Ch::TextEdit => b"INS/DEL ",
        Ch::DlyDiv => b"TIME    ",
        Ch::ModType => b"TYPE    ",
        Ch::VoiceLang => b"LANGUAGE",
        Ch::VoiceRoute => b"TO GRAIN",
        Ch::DrumKit => b"KIT     ",
        Ch::LaunchLatch => b"PADS    ",
        Ch::DrumSound => b"SOUND   ",
        Ch::DrumRoute => b"TO GRAIN",
        Ch::Direction => b"DIRECT  ",
        Ch::VoiceMode => b"VOICES  ",
        Ch::Freeze => b"FREEZE  ",
        Ch::LfoSync => b"SYNC    ",
        Ch::LfoRetrig => b"RETRIG  ",
        Ch::ArmDrum => b"DRUMS   ",
        Ch::ArmGen => b"RHYTHM  ",
        Ch::ArmVoice => b"VOICE   ",
        Ch::VoiceOn => b"SPEAK   ",
    }
}

pub(super) const GEN_MODES: [&str; 3] = ["EUCLID", "PROB", "EUC+PROB"];
pub(super) const GEN_NOTES: [&str; 3] = ["CYCLE", "RANDOM", "WALK"];
const NUMS: [&str; 41] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33", "34", "35", "36", "37", "38", "39", "40"];
const GEN_NAMES: [&[u8; 8]; 9] = [b"TEMPO   ", b"PROB    ", b"GATE    ", b"SWING   ", b"EVOLVE  ", b"JUMP POS", b"JUMP FIL", b"ACCENT  ", b"RATCH P "];
const VOICE_PARAM_NAMES: [&[u8; 8]; 4] = [b"LEVEL   ", b"SPEED   ", b"PITCH   ", b"FORMANT "];
pub(super) const GEN_DIVS: [&str; 4] = ["1/8", "1/16", "1/16T", "1/32"];
pub(super) const GEN_DIRS: [&str; 4] = ["FORWARD", "REVERSE", "PENDULUM", "RANDOM"];
pub(super) const GEN_BNOTES: [&str; 4] = ["SAME", "OCTAVE+", "FIFTH+", "OCTAVE-"];
pub(super) const GEN_STYLES: [&str; 8] = ["FOUR", "TECHNO", "BROKEN", "POLY 5-4", "SHUFFLE", "BURST", "SPARSE", "CHAOS"];
pub(super) const VOICE_TRIGS: [&str; 3] = ["LOOP", "SYLLABLE", "WORD"];
pub(super) const VOICE_MIXES: [&str; 2] = ["GRAINS+VOX", "VOX ONLY"];
pub(super) const VOICE_LANGS: [&str; 2] = ["ITALIANO", "ENGLISH"];
pub(super) const VOICE_ROUTES: [&str; 3] = ["NO DIRECT", "GRAINS", "BOTH"];
pub(super) const DRUM_KITS: [&str; 12] = ["HOUSE", "TECHNO", "DUB", "BROKEN", "TRAP", "BREAK", "ELECTRO", "MINIMAL", "808 DUB", "CLICK A", "CLICK B", "PULSE"];
pub(super) const DRUM_SOUNDS: [&str; 3] = ["ANALOG", "808", "GLITCH"];
pub(super) const DRUM_ROUTES: [&str; 3] = ["DIRECT", "GRAINS", "BOTH"];
const ONOFF: [&str; 2] = ["OFF", "ON"];
const ARMED: [&str; 2] = ["SKIP", "START"];
pub(super) const LATCHES: [&str; 2] = ["MOMENT", "LATCH"];
const DRUM_PARAM_NAMES: [&[u8; 8]; 14] = [b"LEVEL   ", b"TUNE    ", b"DECAY   ", b"DENSITY ", b"FILL    ", b"REV SEND", b"DUCK    ", b"DRIVE   ", b"KICK    ", b"SNARE   ", b"CLAP    ", b"C HAT   ", b"O HAT   ", b"PERC    "];
pub(super) const CHARSET: &[u8; 38] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";
const CHAR_STRS: [&str; 38] = ["SPACE", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "-"];
const PHRASES: [&[u8]; 12] = [b"CIAO MONDO", b"ELETTRONICA GRANULARE", b"FM UNO SINTETIZZATORE", b"NOI SIAMO IL RITMO", b"UNO DUE TRE QUATTRO", b"LA MACCHINA CANTA", b"SUONO DI NUVOLE E POLVERE", b"BUONGIORNO UMANI", b"HELLO WORLD", b"THE MACHINE SINGS", b"ONE TWO THREE FOUR", b"GRANULAR SYNTHESIZER"];
pub(super) const ARP_MODES: [&str; 4] = ["OFF", "UP", "DOWN", "RANDOM"];
const SOURCE_NAMES: [&str; 3] = ["MORPH", "FORMANT", "ODD"];

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub params: Params,
    pub kind: SourceKind,
}

struct Pr {
    name: &'static [u8; 8],
    kind: SourceKind,
    /// (parametro, valore) da sovrapporre all'INIT.
    set: &'static [(usize, u16)],
    filter: u8,
    sat: u8,
    rev: u8,
    scale: u8,
    mode: u8,
    coherent: bool,
}

const PRESET_LIST: [Pr; FACTORY as usize] = [
    // Partenza: suono semplice, nessun effetto (riverbero, delay, saturazione, filtro e modulazione spenti)
    Pr { name: b"BASIC   ", kind: SourceKind::Morph, set: &[(p::SIZE, 20000), (p::GRAINS, 14000), (p::POSITION, 5000), (p::CLOUD, 5000), (p::SPREAD, 16000), (p::ATTACK, 3000), (p::RELEASE, 12000), (p::REVERB, 0), (p::SHIMMER, 0), (p::SATURATOR, 0), (p::DLY_MIX, 0), (p::MOD_MIX, 0)], filter: 0, sat: 0, rev: 1, scale: 0, mode: 1, coherent: true },
    Pr { name: b"CLOUD   ", kind: SourceKind::Morph, set: &[(p::SIZE, 24000), (p::GRAINS, 18000), (p::POSITION, 12000), (p::CLOUD, 18000), (p::DETUNE, 3000), (p::SPREAD, 28000), (p::ATTACK, 14000), (p::RELEASE, 20000), (p::REVERB, 14000), (p::TAIL, 22000)], filter: 0, sat: 0, rev: 1, scale: 0, mode: 1, coherent: true },
    Pr { name: b"GLITCH  ", kind: SourceKind::Odd, set: &[(p::SIZE, 7000), (p::GRAINS, 30000), (p::POSITION, 8000), (p::CLOUD, 12000), (p::REVERSE, 14000), (p::SPREAD, 20000), (p::RELEASE, 6000), (p::SATURATOR, 12000)], filter: 0, sat: 2, rev: 2, scale: 0, mode: 2, coherent: false },
    Pr { name: b"PAD     ", kind: SourceKind::Formant, set: &[(p::SIZE, 28000), (p::GRAINS, 14000), (p::POSITION, 6000), (p::CLOUD, 8000), (p::SPREAD, 22000), (p::ATTACK, 20000), (p::RELEASE, 26000), (p::REVERB, 16000), (p::TAIL, 24000), (p::DIFFUSE, 8000)], filter: 1, sat: 0, rev: 0, scale: 0, mode: 1, coherent: true },
    Pr { name: b"BUZZ    ", kind: SourceKind::Odd, set: &[(p::SIZE, 2500), (p::GRAINS, 32000), (p::POSITION, 20000), (p::CLOUD, 1000), (p::SPREAD, 6000), (p::RELEASE, 4000), (p::SATURATOR, 14000), (p::CUTOFF, 22000), (p::RESO, 14000)], filter: 1, sat: 0, rev: 1, scale: 0, mode: 1, coherent: true },
    Pr { name: b"SHIMMER ", kind: SourceKind::Morph, set: &[(p::SIZE, 20000), (p::GRAINS, 24000), (p::POSITION, 4000), (p::CLOUD, 10000), (p::DETUNE, 9000), (p::REVERSE, 9000), (p::SPREAD, 30000), (p::ATTACK, 10000), (p::RELEASE, 24000), (p::REVERB, 18000), (p::SHIMMER, 20000), (p::TAIL, 26000)], filter: 0, sat: 0, rev: 1, scale: 4, mode: 1, coherent: false },
    Pr { name: b"VOWEL   ", kind: SourceKind::Formant, set: &[(p::SIZE, 14000), (p::GRAINS, 22000), (p::POSITION, 16000), (p::CLOUD, 2500), (p::SPREAD, 14000), (p::ATTACK, 800), (p::RELEASE, 9000), (p::CUTOFF, 16000), (p::RESO, 18000)], filter: 3, sat: 0, rev: 2, scale: 0, mode: 1, coherent: true },
    Pr { name: b"DUST    ", kind: SourceKind::Morph, set: &[(p::SIZE, 3000), (p::GRAINS, 6000), (p::POSITION, 10000), (p::CLOUD, 30000), (p::DETUNE, 12000), (p::REVERSE, 8000), (p::SPREAD, 32000), (p::RELEASE, 14000), (p::REVERB, 12000)], filter: 0, sat: 0, rev: 1, scale: 0, mode: 2, coherent: false },
    Pr { name: b"CRUSH   ", kind: SourceKind::Odd, set: &[(p::SIZE, 9000), (p::GRAINS, 28000), (p::SATURATOR, 22000), (p::POSITION, 5000), (p::CLOUD, 6000), (p::CUTOFF, 26000), (p::RELEASE, 5000)], filter: 0, sat: 2, rev: 2, scale: 0, mode: 1, coherent: true },
    Pr { name: b"WOBBLE  ", kind: SourceKind::Formant, set: &[(p::SIZE, 18000), (p::GRAINS, 24000), (p::CUTOFF, 12000), (p::RESO, 18000), (p::SPREAD, 20000), (p::RELEASE, 10000)], filter: 1, sat: 3, rev: 1, scale: 0, mode: 1, coherent: true },
    Pr { name: b"CHORD   ", kind: SourceKind::Morph, set: &[(p::SIZE, 22000), (p::GRAINS, 26000), (p::CLOUD, 2000), (p::DETUNE, 22000), (p::SPREAD, 24000), (p::ATTACK, 6000), (p::RELEASE, 18000), (p::REVERB, 10000)], filter: 0, sat: 0, rev: 0, scale: 6, mode: 1, coherent: true },
    Pr { name: b"CLICKS  ", kind: SourceKind::Odd, set: &[(p::SIZE, 1800), (p::GRAINS, 26000), (p::TIMING, 22500), (p::POSITION, 9000), (p::POS_RATE, 31000), (p::POS_DEPTH, 24000), (p::CLOUD, 600), (p::SHAPE, 32767), (p::SPREAD, 32000), (p::PITCH, 21000), (p::DETUNE, 5000), (p::ATTACK, 0), (p::DECAY, 5000), (p::SUSTAIN, 20000), (p::RELEASE, 2500), (p::CUTOFF, 6000), (p::RESO, 12000), (p::SATURATOR, 14000), (p::REVERB, 0), (p::DLY_MIX, 6000), (p::DLY_FB, 9000), (p::DLY_TONE, 24000)], filter: 2, sat: 2, rev: 2, scale: 4, mode: 1, coherent: false },
    Pr { name: b"SWEEP   ", kind: SourceKind::Odd, set: &[(p::SIZE, 12000), (p::GRAINS, 22000), (p::CLOUD, 5000), (p::SPREAD, 22000), (p::RESO, 20000), (p::CUTOFF, 8000), (p::ENV_MOD, 30000), (p::DECAY, 20000), (p::SUSTAIN, 8000), (p::REVERB, 12000)], filter: 1, sat: 4, rev: 1, scale: 0, mode: 1, coherent: true },
    Pr { name: b"SHIMDUB ", kind: SourceKind::Morph, set: &[(p::SIZE, 22000), (p::GRAINS, 17000), (p::POSITION, 5000), (p::CLOUD, 7000), (p::SPREAD, 22000), (p::ATTACK, 4000), (p::RELEASE, 22000), (p::REVERB, 15000), (p::SHIMMER, 17000), (p::TAIL, 27000), (p::TONE, 18000), (p::DLY_MIX, 15000), (p::DLY_FB, 21500), (p::DLY_TONE, 9000), (p::DLY_SPREAD, 14000), (p::DLY_WOW, 5000)], filter: 0, sat: 0, rev: 1, scale: 0, mode: 1, coherent: true },
];

#[inline(never)]
fn factory(index: u8) -> Patch {
    let pr = &PRESET_LIST[usize::from(index % FACTORY)];
    let mut params = Params::default();
    for &(i, v) in pr.set {
        params.v[i] = v;
    }
    params.filter_type = pr.filter;
    params.sat_type = pr.sat;
    params.rev_type = pr.rev;
    params.scale = pr.scale;
    params.grain_mode = pr.mode;
    params.coherent = pr.coherent;
    params.dly_div = if index % FACTORY == 13 { 5 } else { params.dly_div };
    // modulazioni di esempio per alcuni preset
    if index % FACTORY == 0 {
        params.mod_type = 0;
    }
    match index % FACTORY {
        13 => {
            params.lfo_speed[0] = 4_000;
            params.depth[0][p::POSITION] = 3_000;
        }
        1 => {
            params.lfo_speed[0] = 6_000;
            params.depth[0][p::POSITION] = 6_000;
        }
        5 => {
            params.lfo_shape[1] = 5;
            params.lfo_speed[1] = 9_000;
            params.depth[1][p::PITCH] = 1_500;
            params.depth[1][p::SPREAD] = 8_000;
        }
        9 => {
            params.lfo_speed[0] = 14_000;
            params.lfo_shape[0] = 0;
            params.depth[0][p::CUTOFF] = 12_000;
        }
        11 => {
            // CLICKS: glitch minimale, LFO a scalini sincronizzati al tempo
            params.lfo_sync = true;
            params.lfo_shape = [4, 15, 8];
            params.lfo_speed = [26_000, 22_000, 20_000];
            params.depth[0][p::POSITION] = 14_000;
            params.depth[1][p::PITCH] = 5_000;
            params.depth[2][p::CUTOFF] = 9_000;
            params.depth[2][p::SIZE] = -3_000;
        }
        _ => {}
    }
    Patch { params, kind: pr.kind }
}

/// Parte dello stato che serve al thread audio: copiata a ogni blocco.
#[derive(Clone, Copy, Debug)]
pub(super) struct Live {
    pub params: Params,
    pub kind: SourceKind,
    pub octave: i8,
    pub revision: u32,
    pub arp_mode: u8,
    pub arp_rate: u16,
    pub play: bool,
    pub gen_on: bool,
    pub gen_mode: u8,
    pub steps: u8,
    pub hits: u8,
    pub rot: u8,
    pub gen_note: u8,
    /// tempo, probabilita', gate, swing, evoluzione
    pub gen_v: [u16; 9],
    pub b_steps: u8,
    pub b_hits: u8,
    pub b_rot: u8,
    pub b_note: u8,
    pub style: u8,
    pub div: u8,
    pub dir: u8,
    pub ratchet: u8,
    pub v_on: bool,
    pub v_trig: u8,
    pub v_voice: u8,
    pub v_only: bool,
    /// livello, velocita', intonazione, formanti
    pub v_v: [u16; 4],
    pub text: [u8; TEXT_LEN],
    pub text_len: u8,
    pub text_rev: u8,
    pub v_lang: u8,
    pub v_route: u8,
    pub drum_on: bool,
    pub drum_kit: u8,
    /// level, tune, decay, density, fill, rev, duck, drive, kick..perc
    pub drum_v: [u16; 14],
    pub pad_mode: bool,
    pub latch: bool,
    pub drum_sound: u8,
    pub drum_route: u8,
    pub arm_drum: bool,
    pub arm_gen: bool,
    pub arm_voice: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Ui {
    pub live: Live,
    pub page: u8,
    pub preset: u8,
    pub lfo_sel: u8,
    pub saves: u8,
    pub cursor: u8,
    pub phrase: u8,
}

/// Slot utente (RAM: si perdono allo spegnimento). Separati da `Ui` per tenere piccolo lo stato condiviso.
#[derive(Clone, Copy, Debug)]
pub struct Bank {
    pub(super) slots: [Patch; USER as usize],
    pub(super) saved: [bool; USER as usize],
}

impl Bank {
    #[inline(never)]
    pub fn new() -> Self {
        Bank { slots: [factory(0); USER as usize], saved: [false; USER as usize] }
    }

    /// Costruisce il banco direttamente in `slot` (RAM statica) senza passare dallo stack.
    #[inline(never)]
    pub fn init_in_place(slot: &mut core::mem::MaybeUninit<Bank>) -> &mut Bank {
        let p = slot.as_mut_ptr();
        // SAFETY: ogni campo viene scritto per intero prima di `assume_init_mut`.
        unsafe {
            for i in 0..USER as usize {
                core::ptr::addr_of_mut!((*p).slots[i]).write(factory(0));
            }
            core::ptr::addr_of_mut!((*p).saved).write([false; USER as usize]);
            slot.assume_init_mut()
        }
    }
}

impl Default for Ui {
    #[inline(never)]
    fn default() -> Self {
        let init = factory(0);
        let mut ui = Ui {
            live: Live {
                params: init.params,
                kind: init.kind,
                octave: 0,
                revision: 1,
                arp_mode: 0,
                arp_rate: 16_000,
                play: false,
                gen_on: false,
                gen_mode: 0,
                steps: 16,
                hits: 5,
                rot: 0,
                gen_note: 0,
                gen_v: [14_000, 26_000, 16_000, 0, 6_000, 4_000, 6_000, 14_000, 10_000],
                b_steps: 12,
                b_hits: 3,
                b_rot: 0,
                b_note: 1,
                style: 0,
                div: 1,
                dir: 0,
                ratchet: 2,
                v_on: false,
                v_trig: 2,
                v_voice: 1,
                v_only: true,
                v_v: [24_000, 655, 16_384, 16_384],
                text: *b"HELLO WORLD                             ",
                text_len: 11,
                text_rev: 1,
                v_lang: 1,
                v_route: 0,
                drum_on: false,
                drum_kit: 9,
                // solo kick e snare: densita' e fill a zero, le altre voci a volume zero
                drum_v: [24_000, 16_384, 16_384, 0, 0, 10_000, 0, 4_000, 28_000, 0, 22_000, 18_000, 14_000, 20_000],
                pad_mode: false,
                latch: false,
                drum_sound: 2,
                drum_route: 0,
                arm_drum: true,
                arm_gen: false,
                arm_voice: false,
            },
            page: 0,
            preset: 0,
            lfo_sel: 0,
            saves: 0,
            cursor: 0,
            phrase: 8,
        };
        let _ = &mut ui;
        ui
    }
}

fn step(v: u16, detents: i8) -> u16 {
    (i32::from(v) + i32::from(detents) * KNOB_STEP).clamp(0, 32_767) as u16
}

fn bump(rev: &mut u32) {
    *rev = rev.wrapping_add(1);
}

/// Applica un "stile" ritmico: imposta lunghezze, colpi, divisione, ratchet, ecc.
fn apply_style(l: &mut Live, style: u8) {
    // steps, hits, rot, b_steps, b_hits, div, dir, ratchet, swing, prob, evolve, mode
    const T: [[u16; 12]; 8] = [
        [16, 4, 0, 16, 0, 1, 0, 1, 0, 32_767, 0, 0],
        [16, 5, 0, 12, 3, 1, 0, 2, 0, 32_767, 3_000, 0],
        [16, 7, 2, 11, 4, 1, 0, 1, 9_000, 30_000, 2_000, 0],
        [5, 3, 0, 4, 3, 1, 0, 1, 0, 32_767, 0, 0],
        [12, 7, 0, 8, 3, 2, 0, 1, 6_000, 32_767, 0, 0],
        [8, 3, 1, 5, 2, 1, 0, 3, 0, 28_000, 0, 0],
        [16, 3, 0, 7, 2, 1, 0, 2, 0, 18_000, 8_000, 2],
        [13, 6, 0, 7, 3, 1, 3, 2, 3_000, 24_000, 20_000, 2],
    ];
    let t = T[usize::from(style % 8)];
    l.steps = t[0] as u8;
    l.hits = t[1] as u8;
    l.rot = t[2] as u8;
    l.b_steps = t[3] as u8;
    l.b_hits = t[4] as u8;
    l.div = t[5] as u8;
    l.dir = t[6] as u8;
    l.ratchet = t[7] as u8;
    l.gen_v[3] = t[8];
    l.gen_v[1] = t[9];
    l.gen_v[4] = t[10];
    l.gen_mode = t[11] as u8;
}

pub(super) fn choice_count(ch: Ch) -> u8 {
    match ch {
        Ch::GrainMode => GRAIN_MODES.len() as u8,
        Ch::PitchRange => 3,
        Ch::Scale => SCALE_NAMES.len() as u8,
        Ch::Touch => (NP + 1) as u8,
        Ch::FilterType => 5, // OFF (indice 5) non e' piu' selezionabile: un filtro a meta' corsa equivale
        Ch::SatType => SAT_NAMES.len() as u8,
        Ch::RevType => REV_NAMES.len() as u8,
        Ch::ArpMode => ARP_MODES.len() as u8,
        Ch::Coherent => 2,
        Ch::Source => SourceKind::COUNT,
        Ch::LfoShape(_) => LFO_NAMES.len() as u8,
        Ch::GenMode => 3,
        Ch::GenSteps => 16,
        Ch::GenHits => 17,
        Ch::GenRot => 16,
        Ch::GenNote => 3,
        Ch::GenBSteps => 16,
        Ch::GenBHits => 17,
        Ch::GenBRot => 16,
        Ch::GenBNote => 4,
        Ch::GenStyle => 8,
        Ch::GenDiv => 4,
        Ch::GenDir => 4,
        Ch::GenRatchet => 4,
        Ch::VoiceSel => VOICE_COUNT,
        Ch::VoiceTrig => 3,
        Ch::VoiceMix => 2,
        Ch::TextCur => TEXT_LEN as u8,
        Ch::TextChar => 38,
        Ch::TextLen => TEXT_LEN as u8,
        Ch::TextPhrase => 12,
        Ch::TextEdit => 3,
        Ch::DlyDiv => DLY_DIVS,
        Ch::ModType => MOD_TYPES,
        Ch::VoiceLang => 2,
        Ch::VoiceRoute => 3,
        Ch::DrumKit => 12,
        Ch::LaunchLatch | Ch::Freeze | Ch::LfoSync | Ch::LfoRetrig | Ch::ArmDrum | Ch::ArmGen | Ch::ArmVoice | Ch::VoiceOn => 2,
        Ch::DrumSound => 3,
        Ch::DrumRoute => 3,
        Ch::Direction => DIR_NAMES.len() as u8,
        Ch::VoiceMode => 3,
    }
}

impl Ui {
    pub fn load_preset(&mut self, index: u8, bank: &Bank) {
        let index = index % PRESETS;
        let patch = if index < FACTORY { factory(index) } else { bank.slots[usize::from(index - FACTORY)] };
        self.preset = index;
        self.live.params = patch.params;
        self.live.kind = patch.kind;
        bump(&mut self.live.revision);
    }

    pub fn preset_name(&self, bank: &Bank) -> [u8; 8] {
        if self.preset < FACTORY {
            *PRESET_LIST[usize::from(self.preset)].name
        } else {
            let mut n = *b"USER  - ";
            n[5] = b'1' + (self.preset - FACTORY);
            if !bank.saved[usize::from(self.preset - FACTORY)] {
                n[7] = b'E';
            }
            n
        }
    }

    pub fn turn_preset(&mut self, detents: i8, bank: &Bank) {
        let n = i32::from(PRESETS);
        self.load_preset((i32::from(self.preset) + i32::from(detents.signum())).rem_euclid(n) as u8, bank);
    }

    pub fn turn_page(&mut self, detents: i8) {
        let n = i32::from(PAGES);
        self.set_page((i32::from(self.page) + i32::from(detents.signum())).rem_euclid(n) as u8);
    }

    pub fn set_page(&mut self, page: u8) {
        self.page = page % PAGES;
        self.live.pad_mode = self.page == PAGE_LAUNCH;
        if (PAGE_LFO..PAGE_LFO + 3).contains(&self.page) {
            self.lfo_sel = self.page - PAGE_LFO;
        }
    }

    /// FX: filtro -> saturator -> reverb -> delay -> mod e di nuovo.
    pub fn button_fx(&mut self) {
        const ORDER: [u8; 5] = [PAGE_FILTER, PAGE_FILTER + 1, PAGE_FILTER + 2, PAGE_DELAY, PAGE_MOD];
        let next = match ORDER.iter().position(|p| *p == self.page) {
            Some(i) => ORDER[(i + 1) % ORDER.len()],
            None => PAGE_FILTER,
        };
        self.set_page(next);
    }

    /// GLO: pagina globale <-> LAUNCH (i tasti diventano pad di effetti).
    pub fn button_glo(&mut self) {
        self.set_page(if self.page == 9 { PAGE_LAUNCH } else { 9 });
    }

    /// START/STOP: avvia tutto cio' che e' abilitato (batteria, ritmo, voce) oppure ferma tutto.
    pub fn button_start(&mut self) {
        if self.running() {
            self.live.drum_on = false;
            self.live.gen_on = false;
            self.live.v_on = false;
            self.live.play = false;
        } else {
            self.live.drum_on = self.live.arm_drum;
            self.live.gen_on = self.live.arm_gen;
            self.live.v_on = self.live.arm_voice;
        }
        bump(&mut self.live.revision);
    }

    /// Qualcosa sta suonando da solo (batteria, ritmo o voce).
    pub fn running(&self) -> bool {
        self.live.drum_on || self.live.gen_on || self.live.v_on || self.live.play
    }

    /// EDIT + START: pagine START -> DRUM A -> DRUM B.
    pub fn button_run_pages(&mut self) {
        let next = match self.page {
            PAGE_RUN => PAGE_DRUM,
            PAGE_DRUM => PAGE_DRUM + 1,
            _ => PAGE_RUN,
        };
        self.set_page(next);
    }

    pub fn button_lfo(&mut self) {
        self.set_page(if (PAGE_LFO..PAGE_LFO + 3).contains(&self.page) { PAGE_LFO + (self.page - PAGE_LFO + 1) % 3 } else { PAGE_LFO + self.lfo_sel });
    }

    pub fn turn_kind(&mut self, detents: i8) {
        self.change_choice(Ch::Source, detents);
    }

    pub fn toggle_quantize(&mut self) {
        self.live.params.coherent = !self.live.params.coherent;
        bump(&mut self.live.revision);
    }

    pub fn toggle_play(&mut self) {
        self.live.play = !self.live.play;
    }

    /// ARP: apre le pagine RHYTHM (A-B-C). Con EDIT abilita/disabilita il ritmo generativo allo START
    /// (se sta gia' suonando lo accende/spegne subito).
    pub fn button_arp(&mut self, shift: bool) {
        let on_rhythm = (PAGE_RHYTHM..PAGE_RHYTHM + 3).contains(&self.page);
        if shift {
            self.live.arm_gen = !self.live.arm_gen;
            if self.running() {
                self.live.gen_on = self.live.arm_gen;
            }
        } else if on_rhythm {
            self.set_page(PAGE_RHYTHM + (self.page - PAGE_RHYTHM + 1) % 3);
        } else {
            self.set_page(PAGE_RHYTHM);
        }
    }

    /// REC: apre VOICE e TEXT. Con EDIT abilita/disabilita la voce parlante allo START.
    pub fn button_voice(&mut self, shift: bool) {
        let on_voice = self.page == PAGE_VOICE || self.page == PAGE_TEXT;
        if shift {
            self.live.arm_voice = !self.live.arm_voice;
            if self.running() {
                self.live.v_on = self.live.arm_voice;
            }
        } else if on_voice {
            self.set_page(if self.page == PAGE_VOICE { PAGE_TEXT } else { PAGE_VOICE });
        } else {
            self.set_page(PAGE_VOICE);
        }
        bump(&mut self.live.revision);
    }

    pub fn bpm(&self) -> u32 {
        gen_bpm(self.live.gen_v[0])
    }

    #[allow(dead_code)]
    pub fn toggle_arp(&mut self) {
        self.live.arp_mode = if self.live.arp_mode == 0 { 1 } else { 0 };
    }

    pub fn shift_octave(&mut self, by: i8) {
        self.live.octave = (self.live.octave + by).clamp(OCT_MIN, OCT_MAX);
    }

    /// SAVE: scrive nel preset utente corrente, altrimenti nel primo slot utente non ancora salvato.
    pub fn save(&mut self, bank: &mut Bank) {
        let slot = if self.preset >= FACTORY {
            self.preset - FACTORY
        } else {
            bank.saved.iter().position(|s| !s).unwrap_or(0) as u8
        };
        bank.slots[usize::from(slot)] = Patch { params: self.live.params, kind: self.live.kind };
        bank.saved[usize::from(slot)] = true;
        self.preset = FACTORY + slot;
        self.saves = self.saves.wrapping_add(1);
    }

    pub fn slot(&self, knob: usize, shift: bool) -> Slot {
        SLOTS[usize::from(self.page)][knob + if shift { 4 } else { 0 }]
    }

    pub fn choice_value(&self, ch: Ch) -> u8 {
        let p = &self.live.params;
        match ch {
            Ch::GrainMode => p.grain_mode,
            Ch::PitchRange => p.pitch_range - 1,
            Ch::Scale => p.scale,
            Ch::Touch => p.pressure_dest,
            Ch::FilterType => p.filter_type,
            Ch::SatType => p.sat_type,
            Ch::RevType => p.rev_type,
            Ch::ArpMode => self.live.arp_mode,
            Ch::Coherent => u8::from(p.coherent),
            Ch::Source => self.live.kind as u8,
            Ch::LfoShape(l) => p.lfo_shape[usize::from(l)],
            Ch::GenMode => self.live.gen_mode,
            Ch::GenSteps => self.live.steps - 1,
            Ch::GenHits => self.live.hits,
            Ch::GenRot => self.live.rot,
            Ch::GenNote => self.live.gen_note,
            Ch::GenBSteps => self.live.b_steps - 1,
            Ch::GenBHits => self.live.b_hits,
            Ch::GenBRot => self.live.b_rot,
            Ch::GenBNote => self.live.b_note,
            Ch::GenStyle => self.live.style,
            Ch::GenDiv => self.live.div,
            Ch::GenDir => self.live.dir,
            Ch::GenRatchet => self.live.ratchet - 1,
            Ch::VoiceSel => self.live.v_voice,
            Ch::VoiceTrig => self.live.v_trig,
            Ch::VoiceMix => u8::from(self.live.v_only),
            Ch::TextCur => self.cursor,
            Ch::TextChar => {
                let c = self.live.text[usize::from(self.cursor)];
                CHARSET.iter().position(|x| *x == c).unwrap_or(0) as u8
            }
            Ch::TextLen => self.live.text_len.saturating_sub(1),
            Ch::TextPhrase => self.phrase,
            Ch::TextEdit => 1,
            Ch::DlyDiv => p.dly_div,
            Ch::ModType => p.mod_type,
            Ch::VoiceLang => self.live.v_lang,
            Ch::VoiceRoute => self.live.v_route,
            Ch::DrumKit => self.live.drum_kit,
            Ch::LaunchLatch => u8::from(self.live.latch),
            Ch::DrumSound => self.live.drum_sound,
            Ch::DrumRoute => self.live.drum_route,
            Ch::Direction => p.direction,
            Ch::VoiceMode => p.voice_mode,
            Ch::Freeze => u8::from(p.freeze),
            Ch::LfoSync => u8::from(p.lfo_sync),
            Ch::LfoRetrig => u8::from(p.lfo_retrig),
            Ch::ArmDrum => u8::from(self.live.arm_drum),
            Ch::ArmGen => u8::from(self.live.arm_gen),
            Ch::ArmVoice => u8::from(self.live.arm_voice),
            Ch::VoiceOn => u8::from(self.live.v_on),
        }
    }

    pub fn choice_text(&self, ch: Ch) -> &'static str {
        let v = usize::from(self.choice_value(ch));
        match ch {
            Ch::GrainMode => GRAIN_MODES[v],
            Ch::PitchRange => ["1 OCT", "2 OCT", "3 OCT"][v],
            Ch::Scale => SCALE_NAMES[v],
            Ch::Touch => {
                if v == 0 {
                    "OFF"
                } else {
                    core::str::from_utf8(PARAM_NAMES[v - 1]).unwrap_or("?").trim_end()
                }
            }
            Ch::FilterType => FILTER_NAMES[v],
            Ch::SatType => SAT_NAMES[v],
            Ch::RevType => REV_NAMES[v],
            Ch::ArpMode => ARP_MODES[v],
            Ch::Coherent => ["FREE", "LOCKED"][v],
            Ch::Source => SOURCE_NAMES[v],
            Ch::LfoShape(_) => LFO_NAMES[v],
            Ch::GenMode => GEN_MODES[v],
            Ch::GenSteps => NUMS[v + 1],
            Ch::GenHits => NUMS[v],
            Ch::GenRot => NUMS[v],
            Ch::GenNote => GEN_NOTES[v],
            Ch::GenBSteps => NUMS[v + 1],
            Ch::GenBHits => NUMS[v],
            Ch::GenBRot => NUMS[v],
            Ch::GenBNote => GEN_BNOTES[v],
            Ch::GenStyle => GEN_STYLES[v],
            Ch::GenDiv => GEN_DIVS[v],
            Ch::GenDir => GEN_DIRS[v],
            Ch::GenRatchet => NUMS[v + 1],
            Ch::VoiceSel => VOICE_NAMES[v],
            Ch::VoiceTrig => VOICE_TRIGS[v],
            Ch::VoiceMix => VOICE_MIXES[v],
            Ch::TextCur => NUMS[v + 1],
            Ch::TextChar => CHAR_STRS[v],
            Ch::TextLen => NUMS[v + 1],
            Ch::TextPhrase => NUMS[v + 1],
            Ch::TextEdit => "INS  DEL",
            Ch::DlyDiv => DLY_NAMES[v],
            Ch::ModType => MOD_NAMES[v],
            Ch::VoiceLang => VOICE_LANGS[v],
            Ch::VoiceRoute => VOICE_ROUTES[v],
            Ch::DrumKit => DRUM_KITS[v],
            Ch::LaunchLatch => LATCHES[v],
            Ch::DrumSound => DRUM_SOUNDS[v],
            Ch::DrumRoute => DRUM_ROUTES[v],
            Ch::Direction => DIR_NAMES[v],
            Ch::VoiceMode => VOICE_MODES[v],
            Ch::Freeze | Ch::LfoSync | Ch::LfoRetrig | Ch::VoiceOn => ONOFF[v],
            Ch::ArmDrum | Ch::ArmGen | Ch::ArmVoice => ARMED[v],
        }
    }

    fn change_choice(&mut self, ch: Ch, detents: i8) {
        if detents == 0 {
            return;
        }
        let n = i32::from(choice_count(ch));
        let v = (i32::from(self.choice_value(ch)) + i32::from(detents.signum())).rem_euclid(n) as u8;
        let p = &mut self.live.params;
        match ch {
            Ch::GrainMode => p.grain_mode = v,
            Ch::PitchRange => p.pitch_range = v + 1,
            Ch::Scale => p.scale = v,
            Ch::Touch => p.pressure_dest = v,
            Ch::FilterType => p.filter_type = v,
            Ch::SatType => p.sat_type = v,
            Ch::RevType => p.rev_type = v,
            Ch::ArpMode => self.live.arp_mode = v,
            Ch::Coherent => p.coherent = v == 1,
            Ch::Source => self.live.kind = SourceKind::from_index(v),
            Ch::LfoShape(l) => p.lfo_shape[usize::from(l)] = v,
            Ch::GenMode => self.live.gen_mode = v,
            Ch::GenSteps => self.live.steps = v + 1,
            Ch::GenHits => self.live.hits = v,
            Ch::GenRot => self.live.rot = v,
            Ch::GenNote => self.live.gen_note = v,
            Ch::GenBSteps => self.live.b_steps = v + 1,
            Ch::GenBHits => self.live.b_hits = v,
            Ch::GenBRot => self.live.b_rot = v,
            Ch::GenBNote => self.live.b_note = v,
            Ch::GenStyle => {
                self.live.style = v;
                apply_style(&mut self.live, v);
            }
            Ch::GenDiv => self.live.div = v,
            Ch::GenDir => self.live.dir = v,
            Ch::GenRatchet => self.live.ratchet = v + 1,
            Ch::VoiceSel => self.live.v_voice = v,
            Ch::VoiceTrig => self.live.v_trig = v,
            Ch::VoiceMix => self.live.v_only = v == 1,
            Ch::DlyDiv => p.dly_div = v,
            Ch::ModType => p.mod_type = v,
            Ch::VoiceLang => self.live.v_lang = v,
            Ch::VoiceRoute => self.live.v_route = v,
            Ch::DrumKit => self.live.drum_kit = v,
            Ch::LaunchLatch => self.live.latch = v == 1,
            Ch::DrumSound => self.live.drum_sound = v,
            Ch::DrumRoute => self.live.drum_route = v,
            Ch::Direction => p.direction = v,
            Ch::VoiceMode => p.voice_mode = v,
            Ch::Freeze => p.freeze = v == 1,
            Ch::LfoSync => p.lfo_sync = v == 1,
            Ch::LfoRetrig => p.lfo_retrig = v == 1,
            Ch::ArmDrum => self.live.arm_drum = v == 1,
            Ch::ArmGen => self.live.arm_gen = v == 1,
            Ch::ArmVoice => self.live.arm_voice = v == 1,
            Ch::VoiceOn => self.live.v_on = v == 1,
            Ch::TextCur => self.cursor = v,
            Ch::TextChar => {
                self.live.text[usize::from(self.cursor)] = CHARSET[usize::from(v)];
                if self.cursor >= self.live.text_len {
                    self.live.text_len = self.cursor + 1;
                }
                self.live.text_rev = self.live.text_rev.wrapping_add(1);
            }
            Ch::TextLen => {
                self.live.text_len = v + 1;
                self.live.text_rev = self.live.text_rev.wrapping_add(1);
                self.cursor = self.cursor.min(v);
            }
            Ch::TextPhrase => {
                self.phrase = v;
                // le frasi 1-8 sono italiane, le altre inglesi
                self.live.v_lang = u8::from(v >= 8);
                let ph = PHRASES[usize::from(v)];
                self.live.text = [b' '; TEXT_LEN];
                self.live.text[..ph.len()].copy_from_slice(ph);
                self.live.text_len = ph.len() as u8;
                self.cursor = 0;
                self.live.text_rev = self.live.text_rev.wrapping_add(1);
            }
            Ch::TextEdit => {
                let c = usize::from(self.cursor);
                let len = usize::from(self.live.text_len);
                if v == 2 && len < TEXT_LEN {
                    self.live.text.copy_within(c..TEXT_LEN - 1, c + 1);
                    self.live.text[c] = b' ';
                    self.live.text_len += 1;
                } else if v == 0 && c < len {
                    self.live.text.copy_within(c + 1..TEXT_LEN, c);
                    self.live.text[TEXT_LEN - 1] = b' ';
                    self.live.text_len = (len as u8).saturating_sub(1).max(1);
                }
                self.live.text_rev = self.live.text_rev.wrapping_add(1);
            }
        }
        bump(&mut self.live.revision);
    }

    /// `shift` = EDIT premuto, `assign` = SEQ premuto (assegna l'LFO selezionato).
    pub fn turn_knobs(&mut self, detents: [i8; 4], shift: bool, assign: bool) {
        for (k, d) in detents.into_iter().enumerate() {
            if d == 0 {
                continue;
            }
            match self.slot(k, shift) {
                Slot::None => {}
                Slot::P(i) if assign => {
                    let dep = &mut self.live.params.depth[usize::from(self.lfo_sel)][usize::from(i)];
                    *dep = (i32::from(*dep) + i32::from(d) * DEPTH_STEP).clamp(-32_767, 32_767) as i16;
                    bump(&mut self.live.revision);
                }
                Slot::P(i) => {
                    let v = &mut self.live.params.v[usize::from(i)];
                    *v = step(*v, d);
                    bump(&mut self.live.revision);
                }
                Slot::C(ch) => self.change_choice(ch, d),
                Slot::LfoSpeed(l) => {
                    let v = &mut self.live.params.lfo_speed[usize::from(l)];
                    *v = step(*v, d);
                    bump(&mut self.live.revision);
                }
                Slot::ArpRate => {
                    self.live.arp_rate = step(self.live.arp_rate, d);
                }
                Slot::Gen(i) => {
                    let v = &mut self.live.gen_v[usize::from(i)];
                    *v = step(*v, d);
                }
                Slot::Voice(i) => {
                    let v = &mut self.live.v_v[usize::from(i)];
                    *v = step(*v, d);
                    bump(&mut self.live.revision);
                }
                Slot::Drum(i) => {
                    let v = &mut self.live.drum_v[usize::from(i)];
                    *v = step(*v, d);
                }
            }
        }
    }

    /// Valore 0..=100 di una manopola continua, `None` per le scelte e gli slot vuoti.
    pub fn knob_percent(&self, knob: usize, shift: bool) -> Option<u8> {
        let v = match self.slot(knob, shift) {
            Slot::P(i) => self.live.params.v[usize::from(i)],
            Slot::LfoSpeed(l) => self.live.params.lfo_speed[usize::from(l)],
            Slot::ArpRate => self.live.arp_rate,
            Slot::Gen(i) => self.live.gen_v[usize::from(i)],
            Slot::Voice(i) => self.live.v_v[usize::from(i)],
            Slot::Drum(i) => self.live.drum_v[usize::from(i)],
            _ => return None,
        };
        Some(((u32::from(v) * 100 + 16_383) / 32_767) as u8)
    }

    /// Cifre degli LFO assegnati al parametro (1..3), 0 = nessuno.
    pub fn lfo_marks(&self, knob: usize, shift: bool) -> [u8; 3] {
        let mut out = [b'-'; 3];
        if let Slot::P(i) = self.slot(knob, shift) {
            for l in 0..3 {
                if self.live.params.depth[l][usize::from(i)] != 0 {
                    out[l] = b'1' + l as u8;
                }
            }
        }
        out
    }

    pub fn depth_of(&self, knob: usize, shift: bool) -> Option<i32> {
        match self.slot(knob, shift) {
            Slot::P(i) => Some(i32::from(self.live.params.depth[usize::from(self.lfo_sel)][usize::from(i)])),
            _ => None,
        }
    }

    pub fn name_of(&self, knob: usize, shift: bool) -> [u8; 8] {
        match self.slot(knob, shift) {
            Slot::None => *b"        ",
            Slot::P(i) => *PARAM_NAMES[usize::from(i)],
            Slot::LfoSpeed(_) => *b"SPEED   ",
            Slot::ArpRate => *b"ARP RATE",
            Slot::Gen(i) => *GEN_NAMES[usize::from(i)],
            Slot::Voice(i) => *VOICE_PARAM_NAMES[usize::from(i)],
            Slot::Drum(i) => *DRUM_PARAM_NAMES[usize::from(i)],
            Slot::C(Ch::LfoShape(_)) => *b"SHAPE   ",
            Slot::C(ch) => choice_name(ch),
        }
    }
}

/// Arpeggiatore: trasforma i tasti tenuti in una nota alla volta.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arp {
    counter: u32,
    last: Option<u8>,
    dir: i8,
    rng: u32,
    pub gate: bool,
}

impl Arp {
    pub const fn new() -> Self {
        Arp { counter: 0, last: None, dir: 1, rng: 0x1234_5678, gate: false }
    }

    /// Chiamato ad ogni blocco. Ritorna la maschera con al piu' un tasto attivo.
    pub fn tick(&mut self, held: u32, mode: u8, rate: u16) -> u32 {
        if mode == 0 || held == 0 {
            self.counter = 0;
            self.last = None;
            self.gate = false;
            return held;
        }
        // da 2 a 16 passi/s: periodo in blocchi da 128 frame (~345 blocchi/s)
        let steps_per_s_q8 = 512 + (u32::from(rate) * (16 * 256 - 512)) / 32_767;
        let period = (345 * 256 / steps_per_s_q8).max(2);
        if self.counter == 0 || self.last.map_or(true, |k| held & (1 << k) == 0) && self.counter > period / 2 {
            let next = self.next_key(held, mode);
            self.last = Some(next);
            self.counter = 0;
        }
        self.counter = (self.counter + 1) % period;
        self.gate = self.counter < period * 3 / 4;
        match self.last {
            Some(k) if self.gate => 1 << k,
            _ => 0,
        }
    }

    fn next_key(&mut self, held: u32, mode: u8) -> u8 {
        let n = held.count_ones();
        let pick = |idx: u32| -> u8 {
            let mut m = held;
            for _ in 0..idx {
                m &= m - 1;
            }
            m.trailing_zeros() as u8
        };
        let cur = self.last.map_or(0, |k| (held & ((1u32 << k) - 1)).count_ones() + u32::from(held & (1 << k) != 0));
        match mode {
            1 => pick(if self.last.is_none() { 0 } else { cur % n }),
            2 => pick(if self.last.is_none() { n - 1 } else { (cur + n - 2) % n }),
            _ => {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 17;
                self.rng ^= self.rng << 5;
                pick(self.rng % n)
            }
        }
    }
}


pub(super) fn gen_bpm(v: u16) -> u32 {
    40 + (u32::from(v) * 200) / 32_767
}

/// Vista del generatore per il display.
#[derive(Clone, Copy, Debug, Default)]
pub struct GenView {
    pub on: bool,
    pub steps: u8,
    pub pos: u8,
    pub mask: u16,
    pub hit: bool,
    pub steps_b: u8,
    pub pos_b: u8,
    pub mask_b: u16,
}

/// Uscita del generatore per un blocco.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct GenOut {
    pub mask: u32,
    pub keys: [Option<u8>; 2],
    pub vel: [u8; 2],
    pub kick: Option<(i32, i32)>,
}

/// Generatore ritmico a due corsie (polimetro), con ratchet, direzioni, divisioni ed evoluzione.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gen {
    phase: u32,
    step: u8,
    step_b: u8,
    ticks: u32,
    rng: u32,
    pat: u16,
    pat_b: u16,
    fired: u16,
    fired_b: u16,
    mh: i8,
    mr: u8,
    cur: Option<u8>,
    cur_b: Option<u8>,
    walk: i8,
    cycle: u8,
    hit: bool,
    on: bool,
    pend: i8,
    sub: u8,
    n_sub: u8,
    vel: [u8; 2],
}

const PENTA: [u8; 5] = [0, 2, 4, 7, 9];

fn euclid(steps: u8, hits: u8, rot: u8) -> u16 {
    let steps = steps.clamp(1, 16);
    let hits = hits.min(steps);
    let mut m = 0u16;
    for i in 0..steps {
        if u16::from(i) * u16::from(hits) % u16::from(steps) < u16::from(hits) {
            m |= 1 << ((i + rot) % steps);
        }
    }
    m
}

impl Gen {
    pub const fn new() -> Self {
        Gen {
            phase: 0,
            step: 0,
            step_b: 0,
            ticks: 0,
            rng: 0x9E37_79B9,
            pat: 0,
            pat_b: 0,
            fired: 0,
            fired_b: 0,
            mh: 0,
            mr: 0,
            cur: None,
            cur_b: None,
            walk: 0,
            cycle: 0,
            hit: false,
            on: false,
            pend: 1,
            sub: 0,
            n_sub: 1,
            vel: [0; 2],
        }
    }

    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    pub fn view(&self, live: &Live) -> GenView {
        let mask = if live.gen_mode == 0 { self.pat } else { self.fired };
        let mask_b = if live.gen_mode == 0 { self.pat_b } else { self.fired_b };
        GenView {
            on: live.gen_on,
            steps: live.steps,
            pos: self.step,
            mask,
            hit: self.hit,
            steps_b: if live.b_hits > 0 { live.b_steps } else { 0 },
            pos_b: self.step_b,
            mask_b,
        }
    }

    fn pick_key(&mut self, held: u32, mode: u8) -> u8 {
        let n = held.count_ones();
        let nth = |idx: u32| -> u8 {
            let mut m = held;
            for _ in 0..idx {
                m &= m - 1;
            }
            m.trailing_zeros() as u8
        };
        if n == 0 {
            return 7;
        }
        match mode {
            0 => {
                self.cycle = self.cycle.wrapping_add(1);
                nth(u32::from(self.cycle) % n)
            }
            1 => nth(self.rand() % n),
            _ => {
                let base = i32::from(nth(0));
                let r = self.rand();
                self.walk = (i32::from(self.walk) + [-2, -1, -1, 0, 1, 1, 2][(r % 7) as usize]).clamp(-5, 9) as i8;
                let w = i32::from(self.walk);
                let key = base + 12 * w.div_euclid(5) + i32::from(PENTA[w.rem_euclid(5) as usize]);
                key.clamp(0, KEYS as i32 - 1) as u8
            }
        }
    }

    fn next_step(&mut self, steps: u8, dir: u8) -> bool {
        // ritorna true a fine "battuta"
        self.ticks += 1;
        let before = self.step;
        self.step = match dir {
            0 => (self.step + 1) % steps,
            1 => (self.step + steps - 1) % steps,
            2 => {
                if steps <= 1 {
                    0
                } else {
                    let n = i16::from(self.step) + i16::from(self.pend);
                    if n < 0 || n >= i16::from(steps) {
                        self.pend = -self.pend;
                        (i16::from(self.step) + i16::from(self.pend)) as u8
                    } else {
                        n as u8
                    }
                }
            }
            _ => (self.rand() % u32::from(steps)) as u8,
        };
        let _ = before;
        self.ticks % u32::from(steps) == 0
    }

    /// Una chiamata per blocco.
    pub fn tick(&mut self, held: u32, live: &Live) -> GenOut {
        let mut out = GenOut::default();
        if !live.gen_on {
            if self.on {
                *self = Gen::new();
            }
            out.mask = held;
            return out;
        }
        self.on = true;
        let steps = live.steps.clamp(1, 16);
        let bpm = gen_bpm(live.gen_v[0]);
        let div = [128u32, 256, 384, 512][usize::from(live.div % 4)];
        let mut inc = bpm * 12_683 / 1_000 * div / 256;
        let sw = u32::from(live.gen_v[3]) * 10_000 / 32_767;
        inc = if self.step % 2 == 0 { inc * 32_768 / (32_768 + sw) } else { inc * 32_768 / (32_768 - sw) };
        self.phase += inc;
        self.hit = false;
        let mut new_step = false;
        if self.phase >= 65_536 {
            self.phase -= 65_536;
            new_step = true;
            let bar_end = self.next_step(steps, live.dir);
            let bsteps = live.b_steps.clamp(1, 16);
            self.step_b = (self.step_b + 1) % bsteps;
            if bar_end {
                let ev = u32::from(live.gen_v[4]);
                if ev > 0 && self.rand() % 32_768 < ev {
                    self.mh = (self.rand() % 5) as i8 - 2;
                    self.mr = (self.rand() % u32::from(steps)) as u8;
                } else if ev == 0 {
                    self.mh = 0;
                    self.mr = 0;
                }
                self.fired = 0;
                self.fired_b = 0;
            }
            let hits = (i16::from(live.hits) + i16::from(self.mh)).clamp(0, i16::from(steps)) as u8;
            self.pat = euclid(steps, hits, (live.rot + self.mr) % steps);
            self.pat_b = euclid(bsteps, live.b_hits, live.b_rot % bsteps);
            let prob = u32::from(live.gen_v[1]);
            let fire = |s: &mut Self, on_pat: bool| -> bool {
                let roll = s.rand() % 32_768 < prob;
                match live.gen_mode {
                    0 => on_pat,
                    1 => roll,
                    _ => on_pat && roll,
                }
            };
            let fa = fire(self, self.pat & (1 << self.step) != 0);
            let fb = live.b_hits > 0 && fire(self, self.pat_b & (1 << self.step_b) != 0);
            self.n_sub = if live.ratchet > 1 && self.rand() % 32_768 < u32::from(live.gen_v[8]) { live.ratchet } else { 1 };
            self.sub = 255;
            let accent = if self.step % 4 == 0 { u32::from(live.gen_v[7]) * 40 / 32_767 } else { 0 };
            self.cur = if fa {
                self.fired |= 1 << self.step;
                Some(self.pick_key(held, live.gen_note))
            } else {
                None
            };
            self.cur_b = if fb {
                self.fired_b |= 1 << self.step_b;
                let k = self.pick_key(held, live.gen_note);
                let k2 = i32::from(k) + [0, 12, 7, -12][usize::from(live.b_note % 4)];
                Some(if (0..KEYS as i32).contains(&k2) { k2 as u8 } else { k })
            } else {
                None
            };
            self.vel[0] = (62 + accent + self.rand() % 28).min(127) as u8;
            self.vel[1] = (50 + self.rand() % 30).min(127) as u8;
            if fa || fb {
                self.hit = true;
                let jp = i32::from(live.gen_v[5]);
                let jc = i32::from(live.gen_v[6]);
                let r = (self.rand() % 65_536) as i32 - 32_768;
                let kp = (r * jp >> 15) * 8_000 >> 15;
                let kc = if self.step % 4 == 0 { jc * 12_000 >> 15 } else { jc * 4_000 >> 15 };
                out.kick = Some((kp, kc));
            }
        }
        let _ = new_step;
        // ratchet: sotto-colpi dentro lo step
        let n = u32::from(self.n_sub.max(1));
        let subpos = (self.phase * n) >> 16;
        let frac = (self.phase * n) & 0xFFFF;
        if subpos as u8 != self.sub {
            self.sub = subpos as u8;
            if self.cur.is_some() || self.cur_b.is_some() {
                self.hit = true;
            }
        }
        let gate = 6_500 + u32::from(live.gen_v[2]) * 56_000 / 32_767;
        let open = frac < gate || self.hit;
        if open {
            if let Some(k) = self.cur {
                out.mask |= 1 << k;
                out.keys[0] = Some(k);
                out.vel[0] = self.vel[0];
            }
            if let Some(k) = self.cur_b {
                out.mask |= 1 << k;
                out.keys[1] = Some(k);
                out.vel[1] = self.vel[1];
            }
        }
        out
    }
}

/// Pattern come stringa: 'x' = colpo. Valutata a compile time.
const fn pat(s: &[u8; 16]) -> u16 {
    let mut m = 0u16;
    let mut i = 0;
    while i < 16 {
        if s[i] == b'x' {
            m |= 1 << i;
        }
        i += 1;
    }
    m
}

/// Ogni kit: cassa, rullante, clap, hat chiusa, hat aperta, perc.
const KITS: [[u16; DRUM_VOICES]; 12] = [
    [pat(b"x...x...x...x..."), pat(b"................"), pat(b"....x.......x..."), pat(b"x.x.x.x.x.x.x.x."), pat(b"..x...x...x...x."), pat(b"...x......x.....")],
    [pat(b"x...x...x...x..."), pat(b"................"), pat(b"............x..."), pat(b"x.x.x.x.x.x.x.x."), pat(b"..x...x...x...x."), pat(b"..x..x..x..x..x.")],
    [pat(b"x.......x.....x."), pat(b"........x......."), pat(b"............x..."), pat(b"..x...x...x...x."), pat(b"......x.......x."), pat(b"...x.......x....")],
    [pat(b"x..x..x.....x..."), pat(b"....x.......x..x"), pat(b"....x.......x..."), pat(b"x.xxx.xxx.xxx.xx"), pat(b"......x.......x."), pat(b".x.....x..x.....")],
    [pat(b"x......x..x....."), pat(b"........x......."), pat(b"........x......."), pat(b"xxx.x.x.xxxx.x.x"), pat(b"......x........."), pat(b"...............x")],
    [pat(b"x.x.......xx...."), pat(b"....x..x.x..x..x"), pat(b"................"), pat(b"x.x.x.x.x.x.x.x."), pat(b"..............x."), pat(b"................")],
    [pat(b"x..x..x...x..x.."), pat(b"....x.......x..."), pat(b"....x.......x..."), pat(b"x.x.x.x.x.x.x.x."), pat(b"..x...x...x...x."), pat(b"..x.x..x..x.x...")],
    [pat(b"x...x.......x..."), pat(b"............x..."), pat(b"....x..........."), pat(b"..x...x...x...x."), pat(b"................"), pat(b"x..x....x..x...x")],
    [pat(b"x.....x...x....."), pat(b"................"), pat(b"................"), pat(b"................"), pat(b"................"), pat(b"................")],
    // CLICK A: impulsi radi e click irregolari
    [pat(b"x..x....x.x....."), pat(b"................"), pat(b"....x.......x..x"), pat(b"..x...x.x...x.x."), pat(b"................"), pat(b"......x.........")],
    // CLICK B: fitto, tick continui e zap
    [pat(b"x.......x......."), pat(b"....x..x....x..."), pat(b"x.xx.x.xx..x.xx."), pat(b"xxxxxxxxxxxxxxxx"), pat(b"...x.......x...."), pat(b"..x..x.x...x.x..")],
    // PULSE: polso regolare di impulsi gravi con ping
    [pat(b"x.x.x.x.x.x.x.x."), pat(b"................"), pat(b"................"), pat(b"...x...x...x...x"), pat(b"................"), pat(b"........x.......")],
];
pub(super) fn kit_mask(kit: u8, voice: usize) -> u16 {
    KITS[usize::from(kit) % KITS.len()][voice % DRUM_VOICES]
}

/// Vista della batteria per il display.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrumView {
    pub on: bool,
    pub step: u8,
    pub kit: u8,
    /// voci che hanno appena colpito (bit per voce)
    pub hit: u8,
    pub perf: u32,
}

/// Sequencer a 16 step della batteria, sul tempo del generatore.
#[derive(Clone, Copy, Debug)]
pub(super) struct DrumSeq {
    phase: u32,
    step: u8,
    bar: u8,
    rng: u32,
    on: bool,
    half_done: bool,
    filling: bool,
    pub hit: u8,
}

impl DrumSeq {
    pub const fn new() -> Self {
        DrumSeq { phase: 0, step: 15, bar: 255, rng: 0xA5A5_1234, on: false, half_done: true, filling: false, hit: 0 }
    }

    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Una chiamata per blocco: velocita' per voce (0 = nessun colpo).
    pub fn tick(&mut self, live: &Live, perf: u32) -> [u8; DRUM_VOICES] {
        const BASE: [u32; DRUM_VOICES] = [112, 100, 96, 78, 82, 86];
        let mut out = [0u8; DRUM_VOICES];
        if !live.drum_on {
            if self.on {
                let rng = self.rng;
                *self = DrumSeq::new();
                self.rng = rng;
            }
            return out;
        }
        if !self.on {
            self.on = true;
            self.phase = 65_535;
        }
        let bpm = gen_bpm(live.gen_v[0]);
        let mut inc = bpm * 12_683 / 1_000;
        let sw = u32::from(live.gen_v[3]) * 10_000 / 32_767;
        inc = if self.step % 2 == 0 { inc * 32_768 / (32_768 + sw) } else { inc * 32_768 / (32_768 - sw) };
        self.phase += inc;
        let cut = perf & pf::DRCUT != 0;
        let roll = perf & pf::ROLL != 0;
        let mut ev = false;
        let mut sub = false;
        if self.phase >= 65_536 {
            self.phase -= 65_536;
            self.step = (self.step + 1) % 16;
            self.half_done = false;
            if self.step == 0 {
                self.bar = self.bar.wrapping_add(1);
                self.filling = self.bar % 4 == 3 && self.rand() % 32_768 < u32::from(live.drum_v[4]);
            }
            ev = true;
        } else if self.phase >= 32_768 && !self.half_done {
            self.half_done = true;
            sub = true;
        }
        self.hit = 0;
        if !(ev || (sub && roll)) {
            return out;
        }
        let step = self.step;
        let kit = &KITS[usize::from(live.drum_kit) % KITS.len()];
        let density = u32::from(live.drum_v[3]);
        // probabilita' dei colpi fantasma per voce (su 32768)
        let ghost = [density * 12 / 100, density * 10 / 100, 0, density * 6 / 10, density * 2 / 10, density * 35 / 100];
        if ev {
            for v in 0..DRUM_VOICES {
                let scheduled = kit[v] & (1 << step) != 0;
                let mut fire = scheduled;
                let mut vel = BASE[v];
                if !scheduled && ghost[v] > 0 && self.rand() % 32_768 < ghost[v] {
                    fire = true;
                    vel = vel * 6 / 10;
                }
                if fire {
                    if step % 4 == 0 {
                        vel += 8;
                    }
                    vel += self.rand() % 14;
                    out[v] = vel.min(127) as u8;
                }
            }
        }
        // rullata (pad ROLL) e fill (ultimo quarto dell'ultima battuta, o pad FILL)
        let filling = (self.filling && step >= 8) || perf & pf::FILL != 0;
        if filling && ev {
            out[1] = out[1].max((64 + u32::from(step) * 4).min(127) as u8);
            out[3] = out[3].max(70);
        }
        if roll {
            let ramp = (84 + u32::from(step) * 2 + if sub { 8 } else { 0 }).min(127) as u8;
            out[1] = out[1].max(ramp);
            if sub {
                out[3] = out[3].max(66);
            }
        }
        if cut {
            out = [0; DRUM_VOICES];
        }
        for v in 0..DRUM_VOICES {
            if out[v] > 0 {
                self.hit |= 1 << v;
            }
        }
        out
    }
}

/// Audio: applica tasti e parametri al motore. Chiamato una volta per blocco.
#[derive(Clone, Copy, Debug)]
pub(super) struct Glue {
    prev_held: u32,
    playing: [u8; KEYS],
    revision: u32,
    kind: Option<SourceKind>,
    prev_play: bool,
    play_note: u8,
    arp: Arp,
    rhythm: Gen,
    drums: DrumSeq,
    latched: u32,
    prev_pad: u32,
    perf: u32,
    speech_rev: (u32, u8),
}

impl Default for Glue {
    fn default() -> Self {
        Glue { prev_held: 0, playing: [0; KEYS], revision: 0, kind: None, prev_play: false, play_note: PLAY_NOTE, arp: Arp::new(), rhythm: Gen::new(), drums: DrumSeq::new(), latched: 0, prev_pad: 0, perf: 0, speech_rev: (u32::MAX, 0) }
    }
}

impl Glue {
    pub fn gen_view(&self, live: &Live) -> GenView {
        self.rhythm.view(live)
    }

    pub fn drum_view(&self, live: &Live, hit: u8) -> DrumView {
        DrumView { on: live.drum_on, step: self.drums.step, kit: live.drum_kit, hit: hit | self.drums.hit, perf: self.perf }
    }

    pub fn apply(&mut self, engine: &mut Engine, held: u32, velocity: &[u8; KEYS], live: &Live, pressure: u8) {
        if self.revision != live.revision {
            self.revision = live.revision;
            if self.kind != Some(live.kind) {
                self.kind = Some(live.kind);
                engine.load_source(live.kind);
            }
            engine.set_params(&live.params);
        }
        engine.set_pressure(i32::from(pressure) * 258);
        // pad LAUNCH: sulla pagina LAUNCH i tasti non suonano note ma lanciano effetti
        let pad_bits = held & ((1u32 << pf::COUNT) - 1);
        let mut held = held;
        if live.pad_mode {
            if live.latch {
                self.latched ^= pad_bits & !self.prev_pad;
            }
            self.prev_pad = pad_bits;
            held = 0;
        } else {
            self.prev_pad = 0;
        }
        if !live.latch {
            self.latched = 0;
        }
        let perf = self.latched | if live.pad_mode { pad_bits } else { 0 };
        self.perf = perf;
        engine.set_perf(perf);
        engine.set_tempo(gen_bpm(live.gen_v[0]));
        let d = &live.drum_v;
        engine.set_drum_cfg(&DrumCfg {
            level: d[0],
            tune: d[1],
            decay: d[2],
            mix: [d[8], d[9], d[10], d[11], d[12], d[13]],
            drive: d[7],
            duck: d[6],
            rev: d[5],
            sound: live.drum_sound,
            route: live.drum_route,
        });
        let dv = self.drums.tick(live, perf);
        for (v, vel) in dv.iter().enumerate() {
            if *vel > 0 {
                engine.drum_trigger(v, *vel);
            }
        }
        if self.speech_rev.0 == u32::MAX {
            engine.set_speech_text(&live.text[..usize::from(live.text_len)]);
            self.speech_rev.1 = live.text_rev;
            self.speech_rev.0 = live.revision.wrapping_sub(1);
        }
        let mut velocity = *velocity;
        let base_held = held;
        let held = if live.gen_on {
            let o = self.rhythm.tick(held, live);
            for l in 0..2 {
                if let Some(k) = o.keys[l] {
                    velocity[usize::from(k)] = o.vel[l].max(1);
                }
            }
            if let Some((kp, kc)) = o.kick {
                engine.kick(kp, kc);
            }
            o.mask
        } else {
            let _ = self.rhythm.tick(held, live);
            self.arp.tick(held, live.arp_mode, live.arp_rate)
        };
        // voce parlante: configurazione e testo
        if self.speech_rev != (live.revision, live.text_rev) {
            if self.speech_rev.1 != live.text_rev {
                engine.set_speech_text(&live.text[..usize::from(live.text_len)]);
            }
            self.speech_rev = (live.revision, live.text_rev);
            engine.set_speech_cfg(&SpeechCfg {
                on: live.v_on,
                trig: live.v_trig,
                voice: live.v_voice,
                level: live.v_v[0],
                speed: live.v_v[1],
                pitch: live.v_v[2],
                formant: live.v_v[3],
                speech_only: live.v_only && live.v_on && live.v_route != 1,
                lang: live.v_lang,
                route: live.v_route,
            });
        }
        if live.v_on && live.v_trig == 0 {
            let low = if base_held != 0 { base_held.trailing_zeros() as i32 } else { 7 };
            engine.speech_pitch((FIRST_NOTE + low + 12 * i32::from(live.octave) - 12).clamp(0, 127) as u8);
        }
        let changed = held ^ self.prev_held;
        if changed != 0 {
            for i in 0..KEYS {
                let bit = 1u32 << i;
                if changed & bit == 0 {
                    continue;
                }
                if held & bit != 0 {
                    let note = (FIRST_NOTE + i as i32 + 12 * i32::from(live.octave)).clamp(0, 127) as u8;
                    self.playing[i] = note;
                    engine.note_on(note, velocity[i].max(1));
                    engine.speech_trigger((i32::from(note) - 12).clamp(0, 127) as u8);
                } else {
                    engine.note_off(self.playing[i]);
                }
            }
            self.prev_held = held;
        }
        if live.play != self.prev_play {
            self.prev_play = live.play;
            if live.play {
                self.play_note = (i32::from(PLAY_NOTE) + 12 * i32::from(live.octave)).clamp(0, 127) as u8;
                engine.note_on(self.play_note, 100);
            } else {
                engine.note_off(self.play_note);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knobs_clamp_and_report_percent() {
        let mut ui = Ui::default();
        let r0 = ui.live.revision;
        ui.turn_knobs([100, 0, 0, 0], false, false);
        assert_eq!(ui.knob_percent(0, false), Some(100));
        ui.turn_knobs([-100, 0, 0, 0], false, false);
        assert_eq!(ui.knob_percent(0, false), Some(0));
        assert!(ui.live.revision != r0);
        ui.set_page(3);
        assert_eq!(ui.knob_percent(2, false), Some(((u32::from(ui.live.params.v[p::DIFFUSE]) * 100 + 16_383) / 32_767) as u8));
        let r = ui.live.revision;
        ui.turn_knobs([0, 0, 0, 5], false, false);
        assert_eq!(ui.live.revision, r, "manopola vuota non cambia nulla");
    }

    #[test]
    fn shift_layer_and_assign() {
        let mut ui = Ui::default();
        ui.turn_knobs([0, 0, 0, 0], true, false);
        let before = ui.live.params.v[p::CLOUD];
        ui.turn_knobs([3, 0, 0, 0], true, false);
        assert!(ui.live.params.v[p::CLOUD] > before);
        ui.set_page(PAGE_LFO + 1);
        assert_eq!(ui.lfo_sel, 1);
        ui.set_page(0);
        ui.turn_knobs([0, 0, 4, 0], false, true);
        assert!(ui.live.params.depth[1][p::POSITION] > 0);
        assert_eq!(ui.lfo_marks(2, false), [b'-', b'2', b'-']);
    }

    #[test]
    fn pages_presets_and_buttons() {
        let mut ui = Ui::default();
        let bank = Bank::new();
        ui.turn_page(-1);
        assert_eq!(ui.page, PAGES - 1);
        ui.set_page(0);
        ui.button_fx();
        assert_eq!(ui.page, PAGE_FILTER);
        for _ in 0..4 {
            ui.button_fx();
        }
        assert_eq!(ui.page, PAGE_MOD);
        ui.button_fx();
        assert_eq!(ui.page, PAGE_FILTER);
        ui.button_lfo();
        ui.button_lfo();
        assert_eq!(ui.page, PAGE_LFO + 1);
        ui.turn_preset(-1, &bank);
        assert_eq!(ui.preset, PRESETS - 1);
        for _ in 0..PRESETS {
            ui.turn_preset(1, &bank);
        }
        assert_eq!(ui.preset, PRESETS - 1);
        ui.shift_octave(-9);
        assert_eq!(ui.live.octave, OCT_MIN);
    }

    #[test]
    fn save_roundtrip() {
        let mut ui = Ui::default();
        let mut bank = Bank::new();
        ui.turn_knobs([20, 0, 0, 0], false, false);
        let size = ui.live.params.v[p::SIZE];
        ui.save(&mut bank);
        assert_eq!(ui.preset, FACTORY);
        ui.load_preset(0, &bank);
        assert_ne!(ui.live.params.v[p::SIZE], size);
        ui.load_preset(FACTORY, &bank);
        assert_eq!(ui.live.params.v[p::SIZE], size);
        ui.save(&mut bank);
        assert_eq!(ui.preset, FACTORY, "su preset utente sovrascrive lo stesso slot");
    }

    #[test]
    fn every_choice_wraps_and_has_text() {
        for page in 0..PAGES {
            for shift in [false, true] {
                for k in 0..4 {
                    let mut ui = Ui::default();
                    ui.set_page(page);
                    if let Slot::C(ch) = ui.slot(k, shift) {
                        let n = choice_count(ch);
                        for _ in 0..n {
                            let _ = ui.choice_text(ch);
                            ui.turn_knobs(
                                {
                                    let mut d = [0i8; 4];
                                    d[k] = 1;
                                    d
                                },
                                shift,
                                false,
                            );
                        }
                        assert!(ui.choice_value(ch) < n);
                    }
                }
            }
        }
    }

    #[test]
    fn every_preset_makes_bounded_sound() {
        for pi in 0..FACTORY {
            let mut ui = Ui::default();
            ui.load_preset(pi, &Bank::new());
            let mut engine = Box::new(Engine::new(7));
            let mut glue = Glue::default();
            let mut vel = [0u8; KEYS];
            vel[7] = 100;
            vel[12] = 100;
            glue.apply(&mut engine, (1 << 7) | (1 << 12), &vel, &ui.live, 0);
            let mut peak = 0;
            let mut block = [[0i32; 2]; 128];
            for _ in 0..400 {
                engine.render(&mut block);
                peak = peak.max(block.iter().map(|f| f[0].abs().max(f[1].abs())).max().unwrap());
            }
            assert!(peak > 20_000, "preset {pi} troppo debole: {peak}");
            assert!(peak <= granular_core::Q23_MAX, "preset {pi} clippa");
        }
    }

    #[test]
    fn key_release_uses_the_note_that_started() {
        let mut ui = Ui::default();
        let mut engine = Box::new(Engine::new(1));
        let mut glue = Glue::default();
        let vel = [90u8; KEYS];
        glue.apply(&mut engine, 1, &vel, &ui.live, 0);
        ui.shift_octave(1);
        ui.live.revision += 1;
        glue.apply(&mut engine, 0, &vel, &ui.live, 0);
        let mut block = [[0i32; 2]; 128];
        for _ in 0..3000 {
            engine.render(&mut block);
        }
        assert_eq!(engine.active_voices(), 0);
    }

    #[test]
    fn arp_steps_through_held_keys() {
        let mut arp = Arp::new();
        let held = (1 << 2) | (1 << 5) | (1 << 9);
        let mut seen = [false; 3];
        for _ in 0..2000 {
            let m = arp.tick(held, 1, 32_767);
            assert!(m.count_ones() <= 1);
            for (i, k) in [2u32, 5, 9].into_iter().enumerate() {
                if m == 1 << k {
                    seen[i] = true;
                }
            }
        }
        assert_eq!(seen, [true; 3]);
        assert_eq!(arp.tick(0, 1, 100), 0);
        assert_eq!(arp.tick(held, 0, 100), held, "arp spento lascia passare i tasti");
    }

    #[test]
    fn play_latch_holds_a_voice() {
        let mut ui = Ui::default();
        let mut engine = Box::new(Engine::new(1));
        let mut glue = Glue::default();
        let vel = [90u8; KEYS];
        ui.toggle_play();
        glue.apply(&mut engine, 0, &vel, &ui.live, 0);
        assert_eq!(engine.active_voices(), 1);
        ui.toggle_play();
        glue.apply(&mut engine, 0, &vel, &ui.live, 0);
        let mut block = [[0i32; 2]; 128];
        for _ in 0..3000 {
            engine.render(&mut block);
        }
        assert_eq!(engine.active_voices(), 0);
    }
}

#[cfg(test)]
mod gen_tests {
    use super::*;

    fn run(live: &Live, held: u32, blocks: u32) -> (u32, u32) {
        let mut g = Gen::new();
        let mut hits = 0;
        let mut starts = 0;
        let mut prev = 0;
        for _ in 0..blocks {
            let m = g.tick(held, live).mask;
            if m != 0 && prev == 0 {
                starts += 1;
            }
            prev = m;
            if g.hit {
                hits += 1;
            }
        }
        (hits, starts)
    }

    #[test]
    fn euclid_has_requested_hits() {
        for steps in 1..=16u8 {
            for hits in 0..=steps {
                for rot in 0..steps {
                    assert_eq!(euclid(steps, hits, rot).count_ones(), u32::from(hits));
                }
            }
        }
        assert_eq!(euclid(8, 3, 0).count_ones(), 3);
    }

    #[test]
    fn tempo_and_hit_count_match() {
        let mut ui = Ui::default();
        ui.live.gen_on = true;
        ui.live.steps = 16;
        ui.live.hits = 4;
        ui.live.gen_v = [32_767, 32_767, 16_000, 0, 0, 0, 0, 0, 0]; // 240 BPM
        ui.live.div = 1;
        ui.live.b_hits = 0;
        ui.live.dir = 0;
        // 240 BPM = 16 sedicesimi al secondo = una battuta da 16 step/s; 345 blocchi/s * 4 s = 1380
        let (hits, starts) = run(&ui.live, 1 << 3, 1380);
        // 4 secondi = 4 battute * 4 colpi
        assert!((15..=17).contains(&hits), "colpi {hits}");
        assert!(starts >= 15, "note {starts}");
    }

    #[test]
    fn plays_fallback_key_without_held() {
        let mut ui = Ui::default();
        ui.live.gen_on = true;
        let mut g = Gen::new();
        let mut seen = false;
        for _ in 0..800 {
            let o = g.tick(0, &ui.live);
            let (m, v) = (o.mask, o.vel[0]);
            if m == 1 << 7 {
                assert!(v > 0);
                seen = true;
            }
        }
        assert!(seen);
    }

    #[test]
    fn prob_zero_is_silent_and_modes_stay_in_range() {
        let mut ui = Ui::default();
        ui.live.gen_on = true;
        ui.live.gen_mode = 1;
        ui.live.gen_v[1] = 0;
        assert_eq!(run(&ui.live, 0b1111, 2000).0, 0);
        for mode in 0..3 {
            for note in 0..3 {
                ui.live.gen_mode = mode;
                ui.live.dir = (note + mode) % 4;
                ui.live.ratchet = 1 + (mode + note) % 4;
                ui.live.gen_note = note;
                ui.live.gen_v = [20_000, 20_000, 20_000, 20_000, 32_767, 20_000, 20_000, 20_000, 20_000];
                let mut g = Gen::new();
                for _ in 0..4000 {
                    let m = g.tick(0b1_0010_1001, &ui.live).mask;
                    assert!(m.count_ones() <= 2 && m < 1 << KEYS);
                }
            }
        }
    }

    #[test]
    fn button_arp_opens_page_then_toggles() {
        let mut ui = Ui::default();
        ui.button_arp(false);
        assert_eq!(ui.page, PAGE_RHYTHM);
        assert!(!ui.live.gen_on, "ARP apre solo la pagina");
        ui.button_arp(true);
        assert!(ui.live.arm_gen && !ui.live.gen_on);
        ui.button_start();
        assert!(ui.live.gen_on);
        ui.button_arp(true);
        assert!(!ui.live.arm_gen && !ui.live.gen_on, "con EDIT si disattiva anche in marcia");
    }
}

#[cfg(test)]
mod rich_tests {
    use super::*;

    fn count_starts(live: &Live, held: u32, blocks: u32) -> (u32, u32) {
        let mut g = Gen::new();
        let (mut a, mut b) = (0, 0);
        let (mut pa, mut pb) = (false, false);
        for _ in 0..blocks {
            let o = g.tick(held, live);
            let (ka, kb) = (o.keys[0].is_some(), o.keys[1].is_some());
            if ka && !pa {
                a += 1;
            }
            if kb && !pb {
                b += 1;
            }
            pa = ka;
            pb = kb;
        }
        (a, b)
    }

    fn base() -> Ui {
        let mut ui = Ui::default();
        ui.live.gen_on = true;
        ui.live.gen_v = [32_767, 32_767, 10_000, 0, 0, 0, 0, 0, 0];
        ui.live.div = 1;
        ui.live.dir = 0;
        ui.live.ratchet = 1;
        ui.live.gen_mode = 0;
        ui
    }

    #[test]
    fn lane_b_plays_polymeter() {
        let mut ui = base();
        ui.live.steps = 16;
        ui.live.hits = 4;
        ui.live.b_steps = 12;
        ui.live.b_hits = 3;
        let (a, b) = count_starts(&ui.live, 1 << 5, 1380); // 4 s a 240 BPM
        assert!((15..=17).contains(&a), "A {a}");
        assert!((15..=17).contains(&b), "B {b}"); // 3 colpi ogni 12 step su 64 step
        ui.live.b_hits = 0;
        assert_eq!(count_starts(&ui.live, 1 << 5, 1380).1, 0);
    }

    #[test]
    fn ratchet_multiplies_hits() {
        let mut ui = base();
        ui.live.steps = 8;
        ui.live.hits = 8;
        ui.live.b_hits = 0;
        ui.live.gen_v[2] = 12_000;
        let (plain, _) = count_starts(&ui.live, 1 << 5, 1380);
        ui.live.ratchet = 3;
        ui.live.gen_v[8] = 32_767;
        let (rat, _) = count_starts(&ui.live, 1 << 5, 1380);
        assert!(rat as f32 > plain as f32 * 2.0, "{plain} -> {rat}");
    }

    #[test]
    fn division_changes_speed_and_direction_visits_steps() {
        let mut ui = base();
        ui.live.steps = 16;
        ui.live.hits = 16;
        ui.live.b_hits = 0;
        ui.live.div = 0;
        let (slow, _) = count_starts(&ui.live, 1 << 5, 1380);
        ui.live.div = 3;
        let (fast, _) = count_starts(&ui.live, 1 << 5, 1380);
        assert!(fast > slow * 3, "{slow} {fast}");
        for dir in 0..4 {
            ui.live.dir = dir;
            let mut g = Gen::new();
            let mut seen = [false; 16];
            for _ in 0..3000 {
                let _ = g.tick(1 << 5, &ui.live);
                seen[usize::from(g.view(&ui.live).pos)] = true;
            }
            assert!(seen.iter().all(|s| *s), "direzione {dir} non visita tutti gli step");
        }
    }

    #[test]
    fn styles_apply_and_kick_is_produced() {
        let mut ui = Ui::default();
        ui.set_page(PAGE_RHYTHM + 1);
        let before = ui.live.steps;
        for _ in 0..3 {
            ui.turn_knobs([1, 0, 0, 0], true, false); // STYLE
        }
        assert_eq!(ui.live.style, 3);
        assert_eq!(ui.live.steps, 5);
        assert_ne!(before, 5);
        let mut ui = base();
        ui.live.gen_v[5] = 32_767;
        ui.live.gen_v[6] = 32_767;
        let mut g = Gen::new();
        let mut kicks = 0;
        for _ in 0..800 {
            if g.tick(1 << 3, &ui.live).kick.is_some() {
                kicks += 1;
            }
        }
        assert!(kicks > 3);
    }

    #[test]
    fn text_editing_and_voice_buttons() {
        let mut ui = Ui::default();
        ui.button_voice(false);
        assert_eq!(ui.page, PAGE_VOICE);
        assert!(!ui.live.v_on);
        ui.button_voice(false);
        assert_eq!(ui.page, PAGE_TEXT);
        let rev = ui.live.text_rev;
        // cursore 1, carattere 'Z'
        ui.turn_knobs([1, 0, 0, 0], false, false);
        assert_eq!(ui.cursor, 1);
        for _ in 0..38 {
            if ui.live.text[1] == b'Z' {
                break;
            }
            ui.turn_knobs([0, 1, 0, 0], false, false);
        }
        assert_ne!(ui.live.text_rev, rev);
        assert_eq!(ui.live.text[1], b'Z');
        // inserisci e cancella
        let len = ui.live.text_len;
        ui.turn_knobs([0, 0, 0, 0], true, false);
        ui.set_page(PAGE_TEXT);
        ui.turn_knobs([1, 0, 0, 0], true, false); // INS
        assert_eq!(ui.live.text_len, len + 1);
        assert_eq!(ui.live.text[2], b'Z');
        ui.turn_knobs([-1, 0, 0, 0], true, false); // DEL
        assert_eq!(ui.live.text_len, len);
        assert_eq!(ui.live.text[1], b'Z');
        // frase preset
        ui.turn_knobs([0, 0, 0, 1], false, false);
        assert_eq!(ui.phrase, 9);
        assert_eq!(&ui.live.text[..9], b"THE MACHI");
        ui.button_voice(true);
        assert!(!ui.live.v_on);
    }

    #[test]
    fn voice_speaks_through_the_engine_and_keys_advance_syllables() {
        let mut ui = Ui::default();
        ui.live.v_on = true;
        ui.live.v_only = true;
        ui.live.v_trig = 0;
        ui.live.v_v[1] = 24_000;
        ui.live.revision += 1;
        let mut engine = Box::new(Engine::new(3));
        let mut glue = Glue::default();
        let vel = [100u8; KEYS];
        glue.apply(&mut engine, 0, &vel, &ui.live, 0);
        let mut block = [[0i32; 2]; 128];
        let mut peak = 0;
        for _ in 0..300 {
            engine.render(&mut block);
            peak = peak.max(block.iter().map(|f| f[0].abs()).max().unwrap());
        }
        assert!(peak > 100_000, "voce LOOP muta: {peak}");
        // modo sillaba: silenzio finche' non si preme un tasto
        ui.live.v_trig = 1;
        ui.live.revision += 1;
        glue.apply(&mut engine, 0, &vel, &ui.live, 0);
        for _ in 0..600 {
            engine.render(&mut block);
        }
        // il riverbero ha coda: aspetta
        for _ in 0..600 {
            engine.render(&mut block);
        }
        let quiet = block.iter().map(|f| f[0].abs()).max().unwrap();
        glue.apply(&mut engine, 1 << 4, &vel, &ui.live, 0);
        let mut loud = 0;
        for _ in 0..100 {
            engine.render(&mut block);
            loud = loud.max(block.iter().map(|f| f[0].abs()).max().unwrap());
        }
        assert!(loud > quiet * 5 + 50_000, "quiet {quiet} loud {loud}");
    }

    #[test]
    fn launch_pads_drums_and_voice_options() {
        let mut ui = Ui::default();
        ui.button_glo();
        assert_eq!(ui.page, 9);
        ui.button_glo();
        assert_eq!(ui.page, PAGE_LAUNCH);
        assert!(ui.live.pad_mode);
        ui.button_glo();
        assert!(!ui.live.pad_mode);
        // START avvia solo cio' che e' abilitato (all'inizio: la batteria), STOP ferma tutto
        assert!(!ui.running());
        ui.button_start();
        assert!(ui.live.drum_on && !ui.live.gen_on && !ui.live.v_on && ui.running());
        ui.button_start();
        assert!(!ui.running());
        ui.button_arp(true);
        ui.button_voice(true);
        ui.button_start();
        assert!(ui.live.drum_on && ui.live.gen_on && ui.live.v_on);
        ui.button_start();
        assert!(!ui.live.drum_on && !ui.live.gen_on && !ui.live.v_on);
        let p0 = ui.page;
        ui.button_run_pages();
        assert_ne!(ui.page, p0);
        for k in 0..DRUM_KITS.len() {
            for v in 0..6 {
                let _ = kit_mask(k as u8, v);
            }
        }
        assert!(kit_mask(0, 0) != 0);
    }
}
#[cfg(test)]
mod size_probe {
    use super::*;
    #[test]
    fn sizes() {
        eprintln!("SIZES glue={} ui={} live={} bank={} drumseq={}", core::mem::size_of::<Glue>(), core::mem::size_of::<Ui>(), core::mem::size_of::<Live>(), core::mem::size_of::<Bank>(), core::mem::size_of::<DrumSeq>());
    }
}

#[cfg(test)]
mod fuzz_ui {
    use super::*;

    struct R(u32);
    impl R {
        fn n(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0
        }
        fn r(&mut self, m: u32) -> u32 {
            self.n() % m
        }
    }

    #[test]
    fn random_ui_events_do_not_panic() {
        for seed in 1u32..=40 {
            let mut rng = R(seed.wrapping_mul(2_246_822_519) | 1);
            let mut ui = Ui::default();
            let bank = Bank::new();
            let mut glue = Glue::default();
            let mut engine = Box::new(Engine::new(seed));
            let mut held = 0u32;
            let vel = [100u8; KEYS];
            let mut buf = [[0i32; 2]; 128];
            for _ in 0..4000 {
                match rng.r(16) {
                    0 => ui.button_fx(),
                    1 => ui.button_glo(),
                    2 => { if rng.r(2) == 1 { ui.button_run_pages() } else { ui.button_start() } }
                    3 => ui.button_lfo(),
                    4 => ui.turn_kind(rng.r(9) as i8 - 4),
                    5 => ui.toggle_quantize(),
                    6 => ui.toggle_play(),
                    7 => ui.button_arp(rng.r(2) == 1),
                    8 => ui.button_voice(rng.r(2) == 1),
                    9 => ui.toggle_arp(),
                    10 => ui.shift_octave(rng.r(3) as i8 - 1),
                    11 => ui.turn_page(rng.r(5) as i8 - 2),
                    12 => ui.turn_preset(rng.r(5) as i8 - 2, &bank),
                    13 => {
                        if rng.r(3) == 0 {
                            ui.load_preset(rng.r(PRESETS as u32) as u8, &bank);
                        } else {
                            ui.set_page(rng.r(24) as u8);
                        }
                    }
                    14 => {
                        let d = [rng.r(41) as i8 - 20, rng.r(41) as i8 - 20, rng.r(41) as i8 - 20, rng.r(41) as i8 - 20];
                        ui.turn_knobs(d, rng.r(2) == 1, rng.r(8) == 0);
                    }
                    _ => held = rng.n() & ((1u32 << KEYS) - 1),
                }
                glue.apply(&mut engine, held, &vel, &ui.live, rng.r(256) as u8);
                if rng.r(4) == 0 {
                    engine.render(&mut buf);
                }
            }
        }
    }
}

#[cfg(test)]
mod play_probe {
    use super::*;

    /// Come sul dispositivo: preset di default, PLAY, poi tanti blocchi con il carico che sale e scende.
    #[test]
    fn play_default_with_shedding_never_panics() {
        for kit in 0..12u8 {
            for sound in 0..3u8 {
                for route in 0..3u8 {
                    let mut ui = Ui::default();
                    ui.live.drum_kit = kit;
                    ui.live.drum_sound = sound;
                    ui.live.drum_route = route;
                    ui.button_start();
                    let mut engine = Box::new(Engine::new(7));
                    let mut glue = Glue::default();
                    let vel = [100u8; KEYS];
                    let mut block = [[0i32; 2]; 128];
                    for b in 0..3000u32 {
                        engine.set_shed(((b / 37) % 4) as u8);
                        glue.apply(&mut engine, if route > 0 && b % 400 < 200 { 1 << 5 } else { 0 }, &vel, &ui.live, 0);
                        engine.render(&mut block);
                    }
                }
            }
        }
    }
}
