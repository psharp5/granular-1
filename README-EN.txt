GRANULAR-1 - polyphonic granular synth for the M-VAVE FM-1
Author: P#. License: GPL-3.0. Based on fm1-rust (MIT). Inspired by the Endorphin.es Evil Pet.

FILES
GRANULAR-1.fwsc               full build: 12 grains, 8 voices, reverb.
GRANULAR-1-lite.fwsc          6 grains, 4 voices, no reverb (lighter).
GRANULAR-1-FM-1_00000005.fwsc Firmware Hub build (same as full, with the update loader).

INSTALL
Back up the current firmware with M-Flasher first. Hold REC while powering on (download mode), then load the .fwsc.
To return to download mode hold both octave keys for 2 seconds. A name/credits screen shows for 2.5 s at boot.

POWER-ON STATE
Preset BASIC (plain sound, no effects). PLAY starts the glitch drums (kit CLICK A); the voice is off.

BUTTONS
HOME  GRAIN page (held: timings)   SEL options   FX cycles FILTER > SATURATE > REVERB > DELAY > MOD FX
ENV   ADSR                         LFO 3 LFOs (press again to cycle)
GLO   GLOBAL <-> LAUNCH            EDIT (held) = second knob layer
SEQ (held) + knob = assign the selected LFO to that parameter
PLAY  START / STOP of everything enabled. LED: RED = stopped, GREEN = running (orange on the beat).
      EDIT+PLAY cycles the RUN > DRUM A > DRUM B pages.
ARP   opens RHYTHM A (press again for B, C). EDIT+ARP = enable/disable the generative rhythm at START
REC   opens VOICE then TEXT. EDIT+REC = enable/disable the speech voice at START
HOME + EDIT = manual voice          SAVE = USER slots 1-4 (RAM, lost at power-off)
LEDs (where the button has one): HOME/SEL/FX/ENV/LFO/GLO = active page; ARP and REC = running (slow blink = enabled, waiting
for START); EDIT and SEQ = held; SAVE = user preset; OCTAVE +/- = octave not 0.

RUN PAGE (EDIT+PLAY)
DRUMS / RHYTHM / VOICE (SKIP or START), SOUND (ANALOG / 808 / GLITCH), KIT, TEMPO, LEVEL;
with EDIT: TO GRAIN (drums into the grains: DIRECT / GRAINS / BOTH).

GRANULAR PARAMETERS
GRAIN: size, grains, position, pitch, cloud, spread, detune, shape. SEL: reverse, diffuse, volume, GRAIN MODE, PITCH RANGE,
SCALE, TOUCH, SUB.
GRAIN 2: TIMING (left = sparse, centre = LUSH, right = tempo grid), JITTER, SPEED (1/4x-4x), DIRECT (read direction:
  ->.->, <-.<-, ><.><, RANDOM, FIXED...); with EDIT: BLEND (direct sample <-> grains), SIZE RND, SHAPE RND, FREEZE.
SAMPLE: SMP START / SMP END, POS RATE / POS DEPTH (random position); with EDIT: GLIDE and VOICES (POLY / MONO / LEGATO).
LFO (3): 19 shapes, tempo SYNC, FADE, RETRIG. Any parameter can be assigned to an LFO (SEQ + knob).
ENV: ADSR, ENV MOD (cutoff follows the envelope).
Sources: MORPH, ODD, FORMANT. Hermite interpolation for slow reads; per-grain anti-alias filter on high pitches.

FX
FILTER (MULTI, LOWPASS, HIPASS, BANDPASS, COMB), SATURATE (5 types), REVERB (PLATE, HALL, ROOM, ARENA, TUNNEL, INFINITE with
tail, tone, shimmer), DELAY (DIV synced to TEMPO, FEEDBACK, TONE, MIX; with EDIT: WIDTH, WOW), MOD FX (PHASER, TREMOLO,
AUTOPAN, RINGMOD, WOBBLE).

