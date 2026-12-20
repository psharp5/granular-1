//! Display in stile vettoriale "Asteroids" (Atari, 1979): linee fosforo su fondo nero.
//! La forma d'onda e' una polilinea, ogni grano e' un asteroide che ruota, la posizione e' la
//! navicella che spara a ogni colpo del ritmo, le formanti della voce sono dischi volanti.
//! Disegno a strisce da 8 righe: nessun framebuffer intero.
use crate::ui::{kit_mask, DrumView, GenView};
use granular_core::engine::{p, Dot, NP};
use granular_core::fixed::{isqrt, sin_q15};
use granular_core::fx::pf;
use granular_core::speech::SpeechView;
use granular_core::SourceKind;

pub(super) const W: usize = 240;
pub(super) const H: usize = 96;
pub(super) const STRIP: usize = 8;
/// Altezza del campo di gioco (forma d'onda, asteroidi, navicella).
const FIELD_H: i32 = 64;
const MID: i32 = 30;
const SHIP_Y: i32 = 56;
const LANE_A: i32 = 66;
const LANE_B: i32 = 74;
const DRUM_Y: i32 = 83;
const VU_Y: i32 = 95;
const BULLETS: usize = 6;
const RINGS: usize = 4;

const fn rgb(r: u32, g: u32, b: u32) -> u16 {
    (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16
}

const WHITE: u16 = rgb(235, 255, 235);
const DIM: u16 = rgb(70, 95, 75);
const FAINT: u16 = rgb(34, 46, 38);
const WAVE: u16 = rgb(150, 215, 160);
const AMBER: u16 = rgb(255, 170, 40);
const CYAN: u16 = rgb(60, 230, 255);
const PINK: u16 = rgb(255, 80, 190);
const YELLOW: u16 = rgb(255, 235, 80);
const GREEN: u16 = rgb(90, 255, 120);
const BLUE: u16 = rgb(90, 130, 255);
const VOICE_COLS: [u16; 6] = [WHITE, AMBER, PINK, CYAN, BLUE, GREEN];

fn split(c: u16) -> (i32, i32, i32) {
    (i32::from(c >> 11), i32::from((c >> 5) & 63), i32::from(c & 31))
}

fn put(buf: &mut [u8], y0: i32, x: i32, y: i32, c: u16) {
    if x < 0 || x >= W as i32 || y < y0 || y >= y0 + STRIP as i32 {
        return;
    }
    let i = (((y - y0) as usize) * W + x as usize) * 2;
    buf[i] = (c >> 8) as u8;
    buf[i + 1] = c as u8;
}

/// Come `put`, ma tiene il canale piu' luminoso (alone del fosforo).
fn maxp(buf: &mut [u8], y0: i32, x: i32, y: i32, c: u16) {
    if x < 0 || x >= W as i32 || y < y0 || y >= y0 + STRIP as i32 {
        return;
    }
    let i = (((y - y0) as usize) * W + x as usize) * 2;
    let old = (u16::from(buf[i]) << 8) | u16::from(buf[i + 1]);
    let (r, g, b) = split(old);
    let (cr, cg, cb) = split(c);
    let n = ((r.max(cr) as u16) << 11) | ((g.max(cg) as u16) << 5) | (b.max(cb) as u16);
    buf[i] = (n >> 8) as u8;
    buf[i + 1] = n as u8;
}

/// Colore arcobaleno: tinta 0..=255 -> RGB565 a piena saturazione.
fn hue(h: u32) -> u16 {
    let h = (h & 255) as i32;
    let seg = h / 43;
    let f = (h % 43) * 255 / 42;
    let (r, g, b) = match seg {
        0 => (255, f, 0),
        1 => (255 - f, 255, 0),
        2 => (0, 255, f),
        3 => (0, 255 - f, 255),
        4 => (f, 0, 255),
        _ => (255, 0, 255 - f),
    };
    rgb(r as u32, g as u32, b as u32)
}

/// Anello che si espande: raggio r, spessore ~2 px, centro (cx, cy).
fn ring(buf: &mut [u8], y0: i32, cx: i32, cy: i32, r: i32, c: u16) {
    let r2 = r * r;
    let ri = (r - 2).max(0);
    let ri2 = ri * ri;
    for y in y0..y0 + STRIP as i32 {
        let dy = y - cy;
        if dy.abs() > r {
            continue;
        }
        let o = isqrt((r2 - dy * dy) as u64) as i32;
        let i = if dy.abs() >= ri { 0 } else { isqrt((ri2 - dy * dy) as u64) as i32 };
        for x in i..=o {
            put(buf, y0, cx + x, y, c);
            put(buf, y0, cx - x, y, c);
        }
    }
}

fn dim(c: u16, k: i32) -> u16 {
    let (r, g, b) = split(c);
    (((r * k >> 4) as u16) << 11) | (((g * k >> 4) as u16) << 5) | ((b * k >> 4) as u16)
}

/// Segmento di Bresenham, tagliato sulla striscia corrente. `glow`: aggiunge l'alone.
fn line(buf: &mut [u8], y0: i32, ax: i32, ay: i32, bx: i32, by: i32, c: u16, glow: bool) {
    let top = ay.min(by) - 1;
    let bot = ay.max(by) + 1;
    if bot < y0 || top >= y0 + STRIP as i32 || ax.max(bx) < -1 || ax.min(bx) > W as i32 {
        return;
    }
    let (mut x, mut y) = (ax, ay);
    let dx = (bx - ax).abs();
    let dy = -(by - ay).abs();
    let sx = if ax < bx { 1 } else { -1 };
    let sy = if ay < by { 1 } else { -1 };
    let mut err = dx + dy;
    let halo = dim(c, 5);
    for _ in 0..400 {
        put(buf, y0, x, y, c);
        if glow {
            maxp(buf, y0, x, y + 1, halo);
            maxp(buf, y0, x + 1, y, halo);
        }
        if x == bx && y == by {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

fn cos16(a: u16) -> i32 {
    sin_q15(a.wrapping_add(16_384))
}

/// Asteroide irregolare a 8 vertici.
fn rock(buf: &mut [u8], y0: i32, cx: i32, cy: i32, r: i32, seed: u32, rot: u32, c: u16) {
    if cy + r + 2 < y0 || cy - r - 2 >= y0 + STRIP as i32 {
        return;
    }
    let mut px = [0i32; 8];
    let mut py = [0i32; 8];
    for k in 0..8usize {
        let ang = (rot.wrapping_add(k as u32 * 8_192)) as u16;
        let rr = r * (5 + (hash(seed, k as u32) % 4) as i32) / 7;
        px[k] = cx + ((cos16(ang) * rr) >> 15);
        py[k] = cy + ((sin_q15(ang) * rr) >> 15);
    }
    for k in 0..8usize {
        let n = (k + 1) & 7;
        line(buf, y0, px[k], py[k], px[n], py[n], c, true);
    }
}

fn ship(buf: &mut [u8], y0: i32, x: i32, y: i32, thrust: i32) {
    line(buf, y0, x, y - 6, x - 4, y + 4, WHITE, true);
    line(buf, y0, x, y - 6, x + 4, y + 4, WHITE, true);
    line(buf, y0, x - 3, y + 2, x + 3, y + 2, WHITE, false);
    if thrust > 0 {
        line(buf, y0, x - 2, y + 2, x, y + 3 + thrust, AMBER, true);
        line(buf, y0, x + 2, y + 2, x, y + 3 + thrust, AMBER, true);
    }
}

/// Disco volante, scalato di `s`/8.
fn ufo(buf: &mut [u8], y0: i32, x: i32, y: i32, s: i32, c: u16) {
    const L: [(i32, i32, i32, i32); 10] = [
        (-3, -4, 3, -4),
        (-3, -4, -7, -1),
        (3, -4, 7, -1),
        (-7, -1, 7, -1),
        (-7, -1, -4, 2),
        (7, -1, 4, 2),
        (-4, 2, 4, 2),
        (-2, -4, -1, -6),
        (2, -4, 1, -6),
        (-1, -6, 1, -6),
    ];
    for (a, b, c2, d) in L {
        line(buf, y0, x + a * s / 8, y + b * s / 8, x + c2 * s / 8, y + d * s / 8, c, true);
    }
}

/// Dati dinamici per un frame, tutti gia' modulati.
pub(super) struct View<'a> {
    pub eff: &'a [u16; NP],
    pub dots: &'a [Dot],
    pub peak: i32,
    pub lfo: [i32; 3],
    pub lfo_active: [bool; 3],
    pub rhythm: GenView,
    pub frame: u16,
    pub speech: SpeechView,
    pub drum: DrumView,
    pub voices: u8,
    pub running: bool,
}

pub(super) struct Scope {
    kind: Option<SourceKind>,
    hold: i32,
    hold_age: u8,
    bx: [i16; BULLETS],
    by: [i16; BULLETS],
    last_fire: bool,
    bcol: [u16; BULLETS],
    ring_r: [u8; RINGS],
    ring_x: [i16; RINGS],
    ring_c: [u16; RINGS],
    last_hit: u8,
}

fn ship_x(eff: &[u16; NP]) -> i32 {
    8 + (i32::from(eff[p::POSITION]) * 224) / 32_767
}

impl Scope {
    pub const fn new() -> Self {
        Scope { kind: None, hold: 0, hold_age: 0, bx: [0; BULLETS], by: [-100; BULLETS], last_fire: false, bcol: [WHITE; BULLETS], ring_r: [255; RINGS], ring_x: [0; RINGS], ring_c: [0; RINGS], last_hit: 0 }
    }

    pub fn set_source(&mut self, kind: SourceKind) {
        self.kind = Some(kind);
    }

    /// Una volta per frame: picco trattenuto e proiettili.
    pub fn tick(&mut self, v: &View<'_>) {
        let peak = v.peak;
        if peak >= self.hold {
            self.hold = peak;
            self.hold_age = 0;
        } else if self.hold_age < 30 {
            self.hold_age += 1;
        } else {
            self.hold = (self.hold - 700).max(peak);
        }
        for i in 0..BULLETS {
            if self.by[i] > -50 {
                self.by[i] -= 7;
                if self.by[i] < -4 {
                    self.by[i] = -100;
                }
            }
        }
        let fire = v.rhythm.hit || v.drum.hit & 0b11 != 0;
        if fire && !self.last_fire {
            if let Some(i) = (0..BULLETS).find(|i| self.by[*i] <= -50) {
                self.bx[i] = ship_x(v.eff) as i16;
                self.by[i] = (SHIP_Y - 8) as i16;
                self.bcol[i] = if v.drum.hit & 1 != 0 {
                    AMBER
                } else if v.drum.hit & 2 != 0 {
                    PINK
                } else {
                    CYAN
                };
            }
        }
        self.last_fire = fire;
        // onde d'urto: ogni colpo di batteria lancia un anello colorato dalla navicella
        for i in 0..RINGS {
            if self.ring_r[i] < 200 {
                self.ring_r[i] = self.ring_r[i].saturating_add(5);
            }
        }
        let new = v.drum.hit & !self.last_hit;
        for vi in 0..6usize {
            if new & (1 << vi) != 0 {
                if let Some(i) = (0..RINGS).find(|i| self.ring_r[*i] >= 100).or(Some(0)) {
                    self.ring_r[i] = 2;
                    self.ring_x[i] = ship_x(v.eff) as i16;
                    self.ring_c[i] = VOICE_COLS[vi];
                }
            }
        }
        self.last_hit = v.drum.hit;
    }

    /// Disegna la striscia `row` (0..H/STRIP) in `buf` (RGB565 big endian, W*STRIP*2 byte).
    pub fn strip(&self, row: usize, v: &View<'_>, buf: &mut [u8]) {
        debug_assert_eq!(buf.len(), W * STRIP * 2);
        let y0 = (row * STRIP) as i32;
        buf.fill(0);
        let eff = v.eff;
        let frame = u32::from(v.frame);
        let blink = v.frame & 4 != 0;

        // campo di stelle colorate con parallasse: scorre verso il basso, piu' veloce con piu' grani
        let drift = 1 + v.dots.len() as u32 / 6;
        for k in 0..34u32 {
            let h = hash(k, 77);
            let x = (h % W as u32) as i32;
            let layer = 1 + (k % 3);
            let y = (((h >> 9) % FIELD_H as u32) + frame * layer * drift / 6) as i32 % FIELD_H;
            let c = match k % 4 {
                0 => dim(CYAN, 7),
                1 => dim(PINK, 7),
                2 => dim(YELLOW, 6),
                _ => FAINT,
            };
            if (frame / 5 + k) % 7 != 0 {
                put(buf, y0, x, y, c);
                if layer == 3 {
                    put(buf, y0, x + 1, y, c);
                }
            }
        }
        // onde d'urto delle percussioni
        for i in 0..RINGS {
            let r = i32::from(self.ring_r[i]);
            if r < 120 {
                ring(buf, y0, i32::from(self.ring_x[i]), SHIP_Y, r, dim(self.ring_c[i], (15 - r / 8).clamp(2, 15)));
            }
        }
        // nastro arcobaleno animato in cima
        if y0 == 0 {
            for x in 0..W as i32 {
                put(buf, y0, x, 0, dim(hue((x as u32) + frame * 3), if v.running { 12 } else { 5 }));
            }
        }

        // forma d'onda come polilinea vettoriale
        if let Some(kind) = self.kind {
            let period = (usize::from(eff[p::POSITION]) * 79) / 32_767;
            let base = period * 100;
            let tab = &granular_core::tables::SOURCES[kind as usize];
            let mut prev = ((i32::from(tab[base]) * 20) >> 15, 0);
            let mut x = 2;
            while x < W as i32 {
                let s = tab[base + ((x as usize * 100) / W) % 100];
                let yy = (i32::from(s) * 20) >> 15;
                line(buf, y0, x - 2, MID + prev.0, x, MID + yy, if v.running { hue(x as u32 * 2 + frame * 4) } else { WAVE }, false);
                prev = (yy, x);
                x += 2;
            }
        }

        // area cloud: tratteggio attorno alla navicella
        let sx = ship_x(eff);
        let cw = (i32::from(eff[p::CLOUD]) * 110) / 32_767;
        let mut x = sx - cw;
        while x <= sx + cw {
            put(buf, y0, x, FIELD_H - 3, DIM);
            x += 3;
        }

        // grani = asteroidi
        let rmax = 3 + (i32::from(eff[p::SIZE]) * 6) / 32_767;
        for (i, d) in v.dots.iter().enumerate().take(14) {
            let age = i32::from(d.age);
            let w = age.min(255 - age) * 2; // 0..254, a campana
            let r = 2 + (w * rmax) / 255;
            let cx = 6 + i32::from(d.x) * 228 / 239;
            let cy = 8 + i32::from(d.y) * (FIELD_H - 26) / 255;
            let rot = frame.wrapping_mul(180).wrapping_add(i as u32 * 7_001) + u32::from(d.x) * 90;
            let col = if w > 150 { WHITE } else { hue(u32::from(d.x) + frame) };
            rock(buf, y0, cx, cy, r, hash(i as u32, u32::from(d.x >> 3)), rot, col);
        }

        // dischi volanti = formanti
        if v.speech.on && v.speech.amp > 6 {
            let cols = [PINK, CYAN, YELLOW];
            for (k, &fr) in v.speech.f.iter().enumerate() {
                let fr = i32::from(fr);
                let cx = 10 + (216 * fr) / (fr + 1500);
                let wob = ((sin_q15((frame as u16).wrapping_mul(900).wrapping_add(k as u16 * 9_000)) * 3) >> 15) as i32;
                let s = 6 + i32::from(v.speech.amp.min(160)) / 24;
                ufo(buf, y0, cx, 10 + 12 * k as i32 + wob, s, cols[k]);
            }
        }

        // proiettili e navicella
        for i in 0..BULLETS {
            if self.by[i] > -50 {
                let (bx, by) = (i32::from(self.bx[i]), i32::from(self.by[i]));
                let bc = self.bcol[i];
                for dy in 0..4 {
                    put(buf, y0, bx, by + dy, if dy == 0 { WHITE } else { dim(bc, 15 - dy * 3) });
                    put(buf, y0, bx + 1, by + dy, if dy == 0 { WHITE } else { dim(bc, 15 - dy * 3) });
                }
            }
        }
        let thrust = if v.voices > 0 { 3 + ((frame >> 1) & 3) as i32 } else { 0 };
        ship(buf, y0, sx, SHIP_Y, thrust);

        // LFO: tre barrette in alto a destra
        for l in 0..3usize {
            if v.lfo_active[l] {
                let h = (v.lfo[l].abs().min(32_767) * 12) / 32_767;
                let x = 222 + l as i32 * 6;
                line(buf, y0, x, 14, x, 14 - h, if v.lfo[l] >= 0 { GREEN } else { PINK }, false);
            }
        }

        // pad attivi: cornice ambra che lampeggia
        if v.drum.perf != 0 && (blink || v.drum.perf & pf::STUTTERS != 0) {
            line(buf, y0, 0, 0, W as i32 - 1, 0, AMBER, false);
            line(buf, y0, 0, FIELD_H - 1, W as i32 - 1, FIELD_H - 1, AMBER, false);
            line(buf, y0, 0, 0, 0, FIELD_H - 1, AMBER, false);
            line(buf, y0, W as i32 - 1, 0, W as i32 - 1, FIELD_H - 1, AMBER, false);
        }

        // corsie del generatore: navicelline sugli step colpiti
        let lanes = [(LANE_A, v.rhythm.steps, v.rhythm.pos, v.rhythm.mask, AMBER), (LANE_B, v.rhythm.steps_b, v.rhythm.pos_b, v.rhythm.mask_b, CYAN)];
        for (ly, steps, pos, mask, col) in lanes {
            if steps == 0 || (!v.rhythm.on && mask == 0) {
                continue;
            }
            let n = i32::from(steps.clamp(1, 16));
            let cell = W as i32 / n;
            for st in 0..n {
                let cx = st * cell + cell / 2;
                let hit = mask & (1 << st) != 0;
                let now = v.rhythm.on && i32::from(pos) == st;
                if hit {
                    let c = if now { WHITE } else { col };
                    line(buf, y0, cx, ly, cx - 3, ly + 6, c, now);
                    line(buf, y0, cx, ly, cx + 3, ly + 6, c, now);
                    line(buf, y0, cx - 3, ly + 6, cx + 3, ly + 6, c, false);
                } else {
                    put(buf, y0, cx, ly + 3, if now { WHITE } else { DIM });
                }
                if now {
                    line(buf, y0, cx - 5, ly - 1, cx + 5, ly - 1, YELLOW, false);
                }
            }
        }

        // pattern della batteria: sei piste da sedici step
        for vi in 0..6usize {
            let y = DRUM_Y + 2 * vi as i32;
            let m = kit_mask(v.drum.kit, vi);
            for st in 0..16i32 {
                let x = 8 + st * 14;
                if m & (1 << st) != 0 {
                    put(buf, y0, x, y, VOICE_COLS[vi]);
                    put(buf, y0, x + 1, y, VOICE_COLS[vi]);
                } else {
                    put(buf, y0, x, y, FAINT);
                }
            }
            if v.drum.hit & (1 << vi) != 0 {
                let x = 8 + i32::from(v.drum.step) * 14;
                for d in -2..=3 {
                    put(buf, y0, x + d, y, WHITE);
                }
                put(buf, y0, x, y - 1, WHITE);
                put(buf, y0, x, y + 1, WHITE);
            }
        }
        if v.drum.on {
            let x = 8 + i32::from(v.drum.step) * 14;
            let mut y = DRUM_Y - 2;
            while y < DRUM_Y + 12 {
                put(buf, y0, x - 2, y, DIM);
                y += 2;
            }
        }

        // START/STOP: triangolo verde che pulsa a tempo, quadrato rosso da fermo
        {
            let (ix, iy) = (10, 10);
            if v.running {
                let pulse = if v.drum.on && v.drum.step % 4 == 0 { 8 } else { 6 };
                line(buf, y0, ix - pulse / 2, iy - pulse, ix - pulse / 2, iy + pulse, GREEN, true);
                line(buf, y0, ix - pulse / 2, iy - pulse, ix + pulse, iy, GREEN, false);
                line(buf, y0, ix - pulse / 2, iy + pulse, ix + pulse, iy, GREEN, false);
            } else {
                let c = if blink { PINK } else { dim(PINK, 9) };
                line(buf, y0, ix - 5, iy - 5, ix + 5, iy - 5, c, false);
                line(buf, y0, ix + 5, iy - 5, ix + 5, iy + 5, c, false);
                line(buf, y0, ix + 5, iy + 5, ix - 5, iy + 5, c, false);
                line(buf, y0, ix - 5, iy + 5, ix - 5, iy - 5, c, false);
            }
        }

        // livello: linea tratteggiata come i punti di Asteroids
        let len = (v.peak.clamp(0, 32_767) * 232) / 32_767;
        let mut x = 4;
        while x < 4 + len {
            let vc = hue(90 + (x as u32 * 170 / 232));
            put(buf, y0, x, VU_Y, vc);
            put(buf, y0, x + 1, VU_Y, vc);
            x += 4;
        }
        let hx = 4 + (self.hold.clamp(0, 32_767) * 232) / 32_767;
        put(buf, y0, hx, VU_Y - 1, AMBER);
        put(buf, y0, hx, VU_Y, AMBER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_view<'a>(eff: &'a [u16; NP], dots: &'a [Dot]) -> View<'a> {
        View {
            eff,
            dots,
            peak: 20_000,
            lfo: [0, 10_000, -10_000],
            lfo_active: [true, true, true],
            rhythm: GenView { on: true, steps: 16, pos: 5, mask: 0b1001_0010_0100_1001, hit: true, steps_b: 12, pos_b: 3, mask_b: 0b1000_1000_1001 },
            frame: 7,
            speech: SpeechView { on: true, f: [700, 1800, 2600], amp: 200, pos: 0 },
            drum: DrumView { on: true, step: 4, kit: 1, hit: 0b000_101, perf: pf::STUT16 },
            voices: 2,
            running: true,
        }
    }

    fn render(view: &View<'_>, sc: &Scope) -> Vec<u8> {
        let mut buf = vec![0u8; W * STRIP * 2];
        let mut img = vec![0u8; W * H * 2];
        for row in 0..H / STRIP {
            sc.strip(row, view, &mut buf);
            img[row * W * STRIP * 2..(row + 1) * W * STRIP * 2].copy_from_slice(&buf);
        }
        img
    }

    #[test]
    fn strips_draw_everything() {
        let mut sc = Scope::new();
        sc.set_source(SourceKind::Morph);
        let mut eff = [0u16; NP];
        eff[p::POSITION] = 12_000;
        eff[p::SIZE] = 16_000;
        eff[p::CLOUD] = 6_000;
        let dots = [Dot { x: 60, y: 128, age: 10 }, Dot { x: 200, y: 20, age: 200 }, Dot { x: 120, y: 200, age: 128 }];
        let view = sample_view(&eff, &dots);
        for _ in 0..9 {
            sc.tick(&view);
        }
        let img = render(&view, &sc);
        let lit = img.chunks_exact(2).filter(|p| p[0] != 0 || p[1] != 0).count();
        assert!(lit > 900, "disegno troppo vuoto: {lit}");
        // la navicella e' bianca: il picco di luce c'e'
        assert!(img.chunks_exact(2).filter(|p| p[0] == 0xEF && p[1] == 0xFD).count() > 5 || img.chunks_exact(2).any(|p| p[0] > 0xE0));
        if let Ok(path) = std::env::var("SCOPE_DUMP") {
            std::fs::write(path, &img).unwrap();
        }
    }

    #[test]
    fn bullets_fly_up_and_disappear() {
        let mut sc = Scope::new();
        let eff = [8_000u16; NP];
        let mut view = sample_view(&eff, &[]);
        sc.tick(&view);
        assert!(sc.by.iter().any(|b| *b > -50), "nessun proiettile");
        view.rhythm.hit = false;
        view.drum.hit = 0;
        for _ in 0..20 {
            sc.tick(&view);
        }
        assert!(sc.by.iter().all(|b| *b <= -50), "proiettili ancora in volo");
    }

    #[test]
    fn extreme_values_do_not_panic() {
        let mut sc = Scope::new();
        for k in 0..SourceKind::COUNT {
            sc.set_source(SourceKind::from_index(k));
            for val in [0u16, 32_767] {
                let eff = [val; NP];
                let dots = [Dot { x: 255, y: 255, age: 255 }, Dot { x: 0, y: 0, age: 0 }];
                let mut view = sample_view(&eff, &dots);
                view.peak = 40_000;
                view.rhythm.steps = 1;
                view.drum.kit = 255;
                view.drum.step = 15;
                view.speech.f = [0, 65_535, 20_000];
                let _ = render(&view, &sc);
                view.rhythm.steps = 16;
                sc.tick(&view);
                let _ = render(&view, &sc);
            }
        }
    }
}
