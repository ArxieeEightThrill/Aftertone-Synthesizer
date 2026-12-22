// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

mod widgets;

use crate::theme::THEMES;
use crate::{load_bank, Shared, P};
use aftertone_core::{Bank, Patch};
use nih_plug::prelude::ParamSetter;
use nih_plug_egui::egui::{self, pos2, vec2, Align2, Color32, Shape, Stroke, StrokeKind};
use parking_lot::Mutex;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use widgets::{rc, wave_shape, C, WAVES};

type Picked = Arc<Mutex<Option<String>>>;

pub struct State {
    params: Arc<P>,
    shared: Arc<Shared>,
    bank: Option<Bank>,
    picked: Picked,
    tried: bool,
    error: String,
    search: String,
    browse: bool,
    osc: [usize; 2],
    lfo: usize,
    mouse_key: u64,
    hold: u64,
}

impl State {
    pub fn new(params: Arc<P>, shared: Arc<Shared>) -> Self {
        State {
            params,
            shared,
            bank: None,
            picked: Default::default(),
            tried: false,
            error: String::new(),
            search: String::new(),
            browse: false,
            osc: [0; 2],
            lfo: 0,
            mouse_key: 0,
            hold: 0,
        }
    }

    fn remember(&self, patch: &Patch) {
        let mut s = self.params.saved.write();
        s.values = patch.p.to_vec();
        s.name = patch.name_str();
    }

    fn select(&mut self, index: usize) {
        let Some(patch) = self
            .bank
            .as_ref()
            .and_then(|b| b.patches.get(index))
            .copied()
        else {
            return;
        };
        *self.shared.patch.lock() = patch;
        self.shared.load.fetch_add(1, Relaxed);
        self.params.saved.write().index = index;
        self.remember(&patch);
    }

    fn open(&mut self, path: String) {
        match load_bank(&path) {
            Ok(b) => {
                self.bank = Some(b);
                self.params.saved.write().path = path;
                self.error.clear();
                self.select(0);
            }
            Err(e) => self.error = e,
        }
    }

    fn dialog(&self) {
        let out = self.picked.clone();
        // thread terpisah supaya GUI host tidak macet
        std::thread::spawn(move || {
            if let Some(f) = rfd::FileDialog::new()
                .add_filter("Preset Sylenth1", &["fxp", "fxb"])
                .pick_file()
            {
                *out.lock() = Some(f.to_string_lossy().into_owned());
            }
        });
    }
}

