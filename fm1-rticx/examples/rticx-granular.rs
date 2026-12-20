//! FM-1 Granular: synth granulare polifonico in stile Evil Pet.
//! Tasti = note. HOME = grani, SEL = opzioni, FX = filtro/saturator/reverb, ENV = ADSR,
//! LFO = 3 LFO, GLO = globali, EDIT (tenuto) = secondo livello delle manopole,
//! SEQ (tenuto) + manopola = assegna l'LFO scelto, ARP, PLAY = voce manuale, SAVE, REC = fase.
//! Tieni premuti entrambi i tasti ottava per due secondi per tornare in download USB.
#![allow(missing_docs, reason = "RTICX generates task traits and initialisers.")]
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(any(target_os = "none", test))]
#[allow(dead_code, reason = "Il modulo condiviso ha anche gli step di fase per gli esempi con oscillatori.")]
#[path = "common/pitch.rs"]
mod pitch;
#[cfg(any(target_os = "none", test))]
#[path = "common/timing.rs"]
mod timing;
#[cfg(any(target_os = "none", test))]
#[path = "rticx-granular/ui.rs"]
mod ui;
#[cfg(any(target_os = "none", test))]
#[path = "rticx-granular/scope.rs"]
mod scope;

#[cfg(target_os = "none")]
#[fm1_rticx::app(dispatchers = [SOFT0, SOFT1])]
mod app {
    use crate::{
        scope::{H, Scope, STRIP, View, W},
        timing::{PanelReport, PanelTiming, TimingFooter},
        ui::{Bank, DrumView, Engine, GenView, Glue, FACTORY, KEYS, PAGE_GRAIN2, PAGE_LAUNCH, PAGE_SAMPLE, PAGE_TEXT, PAGE_TITLES, REVERB, Slot, Ui, DRUM_KITS},
    };
    use fm1_audio::{MasterLevel, Output as AudioOutput, Stats};
    use fm1_controls::TapHold;
    use fm1_graphics::{TextGrid, palette};
    use fm1_rticx::bsp::Cpu0;
    use fm1_rticx::{
        bsp::{
            Board,
            display::{DisplayPort, SIZE, SpiClock},
            enter_download_mode,
            power::{Power, WatchdogTimeout},
            panel::{
                Button, Encoder, Event, Leds, PianoKey, PlayLedState, Scan, Switch, TouchControls,
            },
            time::{Timers, cycles, ticks},
        },
        time::{Clock, ExtU32, Timebase, Timer5},
    };
    use granular_core::engine::{Dot, NP};
    use granular_core::fx::pf;
    use granular_core::speech::{SpeechView, TEXT_LEN};
    use static_cell::StaticCell;
    use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
    #[cfg(feature = "hub")]
    use fm1_rticx::time::{DeadlineClock, DeadlineDuration};
    #[cfg(feature = "hub")]
    use fm1_rticx::bsp::{
        storage::StoragePort,
        usb_midi::{Identity, MidiDevice, PacketBuffer, update::FirmwareUpdate},
    };

    #[cfg(feature = "hub")]
    type HubUsb = MidiDevice;
    #[cfg(not(feature = "hub"))]
    type HubUsb = fm1_rticx::bsp::panel::Controls; // segnaposto mai costruito
    #[cfg(feature = "hub")]
    type HubFlash = StoragePort;
    #[cfg(not(feature = "hub"))]
    type HubFlash = fm1_rticx::bsp::panel::Controls; // segnaposto mai costruito

    /// Avvia USB-MIDI con aggiornamento firmware (solo build hub). Fuori da `init` per non gonfiarne lo stack.
    #[cfg(feature = "hub")]
    #[inline(never)]
    fn hub_start(board: &Board) -> (Option<Cpu0<HubUsb>>, Option<Cpu0<HubFlash>>) {
        // USB-MIDI solo sul silicio misurato (0x6f01).
        let usb = if fm1_rticx::bsp::identity::chip_id() == Some(0x6f01) {
            board.take_usb().map(|port| {
                // SAFETY: stesso profilo DMA misurato dell'esempio firmware-update del BSP; il
                // motore di copia e USB0 restano dedicati a questa porta fino al reset.
                unsafe {
                    port.into_midi_with_dma_copy(Identity {
                        vendor_id: 0x1209,
                        product_id: 1,
                        manufacturer: "P#",
                        product: "FM-1 GRANULAR-1",
                    })
                }
            })
        } else {
            None
        };
        (usb.map(Cpu0::from), board.take_storage().map(Cpu0::from))
    }
    #[cfg(not(feature = "hub"))]
    fn hub_start(_: &Board) -> (Option<Cpu0<HubUsb>>, Option<Cpu0<HubFlash>>) {
        (None, None)
    }

