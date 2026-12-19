GRANULAR-1 - polyphonic granular synth for the M-VAVE FM-1
By P#. License: GPL-3.0. Built on fm1-rust (MIT).

FILES
GRANULAR-1.fwsc       full build: 12 grains, 8 voices, reverb.
GRANULAR-1-lite.fwsc  6 grains, 4 voices, no reverb. Use it if LATE appears often.

INSTALL
Back up your current firmware in M-Flasher first. Hold REC while powering on (download mode), then load the .fwsc.
To return to download mode, hold both octave buttons for 2 seconds.
A splash screen with the name and credits shows for 2.5 s at power-up.

BUTTONS
HOME   GRAIN page (held: timing)     SEL   options       FX   cycles FILTER > SATURATE > REVERB > DELAY > MOD FX
ENV    ADSR                          LFO   3 LFOs (press again to cycle)
GLO    GLOBAL <-> LAUNCH             EDIT (held) = second layer of knob functions
SEQ (held) + knob = assign the selected LFO to that parameter
PLAY   opens DRUM A (press again for DRUM B; EDIT+PLAY = drums on/off)
ARP    opens RHYTHM A (EDIT+ARP = generator on/off; press again for B, C)
REC    opens VOICE then TEXT (EDIT+REC = voice on/off)
HOME + EDIT = manual voice trigger        SAVE = USER slots 1-4 (RAM, lost at power-off)

GRAIN, SEL, ENV, LFO
Grain engine with size, grains, position, pitch, cloud, spread, detune, shape, diffuse.
SEL includes SUB: a sine one octave below. Grains use Hermite interpolation for slow reads, linear for
normal/fast reads, plus a per-grain anti-alias filter on high pitches.

FX
FILTER and SATURATE (5 types), REVERB (tail, damping, shimmer).
DELAY: DIV (1/16 ... 1/2T, synced to TEMPO), FEEDBACK, TONE, MIX; with EDIT: WIDTH (ping-pong), WOW.
MOD FX: TYPE (PHASER, TREMOLO, AUTOPAN, RINGMOD, WOBBLE), RATE, DEPTH, MIX.

LAUNCH PADS (GLO twice)
On the LAUNCH page keys 1-23 are effect pads and do not play notes:
STUT 1/8, 1/16, 1/32, 1/3, TAPE STOP, THROW, LOOP, REV SHORT, REV FREEZE, GATE 1/16, GATE 1/8, CRUSH,
PHONE, SWEEP, DIVE, SCATTER, OCT UP, OCT DOWN, FIFTH, WOBBLE, ROLL, DRUM CUT, FILL.
Knob 1 = MOMENT / LATCH (latched pads stay on).

GENERATIVE RHYTHM (ARP)
RHYTHM A: TEMPO (40-240 BPM), PATTERN (EUCLID / PROB / EUC+PROB), STEPS 1-16, HITS;
  with EDIT: ROTATE, PROB, GATE, SWING.
RHYTHM B: polymetric lane B (steps, hits, rotate, note); with EDIT: STYLE, DIVISION, DIRECTION, RATCHET.
RHYTHM C: JUMP POS, JUMP FIL, ACCENT, EVOLVE; with EDIT: NOTES, RATCHET PROB.
Styles: FOUR, TECHNO, BROKEN, POLY, SHUFFLE, BURST, SPARSE, CHAOS.
GLO with EDIT: NOTES (CYCLE / RANDOM / WALK pentatonic) and EVOLVE (pattern mutates at the end of each bar).
Notes come from held keys; with no key held it plays C3. The arpeggiator is bypassed while the generator is on.

DRUMS (PLAY)
DRUM A: KIT (HOUSE, TECHNO, DUB, BROKEN, TRAP, BREAK, ELECTRO, MINIMAL), LEVEL, TUNE, DECAY;
  with EDIT: DENSITY, FILL, REV SEND, DUCK.
DRUM B: mix of KICK, SNARE, CLAP, CHAT, OHAT, PERC, plus DRIVE and SWING.
Synthesized drums: swept kick, snare, clap, metallic hats, FM perc. They follow the generator TEMPO and SWING.
Sidechain: the kick ducks the grains.

VOICE (REC)
VOICE: voice select, SPEED (down to ~10x slower), PITCH, LEVEL; with EDIT: LANGUAGE (ITALIANO / ENGLISH),
  TO GRAIN (NO DIRECT / GRAINS / BOTH: feeds the voice into the granular buffer), TRIGGER, FORMANT.
Voices: MAN, WOMAN, CHILD, GIANT, ROBOT, WHISPER, ALIEN, CHOIR.
TRIGGER: LOOP / SYLLABLE / WORD (one syllable or word per note or rhythm hit).
TEXT: CURSOR, CHAR, LENGTH, PHRASE; with EDIT: knob 1 right = insert, left = delete; MIX (GRAINS+VOX / VOX ONLY).
Formant speech synthesis, max 40 characters, no accents. English pronunciation uses approximate rules.

SCREEN
Asteroids-style vector display: the wavetable is a polyline, grains are rotating asteroids, the ship sits on
POSITION and fires on rhythm hits, flying saucers are the voice formants, rhythm lanes are small ships,
6 drum tracks. Footer: AUD us (audio block time, limit about 2900) and LATE.
LATE shows only if an audio deadline was missed in the last ~2 seconds.
If LATE appears often with everything on (delay + drums + many voices), use the lite build.

LIMITS
Not measured on hardware by the author for CPU load; check AUD us and LATE on your unit.

CREDITS AND LICENSES
GRANULAR-1 code: GPL-3.0 (c) P#.
Built on fm1-rust, MIT, (c) 2026 FM-1 Rust Developers: https://github.com/fm1-rust/fm1-rust