pub fn draw(ctx: &egui::Context, setter: &ParamSetter, s: &mut State) {
    if !s.tried {
        s.tried = true;
        let saved = s.params.saved.read().clone();
        if !saved.path.is_empty() {
            match load_bank(&saved.path) {
                Ok(b) => s.bank = Some(b),
                Err(e) => s.error = e,
            }
        }
    }
    let picked = s.picked.lock().take();
    if let Some(path) = picked {
        s.open(path);
    }
    let theme_i = (s.params.saved.read().theme as usize).min(3);
    let t = THEMES[theme_i];
    let mut visuals = if t.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = t.panel;
    visuals.extreme_bg_color = t.well;
    visuals.selection.bg_fill = t.accent;
    visuals.selection.stroke.color = t.on;
    ctx.set_visuals(visuals);

    let mut patch = *s.shared.patch.lock();
    let mut edited = false;
    let mut keys = 0u64;

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(t.bg))
        .show(ctx, |ui| {
            let mut c = C { ui, t, n: 0 };
            let p = &mut patch.p;

            // Header
            c.boxed(rc(20.0, 20.0, 1240.0, 72.0), t.panel);
            c.text(
                pos2(40.0, 46.0),
                Align2::LEFT_CENTER,
                "Aftertone",
                24.0,
                t.text,
            );
            c.text(
                pos2(40.0, 72.0),
                Align2::LEFT_CENTER,
                "Polyphonic synth, membaca FXP dan FXB",
                11.0,
                t.dim,
            );
            let (index, count) = (
                s.params.saved.read().index,
                s.bank.as_ref().map_or(0, |b| b.patches.len()),
            );
            if c.button(rc(440.0, 38.0, 34.0, 36.0), "<", false) && count > 0 {
                s.select((index + count - 1) % count);
            }
            if c.button(rc(480.0, 38.0, 320.0, 36.0), &patch_title(&s.shared), false) {
                s.browse = !s.browse;
            }
            if c.button(rc(806.0, 38.0, 34.0, 36.0), ">", false) && count > 0 {
                s.select((index + 1) % count);
            }
            if c.button(rc(852.0, 38.0, 110.0, 36.0), "Buka FXP/FXB", false) {
                s.dialog();
            }
            let mut vol = s.params.volume.value();
            let before = vol;
            c.knob_small(rc(980.0, 38.0, 110.0, 36.0), &mut vol);
            if vol != before {
                setter.begin_set_parameter(&s.params.volume);
                setter.set_parameter(&s.params.volume, vol);
                setter.end_set_parameter(&s.params.volume);
            }
            for ch in 0..2 {
                let level = f32::from_bits(s.shared.meter[ch].load(Relaxed))
                    .clamp(0.0, 1.0)
                    .sqrt();
                let y = 46.0 + ch as f32 * 14.0;
                c.ui.painter()
                    .rect_filled(rc(1108.0, y, 134.0, 7.0), 2.0, t.well);
                c.ui.painter()
                    .rect_filled(rc(1108.0, y, 134.0 * level, 7.0), 2.0, t.accent);
            }

            // Oscillator A & B
            for ab in 0..2 {
                let x = if ab == 0 { 20.0 } else { 964.0 };
                c.panel(
                    rc(x, 102.0, 296.0, 218.0),
                    if ab == 0 {
                        "Oscillator A"
                    } else {
                        "Oscillator B"
                    },
                );
                for n in 0..2 {
                    if c.button(
                        rc(x + 222.0 + n as f32 * 32.0, 109.0, 28.0, 22.0),
                        ["1", "2"][n],
                        s.osc[ab] == n,
                    ) {
                        s.osc[ab] = n;
                    }
                }
                let b = 81 + (ab * 2 + s.osc[ab]) * 12;
                let w = ((p[b + 11] * 7.0).round() as usize).min(7);
                let r = rc(x + 12.0, 140.0, 120.0, 36.0);
                c.boxed(r, t.well);
                c.line(r.shrink(6.0), 90, |v| wave_shape(w, v));
                edited |= c.cycle(
                    rc(x + 140.0, 140.0, 144.0, 36.0),
                    "",
                    &mut p[b + 11],
                    &WAVES,
                    7.0,
                );
                let level = format!("{:.0}%", p[b + 10] * 100.0);
                let semi = format!("{:+.0} st", (p[b + 3] - 0.5) * 14.0);
                let det = format!("{:.0}%", p[b] * 100.0);
                let pan = format!("{:+.0}", (p[b + 5] - 0.5) * 100.0);
                for (i, (name, off, val)) in [
                    ("Level", 10, level),
                    ("Semi", 3, semi),
                    ("Detune", 0, det),
                    ("Pan", 5, pan),
                ]
                .into_iter()
                .enumerate()
                {
                    edited |= c.knob(
                        pos2(x + 45.0 + i as f32 * 69.0, 210.0),
                        name,
                        &mut p[b + off],
                        val,
                    );
                }
                let oct = ((p[b + 4] - 0.5) * 6.0).round();
                if c.button(
                    rc(x + 12.0, 280.0, 86.0, 28.0),
                    &format!("Oct {oct:+}"),
                    false,
                ) {
                    let next = if oct >= 3.0 { -3.0 } else { oct + 1.0 };
                    p[b + 4] = next / 6.0 + 0.5;
                    edited = true;
                }
                edited |= c.cycle(
                    rc(x + 105.0, 280.0, 86.0, 28.0),
                    "Voices ",
                    &mut p[b + 9],
                    &["0", "1", "2", "3", "4", "5", "6", "7", "8"],
                    8.0,
                );
                if c.button(rc(x + 198.0, 280.0, 86.0, 28.0), "Retrig", p[b + 7] > 0.5) {
                    p[b + 7] = 1.0 - p[b + 7].round();
                    edited = true;
                }
            }

            // Scope
            c.panel(rc(326.0, 102.0, 628.0, 218.0), "Signal scope");
            let r = rc(340.0, 140.0, 600.0, 168.0);
            c.boxed(r, t.well);
            for i in 1..8 {
                let x = r.left() + i as f32 * r.width() / 8.0;
                c.ui.painter()
                    .vline(x, r.y_range(), Stroke::new(0.5_f32, t.border));
            }
            let data: Vec<f32> = s
                .shared
                .scope
                .iter()
                .map(|v| f32::from_bits(v.load(Relaxed)))
                .collect();
            let start = (1..256)
                .find(|&i| data[i - 1] <= 0.0 && data[i] > 0.0)
                .unwrap_or(0);
            c.line(r.shrink(4.0), 255, |x| data[start + (x * 255.0) as usize]);

            // Filter
            c.panel(rc(20.0, 330.0, 296.0, 200.0), "Filter A");
            edited |= c.cycle(
                rc(34.0, 362.0, 130.0, 28.0),
                "",
                &mut p[46],
                &["Bypass", "Lowpass", "Bandpass", "Highpass"],
                3.0,
            );
            if c.button(
                rc(172.0, 362.0, 130.0, 28.0),
                if p[47] > 0.5 { "24 dB" } else { "12 dB" },
                p[47] > 0.5,
            ) {
                p[47] = 1.0 - p[47].round();
                edited = true;
            }
            let cut = format!("{:.0} Hz", 20.0 * 1067f32.powf(p[54]));
            let res = format!("{:.0}%", p[45] * 100.0);
            let drive = format!("{:.0}%", p[43] * 100.0);
            edited |= c.knob(pos2(70.0, 435.0), "Cutoff", &mut p[54], cut);
            edited |= c.knob(pos2(168.0, 435.0), "Resonance", &mut p[45], res);
            edited |= c.knob(pos2(266.0, 435.0), "Drive", &mut p[43], drive);

            // Amp envelope
            c.panel(rc(326.0, 330.0, 300.0, 200.0), "Amp envelope A + B");
            let r = rc(340.0, 362.0, 272.0, 60.0);
            c.boxed(r, t.well);
            let (a, d, rel, sus) = (p[0], p[1], p[2], p[3]);
            let pts = [
                (0.0, 0.0),
                (0.05 + a * 0.25, 1.0),
                (0.1 + a * 0.25 + d * 0.25, sus),
                (0.7, sus),
                (0.75 + rel * 0.25, 0.0),
            ];
            c.ui.painter().add(Shape::line(
                pts.iter()
                    .map(|&(x, y)| {
                        pos2(
                            r.left() + x * r.width(),
                            r.bottom() - 5.0 - y * (r.height() - 10.0),
                        )
                    })
                    .collect(),
                Stroke::new(1.8_f32, t.accent),
            ));
            for (i, (name, idx)) in [("Attack", 0), ("Decay", 1), ("Sustain", 3), ("Release", 2)]
                .into_iter()
                .enumerate()
            {
                let x = 374.0 + i as f32 * 68.0;
                let mut v = p[idx];
                if c.knob(
                    pos2(x, 458.0),
                    name,
                    &mut v,
                    format!("{:.0}%", p[idx] * 100.0),
                ) {
                    p[idx] = v;
                    p[idx + 4] = v;
                    edited = true;
                }
            }

            // Modulation
            c.panel(rc(636.0, 330.0, 300.0, 200.0), "Modulation");
            for n in 0..2 {
                if c.button(
                    rc(650.0 + n as f32 * 66.0, 362.0, 60.0, 26.0),
                    ["LFO 1", "LFO 2"][n],
                    s.lfo == n,
                ) {
                    s.lfo = n;
                }
            }
            let b = 58 + s.lfo * 5;
            if c.button(rc(862.0, 362.0, 60.0, 26.0), "Sync", p[b] <= 0.5) {
                p[b] = 1.0 - p[b].round();
                edited = true;
            }
            let rate = format!("{:.0}%", p[b + 3] * 100.0);
            let gain = format!("{:.0}%", p[b + 1] * 100.0);
            edited |= c.knob(pos2(680.0, 425.0), "Rate", &mut p[b + 3], rate);
            edited |= c.knob(pos2(750.0, 425.0), "Gain", &mut p[b + 1], gain);
            edited |= c.cycle(
                rc(800.0, 410.0, 122.0, 28.0),
                "",
                &mut p[b + 4],
                &[
                    "Sine",
                    "Saw",
                    "Ramp",
                    "Triangle",
                    "Pulse",
                    "Half pulse",
                    "Quarter",
                    "Tri-saw",
                    "Lorenz",
                    "S&H",
                    "Random",
                ],
                10.0,
            );
            const DEST: [&str; 28] = [
                "-",
                "Vol A",
                "Vol B",
                "Vol AB",
                "Pitch A",
                "Pitch B",
                "Pitch AB",
                "Phase A",
                "Phase B",
                "Phase AB",
                "Pan A",
                "Pan B",
                "Pan AB",
                "Cutoff A",
                "Cutoff B",
                "Cutoff AB",
                "Reso A",
                "Reso B",
                "Reso AB",
                "Phaser",
                "Mix A",
                "Mix B",
                "Mix AB",
                "LFO1 rate",
                "LFO1 gain",
                "LFO2 rate",
                "LFO2 gain",
                "Distortion",
            ];
            let mut y = 492.0;
            for (k, name) in ["Env 1", "Env 2", "LFO 1", "LFO 2"].iter().enumerate() {
                let dest = ((p[225 + k * 2] * 32.0).round() as usize).min(27);
                if dest > 0 && y < 525.0 {
                    c.text(
                        pos2(650.0, y),
                        Align2::LEFT_CENTER,
                        format!(
                            "{name} ke {}  {:+.0}%",
                            DEST[dest],
                            (p[197 + k * 2] - 0.5) * 200.0
                        ),
                        11.0,
                        t.text,
                    );
                    y += 16.0;
                }
            }

            // Effects
            c.panel(rc(946.0, 330.0, 314.0, 200.0), "Effects");
            let fx = [
                ("Distortion", 221, 36),
                ("Phaser", 223, 130),
                ("Chorus", 218, 16),
                ("EQ bass", 222, 38),
                ("Delay", 220, 25),
                ("Reverb", 224, 143),
                ("Compressor", 219, 24),
            ];
            for (i, (name, sw, amt)) in fx.into_iter().enumerate() {
                let y = 360.0 + i as f32 * 23.0;
                if c.button(rc(960.0, y, 110.0, 20.0), name, p[sw] > 0.5) {
                    p[sw] = 1.0 - p[sw].round();
                    edited = true;
                }
                let r = rc(1080.0, y + 5.0, 130.0, 10.0);
                edited |= c.drag(r.expand(5.0), &mut p[amt]);
                c.ui.painter().rect_filled(r, 3.0, t.well);
                c.ui.painter().rect_filled(
                    rc(r.left(), r.top(), r.width() * p[amt], 10.0),
                    3.0,
                    t.accent,
                );
                c.text(
                    pos2(1246.0, y + 10.0),
                    Align2::RIGHT_CENTER,
                    format!("{:.0}", p[amt] * 100.0),
                    11.0,
                    t.dim,
                );
            }

            // Arpeggiator
            c.panel(rc(20.0, 540.0, 1240.0, 100.0), "Arpeggiator");
            if c.button(
                rc(34.0, 580.0, 70.0, 30.0),
                if p[217] > 0.5 { "Arp on" } else { "Arp off" },
                p[217] > 0.5,
            ) {
                p[217] = 1.0 - p[217].round();
                edited = true;
            }
            edited |= c.cycle(
                rc(110.0, 580.0, 100.0, 30.0),
                "",
                &mut p[9],
                &[
                    "Up",
                    "Down",
                    "Up/down",
                    "Up/down 2",
                    "Down/up",
                    "Down/up 2",
                    "Random",
                    "Ordered",
                    "Step",
                    "Chord",
                ],
                9.0,
            );
            edited |= c.cycle(
                rc(216.0, 580.0, 60.0, 30.0),
                "",
                &mut p[11],
                &["1/1", "1/2", "1/4", "1/8", "1/16", "1/32", "1/64"],
                6.0,
            );
            for i in 0..16 {
                if c.button(
                    rc(292.0 + i as f32 * 60.0, 572.0, 54.0, 54.0),
                    &format!("{}\n{:+.0}", i + 1, (p[165 + i] - 0.5) * 48.0),
                    p[149 + i] > 0.5,
                ) {
                    p[149 + i] = 1.0 - p[149 + i].round();
                    edited = true;
                }
            }

            // Keyboard C2..C5
            c.panel(rc(20.0, 650.0, 1240.0, 140.0), "Keyboard");
            if c.button(rc(34.0, 720.0, 80.0, 30.0), "Hold", s.hold != 0) {
                s.hold = if s.hold != 0 {
                    0
                } else {
                    s.mouse_key.max(1 << 12)
                };
            }
            let pointer = c.ui.input(|i| {
                if i.pointer.primary_down() {
                    i.pointer.interact_pos()
                } else {
                    None
                }
            });
            let mut whites = vec![];
            let mut blacks = vec![];
            let mut x = 140.0;
            for note in 0..37u64 {
                if [1, 3, 6, 8, 10].contains(&(note % 12)) {
                    blacks.push((note, rc(x - 15.0, 660.0, 30.0, 72.0)));
                } else {
                    whites.push((note, rc(x, 660.0, 50.0, 120.0)));
                    x += 50.0;
                }
            }
            let over = pointer.and_then(|m| {
                blacks
                    .iter()
                    .chain(&whites)
                    .find(|(_, r)| r.contains(m))
                    .map(|k| k.0)
            });
            s.mouse_key = over.map_or(0, |n| 1 << n);
            keys = s.mouse_key | s.hold;
            for (list, fill) in [
                (&whites, Color32::from_rgb(232, 236, 232)),
                (&blacks, Color32::from_rgb(24, 28, 27)),
            ] {
                for &(n, r) in list {
                    let col = if keys & (1 << n) != 0 { t.accent } else { fill };
                    c.ui.painter().rect(
                        r,
                        3.0,
                        col,
                        Stroke::new(1.0_f32, t.border),
                        StrokeKind::Inside,
                    );
                    if n % 12 == 0 {
                        c.text(
                            r.center_bottom() - vec2(0.0, 10.0),
                            Align2::CENTER_CENTER,
                            format!("C{}", 2 + n / 12),
                            10.0,
                            Color32::DARK_GRAY,
                        );
                    }
                }
            }

            // Status & tema
            let msg = if s.error.is_empty() {
                format!("Suara aktif {}", s.shared.voices.load(Relaxed))
            } else {
                s.error.clone()
            };
            c.text(
                pos2(24.0, 815.0),
                Align2::LEFT_CENTER,
                msg,
                12.0,
                if s.error.is_empty() { t.dim } else { t.accent },
            );
            for (i, th) in THEMES.iter().enumerate() {
                if c.button(
                    rc(808.0 + i as f32 * 114.0, 800.0, 108.0, 30.0),
                    th.name,
                    i == theme_i,
                ) {
                    s.params.saved.write().theme = i as u8;
                }
            }
        });

    if edited {
        *s.shared.patch.lock() = patch;
        s.shared.edit.fetch_add(1, Relaxed);
        s.remember(&patch);
    }
    s.shared.keys.store(keys, Relaxed);

    if s.browse {
        let mut chosen = None;
        egui::Window::new("Daftar preset")
            .fixed_pos(pos2(440.0, 84.0))
            .fixed_size(vec2(400.0, 460.0))
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.search).hint_text("Cari nama preset"));
                let Some(bank) = &s.bank else {
                    ui.label("Belum ada bank. Klik Buka FXP/FXB.");
                    return;
                };
                let q = s.search.to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for (i, patch) in bank.patches.iter().enumerate() {
                            let name = patch.name_str();
                            if name.to_lowercase().contains(&q)
                                && ui.button(format!("{:03}  {name}", i + 1)).clicked()
                            {
                                chosen = Some(i);
                            }
                        }
                    });
            });
        if let Some(i) = chosen {
            s.select(i);
            s.browse = false;
        }
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

fn patch_title(shared: &Shared) -> String {
    shared.patch.lock().name_str()
}
