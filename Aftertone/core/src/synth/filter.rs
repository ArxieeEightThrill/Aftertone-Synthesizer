// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! State variable filter.

#[derive(Clone, Copy, Default)]
pub(crate) struct Svf {
    pub(crate) a: f32,
    pub(crate) b: f32,
}

impl Svf {
    #[inline]
    pub(crate) fn run(&mut self, x: f32, g: f32, k: f32, mode: u8) -> f32 {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        match mode {
            1 => v2,
            2 => v1 * k,
            _ => x - k * v1 - v2,
        }
    }
}
