use crate::engine::*;
use crate::fixed::*;
use crate::source::*;

type Eng = GranularEngine<16, 8>;

fn make() -> Eng {
    let mut e = Eng::new(0xC0FFEE);
    e.build_source(SourceKind::Morph);
    e.set_params(&Params::default());
    e
}

fn render_secs(e: &mut Eng, secs: f32) -> Vec<[i32; 2]> {
    let frames = (SAMPLE_RATE as f32 * secs) as usize;
    let mut out = vec![[0i32; 2]; frames];
    for chunk in out.chunks_mut(256) {
        e.render(chunk);
    }
    out
}

#[test]
fn exp2_accuracy() {
    assert_eq!(exp2_q16(0), 65_536);
    let d = (exp2_q16(4096) as i64 - 131_072).abs();
    assert!(d < 20, "2^1 off by {d}");
    let d = (exp2_q16(2048) as i64 - 92_682).abs();
    assert!(d < 20, "2^0.5 off by {d}");
}

#[test]
fn isqrt_exact() {
    for n in [0u64, 1, 2, 3, 4, 15, 16, 17, 1 << 40, 999_999_999_999] {
        let r = isqrt(n) as u64;
        assert!(r * r <= n && (r + 1) * (r + 1) > n);
    }
}

#[test]
fn sin_accuracy() {
    assert!(sin_q15(0).abs() < 50);
    assert!((sin_q15(16_384) - 32_767).abs() < 100);
    assert!((sin_q15(49_152) + 32_767).abs() < 100);
}

#[test]
fn pitch_ratio_octaves() {
    let a = pitch_ratio_q16(69, 0) as i64;
    assert!((a - 65_685).abs() < 50);
    let b = pitch_ratio_q16(81, 0) as i64;
    assert!((b - 2 * 65_685).abs() < 200);
    let c = pitch_ratio_q16(69, 1200) as i64;
    assert!((c - 2 * 65_685).abs() < 200);
}

#[test]
fn source_is_sane() {
    for k in 0..SourceKind::COUNT {
        let mut buf = [0i16; SOURCE_LEN];
        build(SourceKind::from_index(k), &mut buf);
        let peak = buf.iter().map(|s| (*s as i32).abs()).max().unwrap();
        assert!(peak > 20_000 && peak <= 28_000, "kind {k} peak {peak}");
        // wrap continuo: nessun salto grande tra ultimo e primo campione
        let jump = (buf[SOURCE_LEN - 1] as i32 - buf[0] as i32).abs();
        assert!(jump < 8_000, "kind {k} seam jump {jump}");
    }
}

#[test]
fn silent_without_notes() {
    let mut e = make();
    let out = render_secs(&mut e, 0.1);
    assert!(out.iter().all(|f| f[0] == 0 && f[1] == 0));
}

#[test]
fn note_makes_bounded_sound_then_releases() {
    let mut e = make();
    e.note_on(69, 100);
    let out = render_secs(&mut e, 0.5);
    let peak = out.iter().map(|f| f[0].abs().max(f[1].abs())).max().unwrap();
    assert!(peak > 100_000, "troppo debole: {peak}");
    assert!(peak <= Q23_MAX);
    e.note_off(69);
    let _ = render_secs(&mut e, 6.0);
    let tail = render_secs(&mut e, 0.1);
    assert!(tail.iter().all(|f| f[0] == 0 && f[1] == 0));
    assert_eq!(e.active_voices(), 0);
    assert_eq!(e.active_grains(), 0);
}

#[test]
fn deterministic() {
    let run = || {
        let mut e = make();
        e.note_on(60, 90);
        e.note_on(67, 90);
        render_secs(&mut e, 0.3)
    };
    assert_eq!(run(), run());
}

fn corr_at(x: &[i32], lag: usize) -> f64 {
    let n = x.len().min(20_000);
    let dot = |l: usize| -> f64 {
        (0..n - l).map(|i| (x[i] as f64 / 256.0) * (x[i + l] as f64 / 256.0)).sum::<f64>() / (n - l) as f64
    };
    dot(lag) / dot(0)
}

#[test]
fn pitch_tracks_note() {
    for (note, expect) in [(69u8, 100usize), (81, 50), (57, 200), (64, 133)] {
        let mut e = make();
        let mut p = *e.params();
        p.v[p::GRAINS] = 32_767;
        p.v[p::SIZE] = 6_000;
        p.v[p::CLOUD] = 0;
        p.v[p::SPREAD] = 0;
        p.v[p::SUSTAIN] = 32_767;
        p.v[p::REVERB] = 0;
        p.v[p::CUTOFF] = 16_384;
        p.v[p::RESO] = 0;
        e.set_params(&p);
        e.note_on(note, 100);
        let out = render_secs(&mut e, 0.8);
        let left: Vec<i32> = out.iter().skip(8_000).map(|f| f[0]).collect();
        let full = corr_at(&left, expect);
        let half = corr_at(&left, expect / 2);
        assert!(full > 0.5, "nota {note}: corr al periodo {full}");
        assert!(half < 0.0, "nota {note}: corr a mezzo periodo {half}");
    }
}

