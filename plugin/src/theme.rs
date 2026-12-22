// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

use nih_plug_egui::egui::Color32;

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color32,
    pub panel: Color32,
    pub well: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub on: Color32, // teks di atas accent
    pub dark: bool,
}

const fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const THEMES: [Theme; 4] = [
    Theme {
        name: "Neon green",
        bg: c(0x111615),
        panel: c(0x1a211e),
        well: c(0x121916),
        border: c(0x303c36),
        text: c(0xeef4ef),
        dim: c(0x86958c),
        accent: c(0xd1fb83),
        on: c(0x1b2820),
        dark: true,
    },
    Theme {
        name: "macOS dark",
        bg: c(0x1e1e20),
        panel: c(0x2a2a2d),
        well: c(0x19191b),
        border: c(0x414146),
        text: c(0xf5f5f7),
        dim: c(0x98989f),
        accent: c(0x0a84ff),
        on: c(0xffffff),
        dark: true,
    },
    Theme {
        name: "macOS light",
        bg: c(0xececee),
        panel: c(0xffffff),
        well: c(0xf4f4f6),
        border: c(0xd2d2d7),
        text: c(0x1d1d1f),
        dim: c(0x6e6e73),
        accent: c(0x007aff),
        on: c(0xffffff),
        dark: false,
    },
    Theme {
        name: "FL Studio",
        bg: c(0x2b353b),
        panel: c(0x3a464d),
        well: c(0x222b30),
        border: c(0x55646c),
        text: c(0xe6eef2),
        dim: c(0x9fb0b9),
        accent: c(0xff9b2f),
        on: c(0x2b1d0a),
        dark: true,
    },
];
