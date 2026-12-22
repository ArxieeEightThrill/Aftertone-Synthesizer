// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

mod theme;
mod ui;
use aftertone_core::{synth::Macro, Bank, Engine, Patch};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, EguiState};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Saved {
    pub theme: u8,
    pub name: String,
    pub values: Vec<f32>,
    pub path: String,
    pub index: usize,
}

/// Jembatan antara GUI dan thread audio.
pub struct Shared {
    pub patch: Mutex<Patch>,
    pub edit: AtomicU32,
    pub load: AtomicU32,
    pub keys: AtomicU64,
    pub scope: [AtomicU32; 512],
    pub meter: [AtomicU32; 2],
    pub voices: AtomicU32,
}

#[derive(Params)]
pub struct P {
    #[persist = "editor"]
    editor: Arc<EguiState>,
    #[persist = "saved"]
    pub saved: Arc<RwLock<Saved>>,
    #[id = "vol"]
    pub volume: FloatParam,
    #[id = "cut"]
    pub cutoff: FloatParam,
    #[id = "res"]
    pub reso: FloatParam,
    #[id = "atk"]
    pub attack: FloatParam,
    #[id = "rel"]
    pub release: FloatParam,
}

impl Default for P {
    fn default() -> Self {
        let bi = |n: &str| {
            FloatParam::new(
                n,
                0.0,
                FloatRange::Linear {
                    min: -0.5,
                    max: 0.5,
                },
            )
        };
        P {
            editor: EguiState::from_size(1280, 840),
            saved: Default::default(),
            volume: FloatParam::new("Master", 0.8, FloatRange::Linear { min: 0.0, max: 1.0 }),
            cutoff: bi("Cutoff offset"),
            reso: bi("Resonance offset"),
            attack: bi("Attack offset"),
            release: bi("Release offset"),
        }
    }
}

pub struct Aftertone {
    params: Arc<P>,
    shared: Arc<Shared>,
    engine: Engine,
    seen: (u32, u32),
    keys: u64,
    scope_at: usize,
}

impl Default for Aftertone {
    fn default() -> Self {
        Aftertone {
            params: Default::default(),
            shared: Arc::new(Shared {
                patch: Mutex::new(Patch::init()),
                edit: AtomicU32::new(0),
                load: AtomicU32::new(0),
                keys: AtomicU64::new(0),
                scope: std::array::from_fn(|_| AtomicU32::new(0)),
                meter: Default::default(),
                voices: AtomicU32::new(0),
            }),
            engine: Engine::new(44100.0),
            seen: (0, 0),
            keys: 0,
            scope_at: 0,
        }
    }
}

impl Plugin for Aftertone {
    const NAME: &'static str = "Aftertone";
    const VENDOR: &'static str = "Arsiix";
    const URL: &'static str = "https://github.com/ArxieeEightThrill";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        let shared = self.shared.clone();
        create_egui_editor(
            self.params.editor.clone(),
            ui::State::new(params.clone(), shared.clone()),
            |_, _| {},
            |ctx, setter, state| ui::draw(ctx, setter, state),
        )
    }

    fn initialize(
        &mut self,
        _: &AudioIOLayout,
        config: &BufferConfig,
        _: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine = Engine::new(config.sample_rate);
        let saved = self.params.saved.read().clone();
        let mut patch = self.shared.patch.lock();
        if saved.values.len() == aftertone_core::NP {
            patch.p.copy_from_slice(&saved.values);
            patch.set_name(&saved.name);
        }
        self.engine.patch = *patch;
        true
    }

    fn reset(&mut self) {
        self.engine.panic();
        self.keys = 0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let version = (
            self.shared.edit.load(Relaxed),
            self.shared.load.load(Relaxed),
        );
        if version != self.seen {
            // try_lock: thread audio tidak pernah menunggu GUI
            if let Some(patch) = self.shared.patch.try_lock() {
                if version.1 != self.seen.1 {
                    self.engine.panic();
                    self.keys = 0;
                }
                self.engine.patch = *patch;
                self.seen = version;
            }
        }
        self.engine.bpm = context.transport().tempo.unwrap_or(120.0) as f32;
        let keys = self.shared.keys.load(Relaxed);
        let changed = keys ^ self.keys;
        for bit in 0..64 {
            if changed & (1 << bit) != 0 {
                if keys & (1 << bit) != 0 {
                    self.engine.note_on(36 + bit, 0.8);
                } else {
                    self.engine.note_off(36 + bit);
                }
            }
        }
        self.keys = keys;
        self.engine.macros = Macro {
            volume: self.params.volume.value(),
            cutoff: self.params.cutoff.value(),
            reso: self.params.reso.value(),
            attack: self.params.attack.value(),
            release: self.params.release.value(),
        };

        let total = buffer.samples();
        let output = buffer.as_slice();
        if output.len() < 2 {
            return ProcessStatus::Normal;
        }
        let (l, r) = output.split_at_mut(1);
        let (l, r) = (&mut *l[0], &mut *r[0]);
        let mut at = 0;
        let mut next = context.next_event();
        while at < total {
            // proses event MIDI tepat di posisinya
            while let Some(event) = next {
                if event.timing() as usize > at {
                    break;
                }
                match event {
                    NoteEvent::NoteOn { note, velocity, .. } => self.engine.note_on(note, velocity),
                    NoteEvent::NoteOff { note, .. } | NoteEvent::Choke { note, .. } => {
                        self.engine.note_off(note)
                    }
                    NoteEvent::MidiPitchBend { value, .. } => self.engine.bend = value * 2.0 - 1.0,
                    NoteEvent::MidiCC { cc: 1, value, .. } => self.engine.wheel = value,
                    NoteEvent::MidiCC { cc: 120 | 123, .. } => self.engine.panic(),
                    _ => {}
                }
                next = context.next_event();
            }
            let end = next
                .map_or(total, |e| (e.timing() as usize).min(total))
                .max(at + 1);
            self.engine.process(&mut l[at..end], &mut r[at..end]);
            at = end;
        }

        if self.params.editor.is_open() {
            let mut peak = [0.0f32; 2];
            for i in 0..total {
                peak = [peak[0].max(l[i].abs()), peak[1].max(r[i].abs())];
                if i % 2 == 0 {
                    self.shared.scope[self.scope_at]
                        .store(((l[i] + r[i]) * 0.5).to_bits(), Relaxed);
                    self.scope_at = (self.scope_at + 1) % 512;
                }
            }
            for ch in 0..2 {
                self.shared.meter[ch].store(peak[ch].to_bits(), Relaxed);
            }
            self.shared
                .voices
                .store(self.engine.active_voices() as u32, Relaxed);
        }
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for Aftertone {
    const VST3_CLASS_ID: [u8; 16] = *b"ArsiixAftertone1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

impl ClapPlugin for Aftertone {
    const CLAP_ID: &'static str = "id.arsiix.aftertone";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Synth dengan pembaca preset FXP/FXB");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

nih_export_vst3!(Aftertone);
nih_export_clap!(Aftertone);

pub(crate) fn load_bank(path: &str) -> Result<Bank, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Tidak bisa membuka file: {e}"))?;
    if meta.len() > 16 << 20 {
        return Err("File terlalu besar".into());
    }
    Bank::parse(&std::fs::read(path).map_err(|e| e.to_string())?)
}