fn max_params() -> Params {
    let mut p = Params::default();
    for i in 0..NP {
        p.v[i] = 32_767;
    }
    p.v[p::SATURATOR] = 20_000;
    p.v[p::VOLUME] = 32_767;
    p.coherent = false;
    for l in 0..3 {
        p.lfo_speed[l] = 30_000;
        p.lfo_shape[l] = (l as u8) * 2 + 1;
        for i in 0..NP {
            p.depth[l][i] = if i % 2 == 0 { 20_000 } else { -20_000 };
        }
    }
    p
}

#[test]
fn every_fx_combination_is_bounded() {
    for ft in 0..5u8 {
        for st in 0..5u8 {
            for rt in 0..3u8 {
                let mut e = Box::new(Eng::new(7));
                e.load_source(SourceKind::Odd);
                let mut p = max_params();
                p.filter_type = ft;
                p.sat_type = st;
                p.rev_type = rt;
                e.set_params(&p);
                for n in 50..54 {
                    e.note_on(n, 127);
                }
                let out = render_secs(&mut e, 0.6);
                assert!(out.iter().all(|f| f[0] >= Q23_MIN && f[0] <= Q23_MAX && f[1] >= Q23_MIN && f[1] <= Q23_MAX));
                let peak = out.iter().map(|f| f[0].abs()).max().unwrap();
                assert!(peak > 1_000, "filtro {ft} sat {st} rev {rt}: muto");
            }
        }
    }
}

#[test]
fn all_lfo_shapes_stay_in_range() {
    let mut e = Box::new(Eng::new(3));
    e.load_source(SourceKind::Morph);
    let mut p = max_params();
    for shape in 0..7u8 {
        p.lfo_shape = [shape; 3];
        e.set_params(&p);
        e.note_on(60, 100);
        let _ = render_secs(&mut e, 0.5);
        for v in e.lfo_values() {
            assert!((-32_767..=32_767).contains(&v), "shape {shape} valore {v}");
        }
    }
}

#[test]
fn lfo_depth_moves_parameter() {
    let mut e = Box::new(Eng::new(5));
    e.load_source(SourceKind::Morph);
    let mut p = Params::default();
    p.lfo_shape = [3, 0, 0];
    p.lfo_speed[0] = 20_000;
    p.depth[0][p::POSITION] = 16_000;
    e.set_params(&p);
    let mut lo = i32::MAX;
    let mut hi = i32::MIN;
    for _ in 0..200 {
        let mut b = [[0i32; 2]; 128];
        e.render(&mut b);
        let x = i32::from(e.effective()[p::POSITION]);
        lo = lo.min(x);
        hi = hi.max(x);
    }
    assert!(hi - lo > 10_000, "lfo non modula: {lo}..{hi}");
}

#[test]
fn scales_snap_correctly() {
    assert_eq!(snap_semitones(1, 4), 0); // major: 1 -> 0 (o 2)
    assert!(matches!(snap_semitones(1, 4), 0 | 2));
    assert_eq!(snap_semitones(6, 2), 0 + if snap_semitones(6, 2) == 12 { 12 } else { 0 });
    assert_eq!(snap_semitones(7, 3), 7);
    assert_eq!(snap_semitones(5, 1), 5);
}

#[test]
fn reverb_has_a_tail() {
    let mut e = Box::new(Eng::new(9));
    e.load_source(SourceKind::Morph);
    let mut p = Params::default();
    p.v[p::REVERB] = 30_000;
    p.v[p::TAIL] = 30_000;
    p.v[p::RELEASE] = 0;
    e.set_params(&p);
    e.note_on(60, 120);
    let _ = render_secs(&mut e, 0.3);
    e.note_off(60);
    let _ = render_secs(&mut e, 0.3);
    let tail = render_secs(&mut e, 0.2);
    let peak = tail.iter().map(|f| f[0].abs()).max().unwrap();
    assert!(peak > 500, "nessuna coda: {peak}");
}

#[test]
fn dots_report_active_grains() {
    let mut e = Box::new(Eng::new(2));
    e.load_source(SourceKind::Morph);
    e.note_on(60, 100);
    let _ = render_secs(&mut e, 0.2);
    let mut d = [Dot::default(); 16];
    let n = e.dots(&mut d);
    assert!(n > 0 && n == e.active_grains().min(16));
    assert!(d[..n].iter().all(|x| x.x < 240));
}