    /// 0 = normale, 1 = aggiornamento USB in corso (audio fermo), 2 = aggiornamento fallito.
    static UPDATE: AtomicU8 = AtomicU8::new(0);
    /// Impostato da Audio quando il DMA e' stato rilasciato (prima di installare).
    static AUDIO_OFF: AtomicU8 = AtomicU8::new(0);
    /// Il task di disegno e' nel ciclo principale (il watchdog lo controlla solo da quel momento).
    static DRAW_RUN: AtomicBool = AtomicBool::new(false);
    /// Contatore incrementato a ogni giro del disegno: il watchdog si nutre solo se avanza.
    static HEARTBEAT: AtomicU32 = AtomicU32::new(0);
    /// Causa dell'ultimo reset: 0 accensione, 1 watchdog, 2 software/panic.
    static RESET_KIND: AtomicU8 = AtomicU8::new(0);
    /// Passo corrente della batteria (bit 7 = batteria in marcia), per il LED START.
    static BEAT: AtomicU8 = AtomicU8::new(0);

    #[derive(Clone, Copy, Debug)]
    pub struct State {
        held: u32,
        velocity: [u8; KEYS],
        pressure: u8,
        ui: Ui,
        master: Option<MasterLevel>,
        panel: PanelReport,
    }

    /// Dati che il motore audio passa al disegno.
    #[derive(Clone, Copy, Debug)]
    pub struct Telemetry {
        dots: [Dot; 24],
        n: u8,
        peak: i32,
        lfo: [i32; 3],
        eff: [u16; NP],
        grains: u8,
        voices: u8,
        rhythm: GenView,
        speech: SpeechView,
        drum: DrumView,
    }

    impl Telemetry {
        const fn new() -> Self {
            Telemetry {
                dots: [Dot { x: 0, y: 0, age: 0 }; 24],
                n: 0,
                peak: 0,
                lfo: [0; 3],
                eff: [0; NP],
                grains: 0,
                voices: 0,
                rhythm: GenView { on: false, steps: 16, pos: 0, mask: 0, hit: false, steps_b: 0, pos_b: 0, mask_b: 0 },
                speech: SpeechView { on: false, f: [0; 3], amp: 0, pos: 0 },
                drum: DrumView { on: false, step: 0, kit: 0, hit: 0, perf: 0 },
            }
        }
    }

    impl State {
        fn new() -> Self {
            State {
                held: 0,
                velocity: [0; KEYS],
                pressure: 0,
                ui: Ui::default(),
                master: None,
                panel: PanelReport::default(),
            }
        }

        fn update(
            &mut self,
            scan: &Scan,
            bank: &mut Bank,
            velocity_of: impl Fn(PianoKey) -> u8,
            pressure: Option<u8>,
            both: &mut bool,
        ) {
            for event in scan.events() {
                match event {
                    Event::Pressed(Switch::Piano(key)) => {
                        self.held |= 1 << key.index();
                        self.velocity[usize::from(key.index())] = velocity_of(key);
                    }
                    Event::Released(Switch::Piano(key)) => {
                        self.held &= !(1 << key.index());
                    }
                    Event::Released(Switch::Button(b @ (Button::OctaveDown | Button::OctaveUp))) => {
                        // Con entrambi premuti si sta chiedendo il download USB: niente cambio ottava.
                        if !*both && !scan.is_down(Button::OctaveDown) && !scan.is_down(Button::OctaveUp) {
                            self.ui.shift_octave(if b == Button::OctaveUp { 1 } else { -1 });
                        }
                    }
                    Event::Pressed(Switch::Button(b)) => match b {
                        Button::Home => {
                            if scan.is_down(Button::Edit) {
                                self.ui.toggle_play();
                            } else {
                                self.ui.set_page(0);
                            }
                        }
                        Button::Sel => self.ui.set_page(1),
                        Button::Fx => self.ui.button_fx(),
                        Button::Env => self.ui.set_page(5),
                        Button::Lfo => self.ui.button_lfo(),
                        Button::Glo => self.ui.button_glo(),
                        Button::Save => self.ui.save(bank),
                        Button::Arp => self.ui.button_arp(scan.is_down(Button::Edit)),
                        Button::Play => {
                            if scan.is_down(Button::Edit) {
                                self.ui.button_run_pages();
                            } else {
                                self.ui.button_start();
                            }
                        }
                        Button::Rec => self.ui.button_voice(scan.is_down(Button::Edit)),
                        _ => {}
                    },
                    Event::Turned { encoder: Encoder::Select, detents } => self.ui.turn_page(detents),
                    Event::Turned { encoder: Encoder::Presets, detents } => self.ui.turn_preset(detents, bank),
                    Event::Turned { encoder: Encoder::Algorithm, detents } => self.ui.turn_kind(detents),
                    Event::MasterChanged(Some(level)) => self.master = Some(level),
                    _ => {}
                }
            }
            self.ui.turn_knobs(scan.knob_deltas(), scan.is_down(Button::Edit), scan.is_down(Button::Seq));
            if let Some(p) = pressure {
                self.pressure = p;
            }
            if self.held == 0 {
                self.pressure = 0;
            }
            let both_now = scan.is_down(Button::OctaveDown) && scan.is_down(Button::OctaveUp);
            if both_now {
                *both = true;
            } else if !scan.is_down(Button::OctaveDown) && !scan.is_down(Button::OctaveUp) {
                *both = false;
            }
        }
    }

