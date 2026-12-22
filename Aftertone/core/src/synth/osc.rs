// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Oscillator polyBLEP dan noise.
use std::f32::consts::TAU;

#[inline]
pub(crate) fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

pub(crate) fn osc(wave: u8, t: f32, dt: f32, noise: &mut u32) -> f32 {
    let pulse =
        |w: f32| (if t < w { 1.0 } else { -1.0 }) + blep(t, dt) - blep((t + 1.0 - w).fract(), dt);
    let saw = || 2.0 * t - 1.0 - blep(t, dt);
    match wave {
        0 => (TAU * t).sin(),
        1 => saw(),
        2 => 4.0 * (t - 0.5).abs() - 1.0,
        3 => pulse(0.5),
        4 => pulse(0.25),
        5 => pulse(0.125),
        6 => 0.5 * (saw() + 4.0 * (t - 0.5).abs() - 1.0),
        _ => rand(noise),
    }
}

#[inline]
pub(crate) fn rand(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}
