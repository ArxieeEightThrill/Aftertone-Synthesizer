// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Mesin suara. Membaca langsung parameter bergaya Sylenth (0..1).
//! Tidak ada alokasi memori di jalur audio.
mod envelope;
mod filter;
mod fx;
mod osc;
mod voice;

use fx::Fx;
use osc::{osc, rand};
pub use voice::Macro;
use voice::{Held, Voice};

use crate::preset::Patch;
use std::f32::consts::{PI, TAU};

pub(crate) const VOICES: usize = 16;
pub(crate) const UNI: usize = 8;
const OSC: [usize; 4] = [81, 93, 105, 117];

pub struct Engine {
    pub patch: Patch,
    pub macros: Macro,
    pub bpm: f32,
    pub bend: f32,
    pub wheel: f32,
    sr: f32,
    voices: [Voice; VOICES],
    clock: u64,
    lfo_phase: [f32; 2],
    lfo_rand: [f32; 2],
    seed: u32,
    held: [Held; 32],
    held_n: usize,
    arp_pos: f32,
    arp_step: usize,
    arp_note: Option<u8>,
    last_pitch: f32,
    fx: Fx,
}

impl Engine {
    pub fn new(sr: f32) -> Self {
        Engine {
            patch: Patch::init(),
            macros: Macro::default(),
            bpm: 120.0,
            bend: 0.0,
            wheel: 0.0,
            sr,
            voices: [Voice::default(); VOICES],
            clock: 0,
            lfo_phase: [0.0; 2],
            lfo_rand: [0.0; 2],
            seed: 0x1234_5678,
            held: [Held::default(); 32],
            held_n: 0,
            arp_pos: 0.0,
            arp_step: 0,
            arp_note: None,
            last_pitch: 60.0,
            fx: Fx::new(sr),
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.amp.iter().any(|e| e.stage != 0))
            .count()
    }

    pub fn panic(&mut self) {
        self.voices = [Voice::default(); VOICES];
        self.held_n = 0;
        self.arp_note = None;
        self.fx = Fx::new(self.sr);
    }

