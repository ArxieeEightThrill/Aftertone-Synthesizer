// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Rantai efek: distorsi, phaser, chorus, EQ, delay, reverb, kompresor.
use crate::preset::NP;
use std::f32::consts::{PI, TAU};

pub(crate) struct Delay {
    buf: [Vec<f32>; 2],
    w: usize,
}

impl Delay {
    pub(crate) fn new(n: usize) -> Self {
        Delay {
            buf: [vec![0.0; n], vec![0.0; n]],
            w: 0,
        }
    }
    pub(crate) fn read(&self, ch: usize, d: f32) -> f32 {
        let n = self.buf[ch].len();
        let d = d.clamp(1.0, (n - 2) as f32);
        let p = self.w as f32 + n as f32 - d;
        let i = p as usize;
        let f = p - i as f32;
        self.buf[ch][i % n] * (1.0 - f) + self.buf[ch][(i + 1) % n] * f
    }
    pub(crate) fn write(&mut self, l: f32, r: f32) {
        self.buf[0][self.w] = l;
        self.buf[1][self.w] = r;
        self.w = (self.w + 1) % self.buf[0].len();
    }
}

pub(crate) struct Fx {
    pub(crate) echo: Delay,
    pub(crate) chorus: Delay,
    pub(crate) pre: Delay,
    pub(crate) comb: [(Vec<f32>, usize, f32); 8],
    pub(crate) allp: [(Vec<f32>, usize); 4],
    pub(crate) phaser: [[f32; 4]; 2],
    pub(crate) ph_fb: [f32; 2],
    pub(crate) ch_ph: f32,
    pub(crate) ph_ph: f32,
    pub(crate) eq: [[f32; 2]; 2],
    pub(crate) damp: [[f32; 2]; 2],
    pub(crate) comp: f32,
}

impl Fx {
    pub(crate) fn new(sr: f32) -> Self {
        let s = sr / 44100.0;
        let len = |n: usize| (n as f32 * s) as usize + 1;
        let c = [1116, 1188, 1277, 1356, 1139, 1211, 1300, 1379];
        let a = [556, 441, 579, 464];
        Fx {
            echo: Delay::new((sr * 4.0) as usize),
            chorus: Delay::new((sr * 0.1) as usize),
            pre: Delay::new((sr * 0.25) as usize),
            comb: std::array::from_fn(|i| (vec![0.0; len(c[i])], 0, 0.0)),
            allp: std::array::from_fn(|i| (vec![0.0; len(a[i])], 0)),
            phaser: [[0.0; 4]; 2],
            ph_fb: [0.0; 2],
            ch_ph: 0.0,
            ph_ph: 0.0,
            eq: [[0.0; 2]; 2],
            damp: [[0.0; 2]; 2],
            comp: 0.0,
        }
    }