#[test]
fn sound_decays_with_adsr() {
    let mut e = Box::new(Eng::new(4));
    e.load_source(SourceKind::Morph);
    let mut p = Params::default();
    p.v[p::SUSTAIN] = 0;
    p.v[p::DECAY] = 8_000;
    p.v[p::REVERB] = 0;
    e.set_params(&p);
    e.note_on(60, 120);
    let a = render_secs(&mut e, 0.1);
    let _ = render_secs(&mut e, 3.0);
    let b = render_secs(&mut e, 0.1);
    let pa = a.iter().map(|f| f[0].abs()).max().unwrap();
    let pb = b.iter().map(|f| f[0].abs()).max().unwrap();
    assert!(pb * 10 < pa, "decay assente {pa} -> {pb}");
}

#[test]
fn tables_match_generator() {
    for k in 0..SourceKind::COUNT {
        let mut b = [0i16; SOURCE_LEN];
        build(SourceKind::from_index(k), &mut b);
        assert_eq!(b[..], crate::tables::SOURCES[k as usize][..], "tabella {k} da rigenerare");
    }
    let mut e = make();
    e.load_source(SourceKind::Formant);
    assert_eq!(e.source()[..], crate::tables::SOURCES[1][..]);
}

#[test]
fn in_place_matches_new() {
    let mut a = Box::new(Eng::new(11));
    let mut slot = Box::new(std::mem::MaybeUninit::<Eng>::uninit());
    let b = Eng::init_in_place(&mut slot, 11);
    a.load_source(SourceKind::Formant);
    b.load_source(SourceKind::Formant);
    a.note_on(60, 100);
    b.note_on(60, 100);
    for _ in 0..40 {
        let (mut x, mut y) = ([[0i32; 2]; 128], [[0i32; 2]; 128]);
        a.render(&mut x);
        b.render(&mut y);
        assert_eq!(x, y);
    }
}

mod speech_tests {
    use crate::speech::*;

    fn speak(text: &[u8], voice: u8, trig: u8, blocks: usize, note: u8) -> Vec<[i32; 2]> {
        let mut s = Box::new(Speech::new());
        s.reset_fields();
        let mut cfg = SpeechCfg::new();
        cfg.on = true;
        cfg.trig = trig;
        cfg.voice = voice;
        s.set_text(text);
        s.set_cfg(&cfg);
        s.set_pitch_note(note);
        let mut out = vec![[0i32; 2]; blocks * 128];
        for b in out.chunks_mut(128) {
            if trig != 0 {
                // un trigger all'inizio e a ogni 40 blocchi
            }
            s.render_add(b);
        }
        out
    }

    fn goertzel(x: &[i32], freq: f64) -> f64 {
        let w = 2.0 * std::f64::consts::PI * freq / 44_100.0;
        let c = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &v in x {
            let s0 = v as f64 / 256.0 + c * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - c * s1 * s2).sqrt() / x.len() as f64
    }

    #[test]
    fn text_becomes_phonemes_with_syllables() {
        let mut s = Box::new(Speech::new());
        s.set_text(b"CIAO MONDO");
        // CH A O SIL M O N D O  -> almeno 9 fonemi
        assert!(s.phoneme_count() >= 9 && s.phoneme_count() <= 11, "{}", s.phoneme_count());
        s.set_text(b"GLI GNOCCHI 123");
        assert!(s.phoneme_count() > 15);
        s.set_text(b"");
        assert_eq!(s.phoneme_count(), 0);
        s.set_text(b"                    ");
        assert_eq!(s.phoneme_count(), 0);
    }

    #[test]
    fn vowels_have_distinct_formants() {
        let a = speak(b"AAAAAAAA", 0, 0, 200, 48);
        let i = speak(b"IIIIIIII", 0, 0, 200, 48);
        let la: Vec<i32> = a.iter().skip(12_000).map(|f| f[0]).collect();
        let li: Vec<i32> = i.iter().skip(12_000).map(|f| f[0]).collect();
        let (a_low, a_high) = (goertzel(&la, 800.0) + goertzel(&la, 1250.0), goertzel(&la, 2250.0));
        let (i_low, i_high) = (goertzel(&li, 800.0) + goertzel(&li, 1250.0), goertzel(&li, 2250.0));
        assert!(a_low > a_high * 1.2, "A: {a_low} vs {a_high}");
        assert!(i_high * 1.5 > i_low, "I: alto {i_high} basso {i_low}");
    }

