# GRANULAR-1 v1.1 (FM-1_00000005)

- Glitch drum section: GLITCH sound set (clicks, sine pings, noise ticks) and kits CLICK A / CLICK B / PULSE (default).
- Drums can feed the granulator: TO GRAIN (DIRECT / GRAINS / BOTH) on the RUN page (EDIT layer, knob 4).
- Simpler voice page (SPEAK, phrase, voice, speed); language follows the phrase.
- START/STOP with colour LED; LEDs on the other buttons show page / enabled / running state.
- New presets BASIC (no effects, power-on default) and CLICKS. More granular parameters (timing, jitter, speed, direction,
  blend, freeze, sample range, glide, voice modes, LFO sync/fade, 19 LFO shapes, 6 reverb types).
- Stability: hardware watchdog (4 s) and restart on error instead of freezing; engine sleeps when idle, earlier automatic load shedding, display recovers after an SPI error.

# GRANULAR-1 v1.0 (previous) (FM-1_00000005)

Release asset: `GRANULAR-1-FM-1_00000005.fwsc` (full build, 12 grains / 8 voices, with the Firmware Hub update loader).

## Build it yourself
```sh
git clone https://github.com/hugelton/felucca-bsp   # contains the pinned loader commit
export FM1_FELUCCA_BSP=/path/to/felucca-bsp
export FM1_PRODUCT_ID=FM-1_00000005
export RUSTC=/path/to/pi32v2/rustc PI32V2_BIN=/path/to/pi32v2-llvm/bin
sh fm1/scripts/build-example.sh rticx-granular-hub
```
The package is written to `target/firmware/rticx-granular-hub.fwsc`.
Plain builds without the loader: `rticx-granular` (full) and `rticx-granular-lite`.

## Update loader sources and notices
- The package embeds the Felucca update loader (MPL-2.0), built from hugelton/felucca-bsp commit
  `1469240242ff4bd7a5d8b0fe4ea910cb3c894daa` plus the BSP changes in `fm1-cli/src/package/hub/loader.patch`.
- V15 boot-area notice: `fm1-cli/src/package/hub/NOTICE`; Apache-2.0 license: `fm1-cli/src/package/hub/LICENSE-APACHE`.

## How updating works
While running, the firmware answers the Firmware Hub identity query over USB-MIDI and can install another
firmware from the Hub. On install it stops the audio and shows UPDATING FIRMWARE on the screen.
If an install fails the screen shows UPDATE FAILED: power-cycle the unit.

## Test report
Release file `GRANULAR-1-FM-1_00000005.fwsc`, tested on one FM-1 by the author (P#):
- Installed from the stock V16 firmware: OK (boots, audio and display work).
- Hub page "Connect FM-1" detects the running firmware as FM-1_00000005: OK.
- Installed another firmware from the running app through the Hub (revert): OK.
- Installed this release from another custom firmware: OK.
- Silicon: chip ID 0x6f01 (the firmware enables USB only on this chip ID).
- Flash: the exact part was not read from the unit. The loader and the firmware accept both the Puya P25Q80 (0x856014)
  and the UC25HQ80 (0xB36014).

Known notes: USB is serviced every millisecond by a dedicated task; during an install the audio is stopped and
the screen shows UPDATING FIRMWARE. If an install fails the screen shows UPDATE FAILED: power-cycle the unit.
