// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Envelope ADSR.

pub(crate) fn env_time(v: f32) -> f32 {
    0.001 + v * v * v * 12.0
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Env {
    pub(crate) v: f32,
    pub(crate) stage: u8, // 0 mati, 1 attack, 2 decay, 3 release
}

impl Env {
    /// p = [attack, decay, release, sustain]
    pub(crate) fn step(&mut self, p: &[f32], dt: f32) -> f32 {
        match self.stage {
            1 => {
                self.v += dt / env_time(p[0]);
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = 2;
                }
            }
            2 => self.v += (p[3] - self.v) * (dt * 5.0 / env_time(p[1])).min(1.0),
            3 => {
                self.v -= self.v * (dt * 5.0 / env_time(p[2])).min(1.0);
                if self.v < 0.0003 {
                    self.v = 0.0;
                    self.stage = 0;
                }
            }
            _ => {}
        }
        self.v
    }
}