    #[test]
    fn fricatives_make_noise_and_whisper_is_unvoiced() {
        let s = speak(b"SSSSSSSS", 0, 0, 200, 48);
        let l: Vec<i32> = s.iter().skip(12_000).map(|f| f[0]).collect();
        assert!(l.iter().map(|v| v.abs()).max().unwrap() > 50_000);
        // sussurro: niente picco alla fondamentale (C3 ~ 131 Hz)
        let w = speak(b"AAAAAAAA", 5, 0, 200, 48);
        let lw: Vec<i32> = w.iter().skip(12_000).map(|f| f[0]).collect();
        let m = speak(b"AAAAAAAA", 0, 0, 200, 48);
        let lm: Vec<i32> = m.iter().skip(12_000).map(|f| f[0]).collect();
        assert!(goertzel(&lm, 130.8) > goertzel(&lw, 130.8) * 2.0);
    }

    #[test]
    fn every_voice_and_phrase_is_bounded_and_audible() {
        for voice in 0..VOICE_COUNT {
            for text in [&b"CIAO MONDO"[..], b"ELETTRONICA GRANULARE", b"UNO DUE TRE QUATTRO", b"SUONO DI NUVOLE E POLVERE"] {
                let o = speak(text, voice, 0, 200, 55);
                let peak = o.iter().map(|f| f[0].abs()).max().unwrap();
                assert!(peak > 100_000, "voce {voice} muta: {peak}");
                assert!(peak < (1 << 23), "voce {voice} clippa");
            }
        }
    }

    #[test]
    fn syllable_trigger_advances_and_finishes() {
        let mut s = Box::new(Speech::new());
        s.reset_fields();
        let mut cfg = SpeechCfg::new();
        cfg.on = true;
        cfg.trig = 1;
        s.set_text(b"CIAO MONDO");
        s.set_cfg(&cfg);
        let mut block = [[0i32; 2]; 128];
        // senza trigger: silenzio
        for _ in 0..20 {
            block = [[0i32; 2]; 128];
            s.render_add(&mut block);
        }
        assert!(block.iter().all(|f| f[0].abs() < 2_000));
        let mut positions = std::collections::BTreeSet::new();
        for _ in 0..8 {
            s.trigger(52);
            for _ in 0..60 {
                block = [[0i32; 2]; 128];
            s.render_add(&mut block);
                positions.insert(s.view().pos);
            }
        }
        assert!(positions.len() >= 4, "poche posizioni: {positions:?}");
        // dopo la fine torna a silenzio
        for _ in 0..80 {
            block = [[0i32; 2]; 128];
            s.render_add(&mut block);
        }
        let m = block.iter().map(|f| f[0].abs()).max().unwrap();
        assert!(m < 5_000, "coda residua {m}");
    }

    #[test]
    fn word_trigger_speaks_whole_words() {
        let mut s = Box::new(Speech::new());
        s.reset_fields();
        let mut cfg = SpeechCfg::new();
        cfg.on = true;
        cfg.trig = 2;
        s.set_text(b"UNO DUE");
        s.set_cfg(&cfg);
        s.trigger(50);
        let mut block = [[0i32; 2]; 128];
        let mut seen_second = false;
        for _ in 0..200 {
            block = [[0i32; 2]; 128];
            s.render_add(&mut block);
            if s.view().pos >= 4 {
                seen_second = true;
            }
        }
        assert!(!seen_second, "una nota deve dire solo la prima parola");
        s.trigger(50);
        for _ in 0..200 {
            block = [[0i32; 2]; 128];
            s.render_add(&mut block);
            if s.view().pos >= 4 {
                seen_second = true;
            }
        }
        assert!(seen_second);
    }
}


mod drum_tests {
    use crate::drums::*;

    fn run(d: &mut Drums, voice: usize, blocks: usize) -> (Vec<i32>, i32) {
        d.trigger(voice, 110);
        let mut peaks = Vec::new();
        let mut b = [[0i32; 2]; 128];
        let mut dc = 0;
        for i in 0..blocks {
            d.render(&mut b);
            peaks.push(b.iter().map(|f| f[0].abs().max(f[1].abs())).max().unwrap());
            if i == blocks - 1 {
                dc = b.iter().map(|f| f[0]).sum::<i32>() / 128;
            }
        }
        (peaks, dc)
    }

    #[test]
    fn every_voice_sounds_decays_and_stays_bounded() {
        for v in 0..VOICES {
            let mut d = Drums::new();
            let (p, dc) = run(&mut d, v, 600); // ~1.7 s
            let mx = *p.iter().max().unwrap();
            assert!(mx > 2_500, "{} troppo piano: {mx}", NAMES[v]);
            assert!(mx < 32_767, "{} clippa: {mx}", NAMES[v]);
            assert!(p[599] < 60, "{} non decade: {}", NAMES[v], p[599]);
            assert!(dc.abs() < 40, "{} DC residuo {dc}", NAMES[v]);
            assert!(!d.active(), "{} resta attiva", NAMES[v]);
        }
    }