    /// Quello che serve al Panel per accendere le spie dei pulsanti.
    #[derive(Clone, Copy)]
    struct LampView {
        page: u8,
        gen_on: bool,
        arm_gen: bool,
        v_on: bool,
        arm_voice: bool,
        user_slot: bool,
        octave: i8,
    }

    impl LampView {
        fn of(ui: &Ui) -> Self {
            LampView {
                page: ui.page,
                gen_on: ui.live.gen_on,
                arm_gen: ui.live.arm_gen,
                v_on: ui.live.v_on,
                arm_voice: ui.live.arm_voice,
                user_slot: ui.preset >= FACTORY,
                octave: ui.live.octave,
            }
        }
    }

    #[shared]
    struct Shared {
        state: State,
        audio_stats: Stats,
        tel: Telemetry,
        modifiers: (bool, bool),
        bank: &'static mut Bank,
    }

    #[init]
    fn init() -> (Shared, TaskInits) {
        static ENGINE: StaticCell<Engine> = StaticCell::new();
        static BANK: StaticCell<Bank> = StaticCell::new();
        static SCOPE: StaticCell<Scope> = StaticCell::new();
        static STRIP_BUF: StaticCell<[u8; W * STRIP * 2]> = StaticCell::new();
        #[allow(unused_mut)]
        let mut board = Board::take().expect("CPU0 board");
        // watchdog: se audio o disegno si fermano per piu' di 4 s il chip si riavvia da solo
        let mut power = board.take_power().expect("P33 bridge");
        let cause = power.reset_cause();
        RESET_KIND.store(if cause.watchdog() == Some(true) { 1 } else if cause.software() == Some(true) { 2 } else { 0 }, Relaxed);
        let wd_armed = power.arm_watchdog(WatchdogTimeout::Sec4).is_ok();
        let (hub_usb, hub_flash) = hub_start(&board);
        let controls = board.panel.into_touch_controls();
        let audio_output = AudioOutput::start(board.audio).expect("audio clock");
        // Allarme a risoluzione fine per il polling USB ogni millisecondo (il tick di Clock e' 100 Hz).
        #[cfg(feature = "hub")]
        DeadlineClock::start::<3>(board.timers.take_alarm().expect("one TIMER2 alarm"));
        let timer = Clock::start(board.timers.with_panel_scan_rate());
        // Costruito sul posto nella SRAM statica: sorgente ed effetti non passano dallo stack.
        let engine = Engine::init_in_place(ENGINE.uninit(), 0x00C0_FFEE);
        engine.set_reverb_enabled(REVERB);
        let scope = SCOPE.init_with(Scope::new);
        let strip_slot = STRIP_BUF.uninit();
        // SAFETY: un array di u8 e' valido a zero; si azzera sul posto per non passare dallo stack.
        let strip = unsafe {
            core::ptr::write_bytes(strip_slot.as_mut_ptr(), 0, 1);
            strip_slot.assume_init_mut()
        };
        (
            Shared {
                state: State::new(),
                audio_stats: Stats::default(),
                tel: Telemetry::new(),
                modifiers: (false, false),
                bank: Bank::init_in_place(BANK.uninit()),
            },
            TaskInits {
                panel: Panel {
                    controls: controls.into(),
                    timer,
                    timing: PanelTiming::default(),
                    lit: 0,
                    leds: Leds::default(),
                    octave_hold: TapHold::new(2 * Timers::TICK_HZ + 1),
                    both: false,
                },
                hub: Hub { device: hub_usb, flash: hub_flash },
                audio: Audio {
                    output: Some(audio_output),
                    engine,
                    glue: Glue::default(),
                    shed: 0,
                    calm: 0,
                    power: power.into(),
                    wd_armed,
                    wd_div: 0,
                    wd_beat: 0,
                },
                draw: Draw {
                    port: Some(board.display.into()),
                    scope,
                    strip,
                },
            },
        )
    }