PRESETS
BASIC (default, no effects), CLOUD, GLITCH, PAD, BUZZ, SHIMMER, VOWEL, DUST, CRUSH, WOBBLE, CHORD, CLICKS, SWEEP, SHIMDUB
(shimmer + dub echo) and 4 USER slots.

LAUNCH PADS (GLO twice)
Keys 1-23 are effect pads: STUT 1/8, 1/16, 1/32, 1/3, TAPE STOP, THROW, LOOP, REV SHORT, REV FREEZE, GATE 1/16, GATE 1/8,
CRUSH, PHONE, SWEEP, DIVE, SCATTER, OCT UP, OCT DOWN, FIFTH, WOBBLE, ROLL, DRUM CUT, FILL. Knob 1 = MOMENT / LATCH.

GENERATIVE RHYTHM (ARP)
RHYTHM A: TEMPO (40-240 BPM), PATTERN (EUCLID / PROB / EUC+PROB), STEPS, HITS; with EDIT: ROTATE, PROB, GATE, SWING.
RHYTHM B: polymetric lane B; with EDIT: STYLE, DIVISION, DIRECTION, RATCHET. RHYTHM C: JUMP POS, JUMP FIL, ACCENT, EVOLVE.
Styles: FOUR, TECHNO, BROKEN, POLY, SHUFFLE, BURST, SPARSE, CHAOS. Notes come from held keys (no keys: C3).

GLITCH DRUMS
SOUND: GLITCH (default: low thud, noise tick, click, sine pings, FM zap), 808 or ANALOG.
KIT: HOUSE, TECHNO, DUB, BROKEN, TRAP, BREAK, ELECTRO, MINIMAL, 808 DUB, CLICK A (default, sparse), CLICK B (dense), PULSE.
DRUM A: KIT, LEVEL, TUNE, DECAY; with EDIT: DENSITY, FILL, REV SEND, DUCK. DRUM B: 6-voice mix, DRIVE.
TO GRAIN: with GRAINS or BOTH the grains read what the drums play (you need notes or the generator to hear them).
Sidechain: the kick ducks the grains.

VOICE (REC)
VOICE: SPEAK (on/off), PHRASE, VOICE, SPEED; with EDIT: LEVEL, PITCH, LANGUAGE (follows the phrase), TRIGGER.
Voices: MAN, WOMAN, CHILD, GIANT, ROBOT, WHISPER, ALIEN, CHOIR. TRIGGER: LOOP / SYLLABLE / WORD (one syllable or word per note).
TEXT: CURSOR, CHAR, LENGTH, PHRASE; with EDIT: MIX (GRAINS+VOX / VOX ONLY), TO GRAIN, FORMANT. Max 40 characters, no accents.
SPEED is a percentage: low values = very slow.

DISPLAY
Colour Asteroids-style vector graphics: wavetable, grains as asteroids, ship on the position, shock waves on drum hits,
START (green triangle) / STOP (red square) icon. Footer: AUD US (audio block time, limit ~2900) and LATE.

STABILITY
The engine sleeps when there is no sound, sheds load automatically (fewer grains, simple interpolation, reverb off) when the
CPU is near its limit, and the display restarts itself after an SPI error. Under very heavy load sound quality drops on purpose.
If anything hangs (or the firmware hits an error) the chip restarts by itself within ~4 s; the boot screen then shows "AFTER WATCHDOG RESET" or "AFTER SOFT RESET".
CPU load has not been exhaustively measured on hardware: watch AUD US and LATE on your FM-1.

CREDITS AND LICENSES
GRANULAR-1 code: GPL-3.0 (c) P#.
Based on fm1-rust, MIT, (c) 2026 FM-1 Rust Developers: https://github.com/fm1-rust/fm1-rust
Firmware Hub update loader: hugelton/felucca-bsp (MPL-2.0). No third-party code was copied from projects used only as reference.