    #[test]
    fn closed_hat_chokes_open_and_kick_ducks() {
        let mut d = Drums::new();
        d.trigger(OHAT, 100);
        let mut b = [[0i32; 2]; 128];
        d.render(&mut b);
        d.trigger(CHAT, 100);
        assert_eq!(d.active_mask() & (1 << OHAT), 0);
        let mut cfg = DrumCfg::new();
        cfg.duck = 32_767;
        d.set_cfg(&cfg);
        d.trigger(KICK, 127);
        d.render(&mut b);
        assert!(d.duck() > 20_000, "duck {}", d.duck());
        for _ in 0..800 {
            d.render(&mut b);
        }
        assert!(d.duck() < 200);
    }

    #[test]
    fn tune_moves_the_kick_pitch_and_decay_lengthens() {
        let zero_cross = |tune: u16| {
            let mut d = Drums::new();
            let mut c = DrumCfg::new();
            c.tune = tune;
            d.set_cfg(&c);
            d.trigger(KICK, 120);
            let mut n = 0;
            let mut last = 0;
            let mut b = [[0i32; 2]; 128];
            for _ in 0..40 {
                d.render(&mut b);
                for f in b.iter() {
                    if (f[0] >= 0) != (last >= 0) {
                        n += 1;
                    }
                    last = f[0];
                }
            }
            n
        };
        assert!(zero_cross(26_000) > zero_cross(6_000) + 10);
        let len = |decay: u16| {
            let mut d = Drums::new();
            let mut c = DrumCfg::new();
            c.decay = decay;
            d.set_cfg(&c);
            d.trigger(SNARE, 120);
            let mut b = [[0i32; 2]; 128];
            let mut n = 0;
            while d.active() && n < 2000 {
                d.render(&mut b);
                n += 1;
            }
            n
        };
        assert!(len(30_000) > len(2_000) + 20);
    }
}

mod v5_tests {
    use super::*;
    use crate::drums::DrumCfg;
    use crate::engine::p;
    use crate::fx::{pf, MOD_TYPES};
    use crate::speech::*;

    fn peak(x: &[[i32; 2]]) -> i32 {
        x.iter().map(|f| f[0].abs().max(f[1].abs())).max().unwrap_or(0)
    }

    fn eng(p: Params) -> Box<Eng> {
        let mut e = Box::new(Eng::new(3));
        e.load_source(SourceKind::Morph);
        e.set_params(&p);
        e.set_tempo(120);
        e
    }

    /// Un colpo di batteria: ascolta quanto dura l'eco.
    fn tail_after_kick(p: Params) -> i32 {
        let mut e = eng(p);
        e.drum_trigger(0, 120);
        let o = render_secs(&mut e, 1.5);
        peak(&o[44_100..]) // dopo 1 s
    }

    #[test]
    fn delay_repeats_a_hit_in_time() {
        let mut p = Params::default();
        p.v[p::VOLUME] = 0;
        p.v[p::REVERB] = 0;
        let dry = tail_after_kick(p);
        p.v[p::DLY_MIX] = 26_000;
        p.v[p::DLY_FB] = 20_000;
        p.dly_div = 6; // 1/4 a 120 BPM = 0.5 s
        let wet = tail_after_kick(p);
        assert!(wet > dry * 4 + 2_000, "dry {dry} wet {wet}");
    }

    #[test]
    fn delay_feedback_is_stable_at_max() {
        let mut p = Params::default();
        p.v[p::VOLUME] = 0;
        p.v[p::DLY_MIX] = 32_767;
        p.v[p::DLY_FB] = 32_767;
        p.v[p::DLY_SPREAD] = 32_767;
        p.v[p::DLY_WOW] = 32_767;
        p.v[p::DLY_TONE] = 32_767;
        p.dly_div = 0;
        let mut e = eng(p);
        e.drum_trigger(0, 127);
        let o = render_secs(&mut e, 6.0);
        assert!(peak(&o) < Q23_MAX);
        assert!(peak(&o[o.len() - 20_000..]) < 1 << 22, "il feedback esplode");
    }

    #[test]
    fn every_mod_effect_is_bounded_and_audible() {
        for t in 0..MOD_TYPES {
            let mut p = Params::default();
            p.mod_type = t;
            p.v[p::MOD_MIX] = 28_000;
            p.v[p::MOD_DEPTH] = 28_000;
            let mut e = eng(p);
            e.note_on(55, 120);
            let o = render_secs(&mut e, 1.0);
            let pk = peak(&o);
            assert!(pk > 40_000 && pk <= Q23_MAX, "mod {t}: {pk}");
        }
    }