    #[post_init]
    fn start() {
        Draw::spawn(()).expect("one screen task");
        Hub::spawn(()).expect("one USB task");
    }

    // Priorita' 4: la scansione del pannello resta regolare anche con il motore sotto carico.
    #[task(binds = TIMER5, priority = 4, shared = [state, modifiers, bank])]
    struct Panel {
        controls: Cpu0<TouchControls>,
        timer: Timer5,
        timing: PanelTiming,
        lit: u32,
        leds: Leds,
        octave_hold: TapHold,
        both: bool,
    }
    impl RticTask for Panel {
        fn exec(&mut self) {
            let started = cycles();
            let home = self.scan();
            if let Some(report) = self.timing.record(started, cycles(), home) {
                self.shared().state.lock(|s| s.panel = report);
            }
        }
    }

    impl Panel {
        fn scan(&mut self) -> Option<bool> {
            self.timer.on_interrupt();
            let (scan, touch) = self.controls.scan(&self.leds)?;
            let mut both = self.both;
            let pressure = touch.pressure_changes().last().map(|(_, p)| p);
            let (held, running, lamps) = self.shared().state.lock(|state| {
                self.shared().bank.lock(|bank| {
                    state.update(
                        &scan,
                        &mut **bank,
                        |key| touch.velocity(key).unwrap_or(100).max(1),
                        pressure,
                        &mut both,
                    );
                });
                (state.held, state.ui.running(), LampView::of(&state.ui))
            });
            self.both = both;
            self.shared()
                .modifiers
                .lock(|m| *m = (scan.is_down(Button::Edit), scan.is_down(Button::Seq)));
            if held != self.lit {
                for key in PianoKey::all() {
                    self.leds.set(key, held & (1 << key.index()) != 0);
                }
                self.lit = held;
            }
            // spie degli altri pulsanti: pagina attiva, funzioni armate o in marcia (lampeggio lento = armato)
            let slow = (ticks() / (Timers::TICK_HZ / 2).max(1)) & 1 == 0;
            let (edit, seq) = (scan.is_down(Button::Edit), scan.is_down(Button::Seq));
            self.leds.set(Button::Home, lamps.page == 0);
            self.leds.set(Button::Sel, lamps.page == 1 || lamps.page == PAGE_GRAIN2 || lamps.page == PAGE_SAMPLE);
            self.leds.set(Button::Fx, matches!(lamps.page, 2 | 3 | 4 | 15 | 16));
            self.leds.set(Button::Env, lamps.page == 5);
            self.leds.set(Button::Lfo, (6..9).contains(&lamps.page));
            self.leds.set(Button::Glo, lamps.page == 9 || (lamps.page == PAGE_LAUNCH && slow));
            self.leds.set(Button::Arp, lamps.gen_on || (lamps.arm_gen && slow) || (10..13).contains(&lamps.page));
            self.leds.set(Button::Rec, lamps.v_on || (lamps.arm_voice && slow) || lamps.page == 13 || lamps.page == 14);
            self.leds.set(Button::Edit, edit);
            self.leds.set(Button::Seq, seq);
            self.leds.set(Button::Save, lamps.user_slot);
            self.leds.set(Button::OctaveDown, lamps.octave < 0);
            self.leds.set(Button::OctaveUp, lamps.octave > 0);
            // START/STOP: verde = in marcia (lampeggia arancio sul quarto), rosso = fermo
            let beat = BEAT.load(Relaxed);
            self.leds.set_play(if running {
                if beat & 0x80 != 0 && (beat & 0x0F) % 4 == 0 { PlayLedState::Both } else { PlayLedState::Green }
            } else {
                PlayLedState::Red
            });
            let octaves = scan.is_down(Button::OctaveDown) && scan.is_down(Button::OctaveUp);
            if self.octave_hold.update_level(octaves, ticks()) {
                enter_download_mode();
            }
            Some(scan.is_down(Button::Home))
        }
    }

