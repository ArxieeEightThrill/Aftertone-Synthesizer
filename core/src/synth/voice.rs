// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Data satu suara dan parameter dari host.
use super::{envelope::Env, filter::Svf, UNI};

#[derive(Clone, Copy, Default)]
pub(crate) struct Voice {
    pub(crate) note: u8,
    pub(crate) vel: f32,
    pub(crate) gate: bool,
    pub(crate) age: u64,
    pub(crate) pitch: f32,
    pub(crate) phase: [[f32; UNI]; 4],
    pub(crate) amp: [Env; 2],
    pub(crate) modenv: [Env; 2],
    pub(crate) filt: [[[Svf; 2]; 2]; 2], // [filter][kanal][tahap]
    pub(crate) g: [f32; 2],
    pub(crate) k: [f32; 2],
    pub(crate) inc: [[f32; UNI]; 4],
    pub(crate) gain: [[[f32; 2]; UNI]; 4],
    pub(crate) level: [f32; 2],
    pub(crate) noise: u32,
}

/// Parameter tambahan dari host (automation).
#[derive(Clone, Copy)]
pub struct Macro {
    pub volume: f32,
    pub cutoff: f32,
    pub reso: f32,
    pub attack: f32,
    pub release: f32,
}

impl Default for Macro {
    fn default() -> Self {
        Macro {
            volume: 0.8,
            cutoff: 0.0,
            reso: 0.0,
            attack: 0.0,
            release: 0.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Held {
    pub(crate) note: u8,
    pub(crate) vel: f32,
}