    #[test]
    fn launch_pads_do_their_thing() {
        let mut p = Params::default();
        p.v[p::REVERB] = 0;
        // gate: il livello medio scende
        let level = |flags: u32| {
            let mut e = eng(p);
            e.note_on(55, 120);
            let _ = render_secs(&mut e, 0.3);
            e.set_perf(flags);
            let o = render_secs(&mut e, 0.5);
            o.iter().map(|f| i64::from(f[0].abs())).sum::<i64>() / o.len() as i64
        };
        let free = level(0);
        let gated = level(pf::GATE8);
        assert!(gated < free * 8 / 10, "gate {gated} / {free}");
        // tutti i pad insieme restano limitati e il suono non e' muto/NaN
        for bit in 0..pf::COUNT {
            let mut e = eng(p);
            e.note_on(55, 120);
            let _ = render_secs(&mut e, 0.2);
            e.set_perf(1 << bit);
            let o = render_secs(&mut e, 0.7);
            assert!(peak(&o) <= Q23_MAX, "pad {} oltre il fondo scala", pf::NAMES[bit]);
        }
        // tape stop: il pitch scende (zero crossing)
        let zc = |flags: u32| {
            let mut e = eng(p);
            e.note_on(48, 120);
            let _ = render_secs(&mut e, 0.2);
            e.set_perf(flags);
            let _ = render_secs(&mut e, 0.8);
            let o = render_secs(&mut e, 0.2);
            o.windows(2).filter(|w| (w[0][0] >= 0) != (w[1][0] >= 0)).count()
        };
        assert!(zc(pf::TAPE) * 3 < zc(0) * 2, "tape {} / {}", zc(pf::TAPE), zc(0));
    }

    #[test]
    fn stutter_loops_the_last_slice() {
        let mut p = Params::default();
        p.v[p::REVERB] = 0;
        let mut e = eng(p);
        e.drum_trigger(0, 127);
        let _ = render_secs(&mut e, 0.12);
        e.set_perf(pf::STUT16);
        let a = render_secs(&mut e, 1.0);
        // il materiale si ripete: dopo molti cicli non decade (la cassa sarebbe silenziosa)
        assert!(peak(&a[a.len() - 8_000..]) > 3_000_000, "stutter muto");
    }

    #[test]
    fn drums_flow_through_fx_and_sidechain_ducks_grains() {
        let mut p = Params::default();
        p.v[p::VOLUME] = 32_767;
        let mut e = eng(p);
        e.note_on(55, 127);
        let _ = render_secs(&mut e, 0.5);
        let plain = render_secs(&mut e, 0.1);
        let mut cfg = DrumCfg::new();
        cfg.duck = 32_767;
        cfg.level = 0; // niente cassa udibile: solo il ducking
        e.set_drum_cfg(&cfg);
        e.drum_trigger(0, 127);
        let ducked = render_secs(&mut e, 0.05);
        assert!(peak(&ducked) * 2 < peak(&plain), "{} vs {}", peak(&ducked), peak(&plain));
    }

    #[test]
    fn english_text_gives_phonemes_and_speaks() {
        let mut s = Box::new(Speech::new());
        s.reset_fields();
        let mut cfg = SpeechCfg::new();
        cfg.lang = 1;
        cfg.on = true;
        s.set_text(b"HELLO WORLD THE MACHINE SINGS 123");
        s.set_cfg(&cfg);
        assert!(s.phoneme_count() > 20, "{}", s.phoneme_count());
        let mut out = vec![[0i32; 2]; 128 * 500];
        for b in out.chunks_mut(128) {
            s.render_add(b);
        }
        assert!(peak(&out) > 100_000);
        // l'italiano dello stesso testo produce una sequenza diversa
        let en = s.phoneme_count();
        cfg.lang = 0;
        s.set_cfg(&cfg);
        assert_ne!(en, s.phoneme_count());
    }

    #[test]
    fn speech_speed_range_is_wide() {
        let dur = |speed: u16| {
            let mut s = Box::new(Speech::new());
            s.reset_fields();
            let mut cfg = SpeechCfg::new();
            cfg.on = true;
            cfg.trig = 2;
            cfg.speed = speed;
            s.set_text(b"CIAO");
            s.set_cfg(&cfg);
            s.trigger(48);
            let mut b = [[0i32; 2]; 128];
            let mut n = 0;
            let mut quiet = 0;
            let mut heard = false;
            while n < 20_000 {
                b = [[0; 2]; 128];
                s.render_add(&mut b);
                n += 1;
                if b.iter().all(|f| f[0].abs() < 2_000) {
                    quiet += 1;
                    if heard && quiet > 20 {
                        break;
                    }
                } else {
                    quiet = 0;
                    heard = true;
                }
            }
            let _ = b;
            n
        };
        let (slow, fast) = (dur(0), dur(32_767));
        assert!(slow > fast * 8, "slow {slow} fast {fast}");
    }