    #[task(binds = ALNK0, priority = 3, shared = [state, audio_stats, tel])]
    struct Audio {
        output: Option<AudioOutput>,
        engine: &'static mut Engine,
        glue: Glue,
        /// Livello di riduzione del carico (0..3) e contatore di calma.
        shed: u8,
        calm: u16,
        power: Cpu0<Power>,
        wd_armed: bool,
        wd_div: u16,
        wd_beat: u32,
    }
    impl RticTask for Audio {
        fn exec(&mut self) {
            if UPDATE.load(Relaxed) != 0 {
                if self.wd_armed {
                    // l'installazione dura piu' del timeout: il watchdog va spento prima
                    let _ = self.power.disarm_watchdog();
                    self.wd_armed = false;
                }
                // Aggiornamento USB: libera ALNK0 (il drop ferma il DMA) e smetti di renderizzare.
                self.output = None;
                AUDIO_OFF.store(1, Relaxed);
                return;
            }
            if self.output.is_none() {
                return;
            }
            if self.wd_armed {
                self.wd_div += 1;
                if self.wd_div >= 100 {
                    self.wd_div = 0;
                    let beat = HEARTBEAT.load(Relaxed);
                    if beat != self.wd_beat || !DRAW_RUN.load(Relaxed) {
                        self.wd_beat = beat;
                        let _ = self.power.feed_watchdog();
                    }
                }
            }
            let started = cycles();
            let (held, velocity, live, pressure, master) = self
                .shared()
                .state
                .lock(|s| (s.held, s.velocity, s.ui.live, s.pressure, s.master));
            self.glue.apply(self.engine, held, &velocity, &live, pressure);
            let result = self
                .output
                .as_mut()
                .expect("audio output")
                .render(master.unwrap_or(MasterLevel::MIN), |block| {
                    self.engine.render(block);
                });
            let refill_ended = cycles();
            // protezione dal sovraccarico: budget del blocco ~69600 cicli (2,9 ms a 24 cicli/us)
            let used = refill_ended.wrapping_sub(started);
            if used > 34_000 {
                self.shed = (self.shed + 1).min(3);
                self.calm = 0;
            } else if used < 22_000 && self.shed > 0 {
                self.calm += 1;
                if self.calm > 300 {
                    self.shed -= 1;
                    self.calm = 0;
                }
            }
            self.engine.set_shed(self.shed);
            self.shared()
                .audio_stats
                .lock(|stats| stats.record_with_refill(started, refill_ended, result));
            let engine = &*self.engine;
            let gv = self.glue.gen_view(&live);
            let sv = engine.speech_view();
            let dv = self.glue.drum_view(&live, engine.drum_active());
            BEAT.store(dv.step | if dv.on { 0x80 } else { 0 }, Relaxed);
            self.shared().tel.lock(|t| {
                t.n = engine.dots(&mut t.dots) as u8;
                t.peak = engine.peak();
                t.lfo = engine.lfo_values();
                t.eff = *engine.effective();
                t.grains = engine.active_grains() as u8;
                t.voices = engine.active_voices() as u8;
                t.rhythm = gv;
                t.speech = sv;
                t.drum = dv;
            });
        }
    }

    #[async_task(priority = 2)]
    struct Hub {
        device: Option<Cpu0<HubUsb>>,
        flash: Option<Cpu0<HubFlash>>,
    }

    impl RticAsyncTask for Hub {
        type SpawnInput = ();

        async fn exec(&mut self, (): ()) {
            #[cfg(not(feature = "hub"))]
            {
                return;
            }
            #[cfg(feature = "hub")]
            self.run().await;
        }
    }

    impl Hub {
        #[cfg(feature = "hub")]
        async fn run(&mut self) {
            let (Some(mut usb), Some(mut flash)) = (self.device.take(), self.flash.take()) else {
                return;
            };
            let mut service = FirmwareUpdate::new();
            let mut rx = PacketBuffer::default();
            loop {
                usb.poll();
                let received = usb.receive(&mut rx);
                if service.service(&mut usb, received) {
                    // Ferma l'audio e lascia al disegno il tempo di mostrare il messaggio.
                    UPDATE.store(1, Relaxed);
                    // attendi la conferma che ALNK0/DMA sia fermo (max 2 s), poi lascia finire il disegno
                    for _ in 0..200 {
                        if AUDIO_OFF.load(Relaxed) != 0 {
                            break;
                        }
                        Clock::delay(10.millis()).await;
                    }
                    Clock::delay(500.millis()).await;
                    // SAFETY: l'host collegato ha chiesto l'installazione; audio fermo (ALNK0 rilasciato),
                    // CPU0 e' l'unico core, nessun altro uso di flash o DMA XIP, area di staging libera
                    // come richiede il layout fm1-storage.x.
                    let _ = unsafe { service.install(&mut usb, &mut flash, || {}) };
                    // Se si torna qui l'installazione e' fallita: l'audio non riparte, serve un riavvio.
                    UPDATE.store(2, Relaxed);
                    loop {
                        Clock::delay(1000.millis()).await;
                    }
                }
                // USB va servito circa ogni millisecondo; Clock ha tick a 100 Hz, quindi serve l'allarme fine.
                DeadlineClock::delay(DeadlineDuration::from_millis(1)).await;
            }
        }
    }