    pub fn note_on(&mut self, note: u8, vel: f32) {
        self.remove_held(note);
        if self.held_n < self.held.len() {
            if self.held_n == 0 {
                self.arp_pos = 1.0;
                self.arp_step = 0;
            }
            self.held[self.held_n] = Held { note, vel };
            self.held_n += 1;
        }
        if self.patch.p[217] <= 0.5 {
            self.start(note, vel);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        self.remove_held(note);
        if self.patch.p[217] <= 0.5 {
            self.stop(note);
        }
    }

    fn remove_held(&mut self, note: u8) {
        if let Some(i) = self.held[..self.held_n].iter().position(|h| h.note == note) {
            self.held.copy_within(i + 1..self.held_n, i);
            self.held_n -= 1;
        }
    }

    fn start(&mut self, note: u8, vel: f32) {
        let p = &self.patch.p;
        let mode = (p[140] * 2.0).round();
        let poly = ((p[139] * 16.0).round() as usize).clamp(1, VOICES);
        let mono = p[80] > 0.5 || poly == 1;
        let slot = if mono {
            for v in self.voices[1..].iter_mut() {
                if v.gate {
                    v.gate = false;
                    for e in v.amp.iter_mut().chain(v.modenv.iter_mut()) {
                        e.stage = 3;
                    }
                }
            }
            0
        } else {
            (0..poly)
                .min_by_key(|&i| {
                    let v = &self.voices[i];
                    let idle = v.amp[0].stage == 0 && v.amp[1].stage == 0;
                    (!idle, v.gate, v.age)
                })
                .unwrap_or(0)
        };
        self.clock += 1;
        self.seed = self.seed.wrapping_add(0x9E37_79B9) | 1;
        let was_on = self.voices[slot].gate;
        let v = &mut self.voices[slot];
        let glide = p[141] > 0.001 && mode > 0.0;
        v.pitch = if glide { self.last_pitch } else { note as f32 };
        v.note = note;
        v.vel = vel;
        v.gate = true;
        v.age = self.clock;
        v.noise = self.seed;
        if !(mono && was_on && p[80] > 0.5) {
            for e in v.amp.iter_mut().chain(v.modenv.iter_mut()) {
                e.stage = 1;
            }
            for (o, &base) in OSC.iter().enumerate() {
                let retrig = p[base + 7] > 0.5;
                for u in 0..UNI {
                    v.phase[o][u] = if retrig {
                        (p[base + 6] + u as f32 * 0.137 * p[base + 8]).fract()
                    } else {
                        rand(&mut self.seed) * 0.5 + 0.5
                    };
                }
            }
        }
        self.last_pitch = note as f32;
    }

    fn stop(&mut self, note: u8) {
        for v in self.voices.iter_mut().filter(|v| v.gate && v.note == note) {
            v.gate = false;
            for e in v.amp.iter_mut().chain(v.modenv.iter_mut()) {
                e.stage = 3;
            }
        }
    }

    fn arp(&mut self, frames: usize) {
        let p = self.patch.p;
        if p[217] <= 0.5 {
            if let Some(n) = self.arp_note.take() {
                self.stop(n);
            }
            return;
        }
        if self.held_n == 0 {
            if let Some(n) = self.arp_note.take() {
                self.stop(n);
            }
            return;
        }
        let beats = 4.0 * 2f32.powf(-(p[11] * 6.0).round());
        let step_len = beats * 60.0 / self.bpm.max(20.0) * self.sr;
        self.arp_pos += frames as f32 / step_len;
        if self.arp_pos >= p[8].max(0.05) {
            if let Some(n) = self.arp_note.take() {
                self.stop(n);
            }
        }
        if self.arp_pos >= 1.0 {
            self.arp_pos = self.arp_pos.fract();
            let wrap = ((p[13] * 16.0).round() as usize).clamp(0, 16);
            let wrap = if wrap == 0 { 16 } else { wrap };
            let i = self.arp_step % wrap;
            let mut notes = [0u8; 32];
            let n = self.held_n;
            for k in 0..n {
                notes[k] = self.held[k].note;
            }
            let mode = (p[9] * 9.0).round() as u8;
            if mode != 7 {
                notes[..n].sort_unstable();
            }
            let octs = 1 + (p[10] * 3.0).round() as usize;
            let total = n * octs;
            let s = self.arp_step;
            let pick = match mode {
                1 => total - 1 - s % total,
                2..=5 if total > 1 => {
                    let c = s % (total * 2 - 2);
                    let up = if c < total { c } else { total * 2 - 2 - c };
                    if mode == 4 || mode == 5 {
                        total - 1 - up
                    } else {
                        up
                    }
                }
                6 => ((rand(&mut self.seed) * 0.5 + 0.5) * total as f32) as usize % total,
                _ => s % total,
            };
            self.arp_step += 1;
            if p[149 + i] > 0.5 || (149..165).all(|k| p[k] <= 0.5) {
                let tr = ((p[165 + i] - 0.5) * 48.0).round() as i32;
                let note =
                    (notes[pick % n] as i32 + 12 * (pick / n) as i32 + tr).clamp(0, 127) as u8;
                let key = self.held[..n]
                    .iter()
                    .find(|h| h.note == notes[pick % n])
                    .map_or(0.8, |h| h.vel);
                let vel = if p[12] < 0.1 { key } else { p[181 + i] };
                self.start(note, vel);
                self.arp_note = Some(note);
            }
        }
    }

    fn lfo(&mut self, i: usize, frames: usize) -> f32 {
        let b = 58 + i * 5; // free, gain, offset, rate, wave
        let p = self.patch.p;
        let hz = if p[b] > 0.5 {
            0.02 * 2000f32.powf(p[b + 3])
        } else {
            self.bpm / 60.0 / (48.0 * 4608f32.powf(-p[b + 3]))
        };
        let next = self.lfo_phase[i] + hz * frames as f32 / self.sr;
        if next >= 1.0 {
            self.lfo_rand[i] = rand(&mut self.seed);
        }
        let t = next.fract();
        self.lfo_phase[i] = t;
        let tri = 1.0 - 4.0 * (t - 0.5).abs();
        let sq = |w: f32| if t < w { 1.0 } else { -1.0 };
        let wave = (p[b + 4] * 10.0).round() as u8;
        let w = match wave {
            0 => (TAU * t).sin(),
            1 => 1.0 - 2.0 * t,
            3 => tri,
            4 => sq(0.5),
            5 => sq(0.25),
            6 => sq(0.125),
            7 => 0.5 * (tri + 1.0 - 2.0 * t),
            9 | 10 => self.lfo_rand[i],
            2 => 2.0 * t - 1.0,
            _ => (TAU * t).sin(),
        };
        w * p[b + 1] + (p[b + 2] - 0.5) * 2.0
    }

    /// Hitung pitch, filter, dan gain tiap suara (laju kontrol).
    fn control(&mut self, lfo: [f32; 2], frames: usize) {
        let p = self.patch.p;
        let m = self.macros;
        let dt = frames as f32 / self.sr;
        for v in self.voices.iter_mut() {
            if v.amp[0].stage == 0 && v.amp[1].stage == 0 {
                continue;
            }
            let e1 = v.modenv[0].step(&p[71..75], dt);
            let e2 = v.modenv[1].step(&p[75..79], dt);
            let mut d = [0.0f32; 32];
            let src = [e1, e2, lfo[0], lfo[1]];
            for (s, &value) in src.iter().enumerate() {
                for slot in 0..2 {
                    let amt = (p[197 + s * 2 + slot] - 0.5) * 2.0;
                    let dest = (p[225 + s * 2 + slot] * 32.0).round() as usize;
                    d[dest.min(31)] += value * amt;
                }
            }
            for (g, base) in [205usize, 208, 211, 214].iter().enumerate() {
                let value = match (p[base + 2] * 11.0).round() as u8 {
                    1 => v.vel,
                    2 => self.wheel,
                    3 => (v.note as f32 - 60.0) / 60.0,
                    4 => v.amp[0].v,
                    5 => v.amp[1].v,
                    6 => e1,
                    7 => e2,
                    8 => lfo[0],
                    9 => lfo[1],
                    _ => continue,
                };
                for slot in 0..2 {
                    let amt = (p[base + slot] - 0.5) * 2.0;
                    let dest = (p[233 + g * 2 + slot] * 32.0).round() as usize;
                    d[dest.min(31)] += value * amt;
                }
            }
            let glide = if p[141] > 0.001 {
                (dt / (p[141] * p[141] * 2.0 + 0.002)).min(1.0)
            } else {
                1.0
            };
            v.pitch += (v.note as f32 - v.pitch) * glide;
            let bend = self.bend * (1.0 + (p[138] * 23.0).round());
            for (o, &b) in OSC.iter().enumerate() {
                let ab = o / 2;
                let n = ((p[b + 9] * 8.0).round() as usize).min(UNI);
                if n == 0 {
                    for u in 0..UNI {
                        v.gain[o][u] = [0.0; 2];
                    }
                    continue;
                }
                let pitch = v.pitch
                    + bend
                    + (p[b + 4] - 0.5).mul_add(6.0, 0.0).round() * 12.0
                    + ((p[b + 3] - 0.5) * 14.0).round()
                    + (p[b + 1] - 0.5) * 2.0
                    + (d[4 + ab] + d[6]) * 24.0;
                let det = p[b] * p[b] * 1.0;
                let vol = (p[b + 10] + d[1 + ab] + d[3]).clamp(0.0, 1.0) / (n as f32).sqrt();
                let pan = (p[b + 5] - 0.5) * 2.0 + d[10 + ab] + d[12];
                for u in 0..UNI {
                    if u >= n {
                        v.gain[o][u] = [0.0; 2];
                        continue;
                    }
                    let s = if n > 1 {
                        u as f32 / (n - 1) as f32 * 2.0 - 1.0
                    } else {
                        0.0
                    };
                    let hz = 440.0 * 2f32.powf((pitch + s * det - 69.0) / 12.0);
                    v.inc[o][u] = (hz / self.sr).min(0.45);
                    let side = if u % 2 == 0 { 1.0 } else { -1.0 };
                    let x = (pan + side * s.abs() * p[b + 8]).clamp(-1.0, 1.0);
                    let a = (x + 1.0) * PI * 0.25;
                    let sign = if p[b + 2] > 0.5 { -1.0 } else { 1.0 };
                    v.gain[o][u] = [a.cos() * vol * sign, a.sin() * vol * sign];
                }
            }
            for f in 0..2 {
                let (cut, reso) = if f == 0 {
                    (p[42], p[45])
                } else {
                    (p[48], p[51])
                };
                let key = (v.note as f32 - 60.0) / 120.0 * p[55];
                let c = p[54] + (cut - 0.5) + key + d[13 + f] + d[15] + m.cutoff;
                let hz = (20.0 * 1067f32.powf(c.clamp(0.0, 1.0))).min(self.sr * 0.45);
                v.g[f] = (PI * hz / self.sr).tan();
                let r = (reso + p[56] + d[16 + f] + d[18] + m.reso).clamp(0.0, 1.0);
                v.k[f] = 1.414 - r * 1.36;
                let mix = if f == 0 { p[69] } else { p[70] };
                v.level[f] = (mix + d[20 + f] + d[22]).clamp(0.0, 1.0);
            }
        }
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut at = 0;
        while at < len {
            let n = (len - at).min(32);
            self.arp(n);
            let lfo = [self.lfo(0, n), self.lfo(1, n)];
            self.control(lfo, n);
            let p = self.patch.p;
            let m = self.macros;
            let waves: [u8; 4] = std::array::from_fn(|o| (p[OSC[o] + 11] * 7.0).round() as u8);
            let env: [[f32; 4]; 2] = std::array::from_fn(|i| {
                let b = i * 4;
                [
                    (p[b] + m.attack).clamp(0.0, 1.0),
                    p[b + 1],
                    (p[b + 2] + m.release).clamp(0.0, 1.0),
                    p[b + 3],
                ]
            });
            let types = [(p[46] * 3.0).round() as u8, (p[52] * 3.0).round() as u8];
            let steep = [p[47] > 0.5, p[53] > 0.5];
            let warm = 1.0 + if p[57] > 0.5 { 1.5 } else { 0.0 } + p[43] * 3.0 + p[49] * 3.0;
            let dt = 1.0 / self.sr;
            let master = (p[68] * 1.25).min(1.0) * m.volume * 0.5;
            for i in at..at + n {
                let mut out = [0.0f32; 2];
                for v in self.voices.iter_mut() {
                    if v.amp[0].stage == 0 && v.amp[1].stage == 0 {
                        continue;
                    }
                    let mut part = [[0.0f32; 2]; 2];
                    for o in 0..4 {
                        for u in 0..UNI {
                            let g = v.gain[o][u];
                            if g == [0.0; 2] {
                                continue;
                            }
                            let t = v.phase[o][u];
                            let dtp = v.inc[o][u];
                            let s = osc(waves[o], t, dtp, &mut v.noise);
                            v.phase[o][u] = (t + dtp).fract();
                            part[o / 2][0] += s * g[0];
                            part[o / 2][1] += s * g[1];
                        }
                    }
                    let a = [v.amp[0].step(&env[0], dt), v.amp[1].step(&env[1], dt)];
                    for ab in 0..2 {
                        for ch in 0..2 {
                            part[ab][ch] *= a[ab] * v.level[ab];
                        }
                    }
                    let series_b = p[50] > 0.25 && p[50] < 0.75;
                    let series_a = p[44] > 0.25 && p[44] < 0.75;
                    let mut y = [[0.0f32; 2]; 2];
                    let order = if series_a { [1, 0] } else { [0, 1] };
                    for (step, &f) in order.iter().enumerate() {
                        for ch in 0..2 {
                            let mut s = part[f][ch];
                            if step == 1 && (series_a || series_b) {
                                s += y[order[0]][ch];
                            }
                            if types[f] != 0 {
                                s = (s * warm).tanh() / warm.sqrt();
                                s = v.filt[f][ch][0].run(s, v.g[f], v.k[f], types[f]);
                                if steep[f] {
                                    s = v.filt[f][ch][1].run(s, v.g[f], 1.414, types[f]);
                                }
                            }
                            y[f][ch] = s;
                        }
                    }
                    let vel = 0.4 + 0.6 * v.vel;
                    for ch in 0..2 {
                        let s = if series_a || series_b {
                            y[order[1]][ch]
                        } else {
                            y[0][ch] + y[1][ch]
                        };
                        out[ch] += s * vel;
                    }
                }
                let y = self.fx.run(&p, self.bpm, self.sr, out);
                // pembatas lunak agar tidak pernah clipping keras
                let lim = |x: f32| {
                    let x = x * master;
                    if x.is_finite() {
                        (x.clamp(-3.0, 3.0) * (27.0 + x.clamp(-3.0, 3.0).powi(2)))
                            / (27.0 + 9.0 * x.clamp(-3.0, 3.0).powi(2))
                    } else {
                        0.0
                    }
                };
                if !(y[0].is_finite() && y[1].is_finite()) {
                    self.panic();
                }
                left[i] = lim(y[0]);
                right[i] = lim(y[1]);
            }
            at += n;
        }
    }
}