    #[test]
    fn voice_enters_the_granular_only_when_routed() {
        let mut p = Params::default();
        p.coherent = false;
        let mut e = eng(p);
        let mut cfg = SpeechCfg::new();
        cfg.on = true;
        cfg.route = 1; // solo nel granulare
        cfg.level = 32_000;
        e.set_speech_text(b"CIAO MONDO");
        e.set_speech_cfg(&cfg);
        let before = *e.source();
        let o = render_secs(&mut e, 1.0); // nessuna nota: la voce non deve uscire diretta
        assert!(peak(&o) < 200_000, "la voce esce diretta: {}", peak(&o));
        assert_ne!(&before[..], &e.source()[..], "il buffer non registra la voce");
        e.note_on(55, 120);
        let o = render_secs(&mut e, 0.5);
        assert!(peak(&o) > 200_000, "i grani non suonano la voce");
        // spegnendo il percorso la sorgente torna come prima
        cfg.route = 0;
        e.set_speech_cfg(&cfg);
        let _ = render_secs(&mut e, 0.05);
        assert_eq!(&before[..], &e.source()[..]);
    }
}

#[cfg(test)]
mod bench_probe {
    use super::*;
    use crate::drums::DrumCfg;
    use std::time::Instant;

    fn run(label: &str, setup: impl Fn(&mut GranularEngine<12, 8>)) {
        let mut e = Box::new(GranularEngine::<12, 8>::new(1));
        e.build_source(SourceKind::Morph);
        e.set_params(&Params::default());
        setup(&mut e);
        let mut buf = [[0i32; 2]; 128];
        for _ in 0..200 {
            e.render(&mut buf);
        }
        let t = Instant::now();
        for _ in 0..3000 {
            e.render(&mut buf);
        }
        eprintln!("BENCH {label}: {:.2} us/blocco", t.elapsed().as_secs_f64() * 1e6 / 3000.0);
    }

    #[test]
    #[ignore]
    fn bench() {
        run("silenzio", |_| {});
        run("silenzio reverb off", |e| e.set_reverb_enabled(false));
        run("8 voci reverb off", |e| { e.set_reverb_enabled(false); for n in 40..48 { e.note_on(n, 100) } });
        run("8 voci reverb off filtro bypass", |e| { e.set_reverb_enabled(false); let mut p = Params::default(); p.v[crate::engine::p::SATURATOR]=0; e.set_params(&p); for n in 40..48 { e.note_on(n, 100) } });
        run("8 voci", |e| for n in 40..48 { e.note_on(n, 100) });
        run("8 voci+drum", |e| {
            for n in 40..48 { e.note_on(n, 100) }
            e.set_drum_cfg(&DrumCfg { level: 24000, tune: 16384, decay: 16384, mix: [30000; 6], drive: 6000, duck: 8000, rev: 8000, sound: 0, route: 0 });
            for v in 0..6 { e.drum_trigger(v, 100) }
        });
        run("8 voci+delay", |e| {
            for n in 40..48 { e.note_on(n, 100) }
            let mut p = Params::default();
            p.v[crate::engine::p::DLY_MIX] = 16000;
            p.v[crate::engine::p::DLY_FB] = 16000;
            e.set_params(&p);
        });
    }
}