    pub(crate) fn run(&mut self, p: &[f32; NP], bpm: f32, sr: f32, mut x: [f32; 2]) -> [f32; 2] {
        let on = |i: usize| p[i] > 0.5;
        let mix = |a: f32, b: f32, m: f32| a + (b - a) * m;
        if on(221) {
            let drive = 1.0 + p[35] * 20.0;
            let kind = (p[37] * 4.0).round() as u8;
            for s in x.iter_mut() {
                let v = *s * drive;
                let w = match kind {
                    1 => (v * PI * 0.5).sin(),
                    2 => v.clamp(-1.0, 1.0),
                    3 | 4 => {
                        let q = 2.0f32.powf(10.0 - p[35] * 8.0);
                        (v.clamp(-1.0, 1.0) * q).round() / q
                    }
                    _ => v.tanh(),
                };
                *s = mix(*s, w * 0.7, p[36]);
            }
        }
        if on(223) {
            self.ph_ph = (self.ph_ph + (0.02 * 500f32.powf(p[133])) / sr).fract();
            for ch in 0..2 {
                let lfo = (TAU * (self.ph_ph + ch as f32 * (p[134] - 0.5))).sin() * p[132];
                let f = (100.0 * 60f32.powf((p[129] + 0.4 * lfo).clamp(0.0, 1.0))).min(sr * 0.45);
                let t = (PI * f / sr).tan();
                let a = (t - 1.0) / (t + 1.0);
                let mut s = x[ch] + self.ph_fb[ch] * p[131] * 0.85;
                for z in self.phaser[ch].iter_mut() {
                    let y = a * s + *z;
                    *z = s - a * y;
                    s = y;
                }
                self.ph_fb[ch] = s;
                x[ch] = mix(x[ch], 0.5 * (x[ch] + s), p[130]);
            }
        }
        if on(218) {
            self.ch_ph = (self.ch_ph + (0.01 * 2750f32.powf(p[19])) / sr).fract();
            let base = (1.0 + 39.0 * p[14]) * 0.001 * sr;
            let y: [f32; 2] = std::array::from_fn(|ch| {
                let m = (TAU * (self.ch_ph + ch as f32 * 0.25 * p[20] * 2.0)).sin();
                self.chorus.read(ch, base * (1.0 + 0.6 * p[15] * m))
            });
            self.chorus
                .write(x[0] + y[0] * p[17] * 0.8, x[1] + y[1] * p[17] * 0.8);
            x = [mix(x[0], y[0], p[16] * 0.7), mix(x[1], y[1], p[16] * 0.7)];
        }
        if on(222) {
            for ch in 0..2 {
                let lf = (TAU * 13.75 * 64f32.powf(p[39]) / sr).min(1.0);
                let hf = (TAU * 440.0 * 64f32.powf(p[41]) / sr).min(1.0);
                self.eq[0][ch] += lf * (x[ch] - self.eq[0][ch]);
                self.eq[1][ch] += hf * (x[ch] - self.eq[1][ch]);
                let bass = 10f32.powf(p[38] * 15.0 / 20.0) - 1.0;
                let treble = 10f32.powf(p[40] * 15.0 / 20.0) - 1.0;
                x[ch] += self.eq[0][ch] * bass + (x[ch] - self.eq[1][ch]) * treble;
            }
        }
        if on(220) {
            let time = |v: f32| 0.0625 * 32f32.powf(v) * 4.0 * 60.0 / bpm.max(20.0) * sr;
            let spread = p[31] * 0.01 * sr;
            let y = [
                self.echo.read(0, time(p[32])),
                self.echo.read(1, time(p[33]) + spread),
            ];
            let hc = (TAU * 82.5 * 256f32.powf(p[27]) / sr).min(1.0);
            let lc = (TAU * 3.23 * 8192f32.powf(p[28]) / sr).min(0.9);
            let mut f = y;
            for ch in 0..2 {
                self.damp[0][ch] += hc * (f[ch] - self.damp[0][ch]);
                self.damp[1][ch] += lc * (self.damp[0][ch] - self.damp[1][ch]);
                f[ch] = (self.damp[0][ch] - self.damp[1][ch]) * p[26] * 0.95;
            }
            if on(29) {
                self.echo.write(0.5 * (x[0] + x[1]) + f[1], f[0]);
            } else {
                self.echo.write(x[0] + f[0], x[1] + f[1]);
            }
            x = [x[0] + y[0] * p[25], x[1] + y[1] * p[25]];
        }
        if on(224) {
            let pre = 1.0 + p[144] * 0.2 * sr;
            let input = (self.pre.read(0, pre) + self.pre.read(1, pre)) * 0.015;
            self.pre.write(x[0], x[1]);
            let fb = 0.72 + p[145] * 0.26;
            let d = p[142] * 0.6;
            let mut out = [0.0f32; 2];
            for (i, (buf, pos, lp)) in self.comb.iter_mut().enumerate() {
                let y = buf[*pos];
                *lp = y * (1.0 - d) + *lp * d;
                buf[*pos] = input + *lp * fb;
                *pos = (*pos + 1) % buf.len();
                out[i / 4] += y;
            }
            for (i, (buf, pos)) in self.allp.iter_mut().enumerate() {
                let ch = i / 2;
                let y = buf[*pos];
                buf[*pos] = out[ch] + y * 0.5;
                out[ch] = y - out[ch];
                *pos = (*pos + 1) % buf.len();
            }
            let w = p[146];
            let m = 0.5 * (out[0] + out[1]);
            x = [
                x[0] + mix(m, out[0], w) * p[143],
                x[1] + mix(m, out[1], w) * p[143],
            ];
        }
        if on(219) {
            let peak = x[0].abs().max(x[1].abs());
            let time = if peak > self.comp {
                0.0001 + 0.3 * p[21]
            } else {
                0.001 + 0.5 * p[23]
            };
            self.comp += (peak - self.comp) * (1.0 / (time * sr)).min(1.0);
            let over = 20.0 * self.comp.max(1e-6).log10() - (p[24] * 30.0 - 30.0);
            if over > 0.0 {
                let ratio = 1.0 + p[22] * 99.0;
                let g = 10f32.powf(-over * (1.0 - 1.0 / ratio) / 20.0);
                x = [x[0] * g, x[1] * g];
            }
        }
        x
    }
}