    #[async_task(priority = 1, shared = [state, audio_stats, tel, modifiers, bank])]
    struct Draw {
        port: Option<Cpu0<DisplayPort>>,
        scope: &'static mut Scope,
        strip: &'static mut [u8; W * STRIP * 2],
    }

    impl RticAsyncTask for Draw {
        type SpawnInput = ();

        async fn exec(&mut self, (): ()) {
            let Some(port) = self.port.take() else { return };
            let Ok(mut display) = port.into_inner().init_with_clock(SpiClock::Div1) else {
                return;
            };
            let mut screen = TextGrid::new();
            let mut footer = TimingFooter::default();
            if display.fill_rect(0, 0, SIZE, SIZE, 0).is_err() {
                return;
            }
            // schermata iniziale: nome e crediti
            screen.text(5, 4, b"GRANULAR-1", palette::CYAN);
            screen.text(0, 6, b"POLYPHONIC GRANULAR", palette::WHITE);
            screen.text(7, 8, b"BY P#", palette::AMBER);
            screen.text(6, 10, b"GPL-3.0", palette::MUTED);
            screen.text(1, 12, b"BASED ON FM1 RUST", palette::MUTED);
            match RESET_KIND.load(Relaxed) {
                1 => screen.text(3, 14, b"AFTER WATCHDOG RESET", palette::RED),
                2 => screen.text(3, 14, b"AFTER SOFT RESET", palette::AMBER),
                _ => {}
            }
            if screen.paint(&mut display).is_err() {
                return;
            }
            Clock::delay(2500.millis()).await;
            let _ = display.fill_rect(0, 0, SIZE, SIZE, 0);
            for r in 0..15 {
                screen.text(0, r, b"                    ", palette::WHITE);
            }
            screen.invalidate();
            DRAW_RUN.store(true, Relaxed);
            let mut frame = 0u16;
            let mut was_text = false;
            let mut saves = 0u8;
            let mut saved_frames = 0u8;
            let mut late_seen = 0u32;
            let mut late_frames = 0u8;
            loop {
                HEARTBEAT.fetch_add(1, Relaxed);
                let upd = UPDATE.load(Relaxed);
                if upd != 0 {
                    screen.text(0, 0, b"                    ", palette::WHITE);
                    for r in 1..15 {
                        screen.text(0, r, b"                    ", palette::WHITE);
                    }
                    screen.text(3, 6, if upd == 1 { b"UPDATING FIRMWARE" } else { b"UPDATE FAILED    " }, if upd == 1 { palette::AMBER } else { palette::RED });
                    if upd == 1 {
                        screen.text(3, 8, b"DO NOT POWER OFF", palette::WHITE);
                    } else {
                        screen.text(3, 8, b"REPOWER THE UNIT", palette::WHITE);
                    }
                    let _ = display.fill_rect(0, 16, SIZE, 96, 0);
                    let _ = screen.paint(&mut display);
                    Clock::delay(100.millis()).await;
                    continue;
                }
                let state = self.shared().state.lock(|s| *s);
                let tel = self.shared().tel.lock(|t| *t);
                let mods = self.shared().modifiers.lock(|m| *m);
                let bank = self.shared().bank.lock(|b| **b);
                let stats = self.shared().audio_stats.lock(|stats| *stats);
                if state.ui.saves != saves {
                    saves = state.ui.saves;
                    saved_frames = 40;
                }
                saved_frames = saved_frames.saturating_sub(1);
                // LATE solo se ci sono state mancate recenti (altrimenti resterebbe acceso per sempre)
                if stats.overruns != late_seen {
                    late_seen = stats.overruns;
                    late_frames = 60;
                }
                late_frames = late_frames.saturating_sub(1);
                frame = frame.wrapping_add(1);
                let text_page = state.ui.page == PAGE_TEXT;
                if text_page && !was_text {
                    screen.invalidate_rect(0..TextGrid::COLUMNS, 7..9);
                }
                was_text = text_page;
                let timing = footer.draw(&mut screen, state.panel, &stats);
                draw_text(&mut screen, &state, &bank, &tel, mods, saved_frames > 0, timing);
                if !timing {
                    screen.text(0, 14, b"AUD", palette::MUTED);
                    screen.number(4, 14, 4, stats.peak_ticks.div_ceil(24), palette::WHITE);
                    screen.text(9, 14, b"US", palette::MUTED);
                    if let Some(level) = state.master {
                        screen.number(16, 14, 4, u32::from(level.raw()), palette::MUTED);
                    }
                    screen.text(12, 14, if late_frames > 0 { b"LATE" } else { b"    " }, palette::RED);
                }
                if screen.paint(&mut display).is_err() {
                    // errore SPI: il driver resta bloccato finche' non lo si riavvia
                    let _ = display.recover(SpiClock::Div1);
                    screen.invalidate();
                    Clock::delay(30.millis()).await;
                    continue;
                }
                // forma d'onda + grani
                self.scope.set_source(state.ui.live.kind);
                let lfo_active = [0, 1, 2].map(|l| state.ui.live.params.depth[l].iter().any(|d| *d != 0));
                let view = View {
                    eff: &tel.eff,
                    dots: &tel.dots[..usize::from(tel.n).min(tel.dots.len())],
                    peak: tel.peak,
                    lfo: tel.lfo,
                    lfo_active,
                    rhythm: tel.rhythm,
                    frame,
                    speech: tel.speech,
                    drum: tel.drum,
                    voices: u8::from(tel.n > 0),
                    running: state.ui.running(),
                };
                self.scope.tick(&view);
                let rows = H / STRIP;
                let mut failed = false;
                for row in 0..rows {
                    self.scope.strip(row, &view, self.strip);
                    if display
                        .write_rect_buffered(0, 16 + (row * STRIP) as u16, W as u16, STRIP as u16, self.strip)
                        .is_err()
                    {
                        failed = true;
                        break;
                    }
                }
                if failed || display.flush().is_err() {
                    let _ = display.recover(SpiClock::Div1);
                    screen.invalidate();
                    Clock::delay(30.millis()).await;
                    continue;
                }
                Clock::delay(10.millis()).await;
            }
        }
    }