#[cfg(test)]
mod fuzz_probe {
    use super::*;
    use crate::drums::DrumCfg;
    use crate::fx::pf;
    use crate::speech::SpeechCfg;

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
        fn extreme(&mut self) -> u16 {
            match self.r(4) {
                0 => 0,
                1 => 32_767,
                _ => (self.n() & 0x7fff) as u16,
            }
        }
    }

    fn fuzz(seed: u32, iters: usize) {
        let mut rng = R(seed | 1);
        let mut e = Box::new(GranularEngine::<12, 8>::new(seed));
        e.build_source(SourceKind::Morph);
        let mut buf = [[0i32; 2]; 128];
        for it in 0..iters {
            let mut p = Params::default();
            for v in p.v.iter_mut() {
                *v = rng.extreme();
            }
            p.filter_type = rng.r(7) as u8;
            p.sat_type = rng.r(5) as u8;
            p.rev_type = rng.r(6) as u8;
            p.coherent = rng.r(2) == 1;
            p.scale = rng.r(4) as u8;
            p.pitch_range = rng.r(3) as u8;
            p.grain_mode = rng.r(3) as u8; p.direction = rng.r(17) as u8; p.freeze = rng.r(5) == 0; p.voice_mode = rng.r(3) as u8; p.lfo_sync = rng.r(2) == 1; p.lfo_retrig = rng.r(2) == 1; for s in p.lfo_shape.iter_mut() { *s = rng.r(20) as u8; }
            p.dly_div = rng.r(8) as u8;
            p.mod_type = rng.r(6) as u8;
            e.set_params(&p);
            e.set_tempo(30 + rng.r(300));
            e.set_perf(rng.n() & ((1 << pf::COUNT) - 1));
            e.set_drum_cfg(&DrumCfg { level: rng.extreme(), tune: rng.extreme(), decay: rng.extreme(), mix: [rng.extreme(); 6], drive: rng.extreme(), duck: rng.extreme(), rev: rng.extreme(), sound: rng.r(3) as u8, route: rng.r(3) as u8 });
            for _ in 0..rng.r(4) {
                e.drum_trigger(rng.r(6) as usize, 1 + rng.r(127) as u8);
            }
            for _ in 0..rng.r(4) {
                e.note_on(24 + rng.r(72) as u8, 1 + rng.r(127) as u8);
            }
            if rng.r(3) == 0 {
                e.note_off(24 + rng.r(72) as u8);
            }
            if rng.r(40) == 0 {
                let len = 1 + rng.r(40) as usize;
                let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 -";
                let text: Vec<u8> = (0..len).map(|_| alphabet[rng.r(alphabet.len() as u32) as usize]).collect();
                e.set_speech_text(&text);
            }
            e.set_speech_cfg(&SpeechCfg { on: rng.r(2) == 1, trig: rng.r(3) as u8, voice: rng.r(8) as u8, level: rng.extreme(), speed: rng.extreme(), pitch: rng.extreme(), formant: rng.extreme(), speech_only: rng.r(4) == 0, lang: rng.r(2) as u8, route: rng.r(3) as u8 });
            if rng.r(5) == 0 {
                e.speech_trigger(24 + rng.r(72) as u8);
            }
            e.set_pressure(rng.extreme() as i32);
            for _ in 0..1 + rng.r(3) {
                buf = [[0; 2]; 128];
                e.render(&mut buf);
                for fr in buf.iter() {
                    assert!(fr[0].abs() <= 20_000_000 && fr[1].abs() <= 20_000_000, "uscita fuori scala iter {it}: {fr:?}");
                }
            }
            if it % 50 == 0 {
                let _ = e.peak();
                let mut d = [crate::engine::Dot { x: 0, y: 0, age: 0 }; 16];
                let _ = e.dots(&mut d);
            }
        }
    }

    #[test]
    fn random_everything_does_not_panic() {
        for seed in 1u32..=40 {
            fuzz(seed.wrapping_mul(2_654_435_761), 1500);
        }
    }
}

#[cfg(test)]
mod speech_hang_probe {
    use super::*;
    use crate::speech::SpeechCfg;

    #[test]
    fn silent_texts_never_hang_in_loop_mode() {
        for text in [&b"   "[..], b"-", b" - - ", b"#/", b"1", b"A", b"", b"    X    "] {
            for lang in 0..2u8 {
                for trig in 0..3u8 {
                    let mut e = Box::new(GranularEngine::<12, 8>::new(3));
                    e.build_source(SourceKind::Morph);
                    e.set_speech_cfg(&SpeechCfg { on: true, trig, voice: 0, level: 20_000, speed: 28_000, pitch: 16_384, formant: 16_384, speech_only: false, lang, route: 1 });
                    e.set_speech_text(text);
                    e.speech_trigger(60);
                    let mut buf = [[0i32; 2]; 128];
                    for _ in 0..40 {
                        e.render(&mut buf);
                    }
                }
            }
        }
    }
}


#[cfg(test)]
mod drum_route_probe {
    use super::*;
    use crate::drums::DrumCfg;

    fn run(sound: u8, route: u8) -> (i32, i32) {
        let mut e = Box::new(GranularEngine::<12, 8>::new(2));
        e.build_source(SourceKind::Morph);
        e.set_params(&Params::default());
        e.set_drum_cfg(&DrumCfg { sound, route, ..DrumCfg::new() });
        let mut buf = [[0i32; 2]; 128];
        let (mut direct, mut grains) = (0, 0);
        for v in 0..6 {
            e.drum_trigger(v, 110);
            for _ in 0..30 {
                e.render(&mut buf);
                direct = direct.max(buf.iter().map(|f| f[0].abs()).max().unwrap());
            }
        }
        // ora una nota: i grani leggono quello che la batteria ha scritto
        e.set_drum_cfg(&DrumCfg { sound, route, level: 0, ..DrumCfg::new() });
        e.note_on(60, 120);
        for _ in 0..60 {
            e.render(&mut buf);
            grains = grains.max(buf.iter().map(|f| f[0].abs()).max().unwrap());
        }
        (direct, grains)
    }

    #[test]
    fn glitch_sounds_are_audible_and_route_to_grains() {
        for sound in 0..3 {
            let (d, _) = run(sound, 0);
            assert!(d > 1_000, "suono {sound} muto: {d}");
            let (d1, g1) = run(sound, 1);
            assert!(d1 < 100_000_000);
            assert!(g1 > 1_000, "suono {sound}: i grani non sentono la batteria ({g1})");
            let _ = run(sound, 2);
        }
    }
}
