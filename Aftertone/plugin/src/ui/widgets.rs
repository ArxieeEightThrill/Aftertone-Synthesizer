// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Widget kustom: knob, tombol, pilihan, grafik.
use crate::theme::Theme;
use nih_plug_egui::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
};

/// Kanvas dengan koordinat tetap mengikuti desain (1280 x 840).
pub(crate) struct C<'a> {
    pub(crate) ui: &'a mut egui::Ui,
    pub(crate) t: Theme,
    pub(crate) n: u64,
}

pub(crate) fn rc(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

impl C<'_> {
    pub(crate) fn hit(&mut self, r: Rect, sense: Sense) -> egui::Response {
        self.n += 1;
        let id = self.ui.id().with(self.n);
        self.ui.interact(r, id, sense)
    }
    pub(crate) fn boxed(&self, r: Rect, fill: Color32) {
        self.ui.painter().rect(
            r,
            6.0,
            fill,
            Stroke::new(1.0_f32, self.t.border),
            StrokeKind::Inside,
        );
    }
    pub(crate) fn text(&self, p: Pos2, a: Align2, s: impl ToString, size: f32, col: Color32) {
        self.ui
            .painter()
            .text(p, a, s, FontId::proportional(size), col);
    }
    pub(crate) fn panel(&self, r: Rect, title: &str) {
        self.boxed(r, self.t.panel);
        self.text(
            r.min + vec2(14.0, 18.0),
            Align2::LEFT_CENTER,
            title,
            16.0,
            self.t.text,
        );
    }
    pub(crate) fn button(&mut self, r: Rect, label: &str, active: bool) -> bool {
        let res = self.hit(r, Sense::click());
        let (fill, col) = if active {
            (self.t.accent, self.t.on)
        } else {
            (self.t.well, self.t.text)
        };
        self.boxed(r, fill);
        if res.hovered() {
            self.ui.painter().rect_stroke(
                r,
                6.0,
                Stroke::new(1.0_f32, self.t.accent),
                StrokeKind::Inside,
            );
        }
        self.text(r.center(), Align2::CENTER_CENTER, label, 12.0, col);
        res.clicked()
    }
    /// Seret vertikal untuk mengubah, Shift = halus.
    pub(crate) fn drag(&mut self, r: Rect, v: &mut f32) -> bool {
        let res = self.hit(r, Sense::click_and_drag());
        if res.dragged() {
            let fine = if self.ui.input(|i| i.modifiers.shift) {
                0.001
            } else {
                0.006
            };
            let next = (*v - res.drag_delta().y * fine).clamp(0.0, 1.0);
            let changed = next != *v;
            *v = next;
            return changed;
        }
        false
    }
    pub(crate) fn knob(&mut self, at: Pos2, label: &str, v: &mut f32, shown: String) -> bool {
        let changed = self.drag(Rect::from_center_size(at, vec2(52.0, 52.0)), v);
        let arc = |to: f32, col: Color32| {
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = (135.0 + 270.0 * to * i as f32 / 24.0).to_radians();
                    at + vec2(a.cos(), a.sin()) * 22.0
                })
                .collect();
            self.ui
                .painter()
                .add(Shape::line(pts, Stroke::new(2.5_f32, col)));
        };
        arc(1.0, self.t.border);
        arc(*v, self.t.accent);
        self.ui
            .painter()
            .circle(at, 16.0, self.t.well, Stroke::new(1.0_f32, self.t.border));
        let a = (135.0 + 270.0 * *v).to_radians();
        let d = vec2(a.cos(), a.sin());
        self.ui.painter().line_segment(
            [at + d * 6.0, at + d * 14.0],
            Stroke::new(2.0_f32, self.t.text),
        );
        self.text(
            at + vec2(0.0, 34.0),
            Align2::CENTER_CENTER,
            label,
            11.0,
            self.t.dim,
        );
        self.text(
            at + vec2(0.0, 48.0),
            Align2::CENTER_CENTER,
            shown,
            11.0,
            self.t.text,
        );
        changed
    }
    pub(crate) fn line(&self, r: Rect, n: usize, f: impl Fn(f32) -> f32) {
        let pts = (0..=n).map(|i| {
            let x = i as f32 / n as f32;
            pos2(
                r.left() + x * r.width(),
                r.center().y - f(x).clamp(-1.0, 1.0) * r.height() * 0.42,
            )
        });
        self.ui.painter().add(Shape::line(
            pts.collect(),
            Stroke::new(1.8_f32, self.t.accent),
        ));
    }
    /// Kotak pilihan berurutan: klik = berikutnya, klik kanan = sebelumnya.
    pub(crate) fn cycle(
        &mut self,
        r: Rect,
        prefix: &str,
        v: &mut f32,
        names: &[&str],
        max: f32,
    ) -> bool {
        let i = ((*v * max).round() as usize).min(names.len() - 1);
        let res = self.hit(r, Sense::click());
        self.boxed(r, self.t.well);
        self.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{prefix}{}", names[i]),
            12.0,
            self.t.text,
        );
        let step = if res.clicked() {
            1
        } else if res.secondary_clicked() {
            names.len() - 1
        } else {
            return false;
        };
        *v = ((i + step) % names.len()) as f32 / max;
        true
    }
}

pub(crate) const WAVES: [&str; 8] = [
    "Sine",
    "Saw",
    "Triangle",
    "Pulse",
    "Half pulse",
    "Quarter pulse",
    "Tri-saw",
    "Noise",
];

pub(crate) fn wave_shape(w: usize, x: f32) -> f32 {
    let t = (x * 3.0).fract();
    let tri = 1.0 - 4.0 * (t - 0.5).abs();
    match w {
        0 => (x * 18.85).sin(),
        1 => 2.0 * t - 1.0,
        2 => tri,
        3 => {
            if t < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        4 => {
            if t < 0.25 {
                1.0
            } else {
                -1.0
            }
        }
        5 => {
            if t < 0.125 {
                1.0
            } else {
                -1.0
            }
        }
        6 => 0.5 * (tri + 2.0 * t - 1.0),
        _ => (x * 913.0).sin() * (x * 377.0).cos(),
    }
}

impl C<'_> {
    pub(crate) fn knob_small(&mut self, r: Rect, v: &mut f32) {
        let res = self.hit(r, Sense::click_and_drag());
        if res.dragged() {
            *v = (*v + res.drag_delta().x * 0.006).clamp(0.0, 1.0);
        }
        self.boxed(r, self.t.well);
        self.ui.painter().rect_filled(
            rc(
                r.left() + 3.0,
                r.bottom() - 7.0,
                (r.width() - 6.0) * *v,
                4.0,
            ),
            2.0,
            self.t.accent,
        );
        self.text(
            r.center() - vec2(0.0, 4.0),
            Align2::CENTER_CENTER,
            format!("Master {:.0}%", *v * 100.0),
            11.0,
            self.t.text,
        );
    }
}