    fn draw_text(screen: &mut TextGrid, state: &State, bank: &Bank, tel: &Telemetry, (shift, assign): (bool, bool), saved: bool, timing: bool) {
        let ui = &state.ui;
        let name = ui.preset_name(bank);
        screen.text(0, 0, name, palette::WHITE);
        if saved {
            screen.text(9, 0, b"SAVED   ", palette::GREEN);
        } else {
            screen.text(9, 0, PAGE_TITLES[usize::from(ui.page)], palette::CYAN);
        }
        screen.text(18, 0, if assign { b"AS" } else if shift { b"SH" } else { b"  " }, if assign { palette::AMBER } else { palette::GREEN });
        if ui.page == PAGE_TEXT {
            for i in 0..TEXT_LEN {
                let ch = ui.live.text[i];
                let len = usize::from(ui.live.text_len);
                let at_cursor = i == usize::from(ui.cursor);
                let speaking = tel.speech.on && usize::from(tel.speech.pos) == i && i < len;
                let (c, ink) = if at_cursor {
                    (if ch == b' ' { b'#' } else { ch }, palette::AMBER)
                } else if speaking {
                    (ch, palette::GREEN)
                } else if i < len {
                    (ch, palette::WHITE)
                } else {
                    (b' ', palette::MUTED)
                };
                screen.text(i % 20, 7 + i / 20, [c], ink);
            }
        }
        if ui.page != PAGE_TEXT {
            // righe 7-8: stato batteria, pad attivi
            let mut l7 = [b' '; 20];
            let mut l8 = [b' '; 20];
            let put = |dst: &mut [u8; 20], at: usize, t: &[u8]| {
                for (i, c) in t.iter().enumerate() {
                    if at + i < 20 {
                        dst[at + i] = *c;
                    }
                }
            };
            let perf = tel.drum.perf;
            if ui.page == PAGE_LAUNCH {
                let mut shown = 0;
                for i in 0..pf::COUNT {
                    if perf & (1 << i) != 0 && shown < 2 {
                        put(if shown == 0 { &mut l7 } else { &mut l8 }, 2, pf::NAMES[i].as_bytes());
                        shown += 1;
                    }
                }
                if shown == 0 {
                    put(&mut l7, 2, b"KEYS ARE FX PADS");
                    put(&mut l8, 2, if ui.live.latch { b"LATCH MODE" } else { b"HOLD A KEY" });
                }
                screen.text(0, 7, l7, if perf != 0 { palette::AMBER } else { palette::MUTED });
                screen.text(0, 8, l8, if perf != 0 { palette::AMBER } else { palette::MUTED });
            } else {
                put(&mut l7, 0, if ui.live.drum_on { b"DRUM ON " } else { b"DRUM OFF" });
                put(&mut l7, 9, DRUM_KITS[usize::from(ui.live.drum_kit) % DRUM_KITS.len()].as_bytes());
                screen.text(0, 7, l7, if ui.live.drum_on { palette::GREEN } else { palette::MUTED });
                screen.number(17, 7, 2, u32::from(tel.drum.step) + 1, if ui.live.drum_on { palette::WHITE } else { palette::MUTED });
                let letters = *b"K S C H O P";
                for (i, ch) in letters.iter().enumerate() {
                    l8[i] = *ch;
                }
                if perf != 0 {
                    let mut first = 0;
                    while first < pf::COUNT && perf & (1 << first) == 0 {
                        first += 1;
                    }
                    if first < pf::COUNT {
                        put(&mut l8, 12, pf::NAMES[first].as_bytes());
                    }
                }
                screen.text(0, 8, l8, palette::MUTED);
                for v in 0..6usize {
                    if tel.drum.hit & (1 << v) != 0 {
                        screen.text(v * 2, 8, [letters[v * 2]], palette::AMBER);
                    }
                }
            }
        }
        let first = if timing { 3 } else { 0 };
        for k in first..4 {
            let row = 9 + k;
            let n = ui.name_of(k, shift);
            let ink = if shift { palette::CYAN } else { palette::WHITE };
            screen.text(0, row, n, ink);
            screen.text(8, row, [b' '; 12], palette::MUTED);
            match ui.slot(k, shift) {
                Slot::None => {}
                Slot::C(ch) => screen.text(9, row, ui.choice_text(ch).as_bytes(), palette::AMBER),
                _ => {
                    if assign {
                        if let Some(d) = ui.depth_of(k, shift) {
                            screen.text(9, row, b"LFO", palette::AMBER);
                            screen.number(12, row, 1, u32::from(ui.lfo_sel) + 1, palette::AMBER);
                            screen.signed_number(14, row, 4, d * 100 / 32_767, palette::AMBER);
                            continue;
                        }
                    }
                    if ui.slot(k, shift) == Slot::Gen(0) {
                        screen.text(9, row, b"BPM", palette::MUTED);
                        screen.number(13, row, 4, ui.bpm(), palette::AMBER);
                        continue;
                    }
                    let pct = u32::from(ui.knob_percent(k, shift).unwrap_or(0));
                    let mut bar = [b'-'; 5];
                    for (i, c) in bar.iter_mut().enumerate() {
                        if pct * 5 > (i as u32) * 100 + 8 {
                            *c = b'#';
                        }
                    }
                    screen.text(9, row, bar, palette::GREEN);
                    screen.number(14, row, 3, pct, palette::WHITE);
                    screen.text(17, row, ui.lfo_marks(k, shift), palette::AMBER);
                }
            }
        }
        if !timing {
            screen.text(0, 13, b"OCT", palette::MUTED);
            screen.signed_number(3, 13, 2, i32::from(ui.live.octave), palette::WHITE);
            screen.text(6, 13, b"G", palette::MUTED);
            screen.number(7, 13, 2, u32::from(tel.grains), palette::GREEN);
            screen.text(10, 13, b"V", palette::MUTED);
            screen.number(11, 13, 1, u32::from(tel.voices), palette::GREEN);
            screen.text(13, 13, b"PL", if ui.live.play { palette::GREEN } else { palette::MUTED });
            screen.text(16, 13, b"VX", if ui.live.v_on { palette::CYAN } else { palette::MUTED });
            screen.text(18, 13, b"GN", if ui.live.gen_on { palette::AMBER } else if ui.live.arp_mode != 0 { palette::CYAN } else { palette::MUTED });
            
        }
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    // riavvia il firmware invece di restare bloccati in download mode
    fm1_rticx::bsp::reset_now()
}

#[cfg(not(target_os = "none"))]
fn main() {}
