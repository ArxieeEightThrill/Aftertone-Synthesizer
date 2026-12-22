// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

use aftertone_core::*;

/// FXP buatan sendiri, supaya tes jalan tanpa preset berbayar.
fn fxp() -> Vec<u8> {
    let mut chunk = b"1lys".to_vec();
    for v in [3000u32, 1, NP as u32, 5] {
        chunk.extend(v.to_le_bytes());
    }
    let patch = Patch::init();
    for v in patch.p {
        chunk.extend(v.to_le_bytes());
    }
    chunk.extend(patch.name);
    let mut d = vec![0u8; 60];
    d[0..4].copy_from_slice(b"CcnK");
    d[8..12].copy_from_slice(b"FPCh");
    d[16..20].copy_from_slice(b"syl1");
    d[56..60].copy_from_slice(&(chunk.len() as u32).to_be_bytes());
    d.extend(chunk);
    d
}

fn peak(patch: Patch) -> f32 {
    let mut e = Engine::new(44100.0);
    e.patch = patch;
    e.note_on(60, 0.9);
    let (mut l, mut r) = (vec![0.0; 44100], vec![0.0; 44100]);
    e.process(&mut l, &mut r);
    l.iter().chain(&r).fold(0.0, |a, &x| {
        assert!(x.is_finite());
        a.max(x.abs())
    })
}

#[test]
fn fxp_terbaca_dan_berbunyi() {
    let bank = Bank::parse(&fxp()).unwrap();
    assert_eq!(bank.patches[0].name_str(), "Init");
    let p = peak(bank.patches[0]);
    assert!(p > 0.005 && p <= 1.01);
}

#[test]
fn file_rusak_tidak_panic() {
    let d = fxp();
    for n in 0..d.len() {
        let _ = Bank::parse(&d[..n]);
    }
}

/// Taruh preset sendiri di folder `presets/` (tidak ikut ke git).
#[test]
fn preset_lokal_berbunyi() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../presets");
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let ext = f.path().extension().map(|e| e.to_ascii_lowercase());
        if !matches!(ext.as_ref().and_then(|e| e.to_str()), Some("fxp" | "fxb")) {
            continue;
        }
        let bank = Bank::parse(&std::fs::read(f.path()).unwrap()).unwrap();
        let silent = bank.patches.iter().filter(|p| peak(**p) < 0.005).count();
        println!(
            "{:?}: {} patch, {silent} senyap",
            f.file_name(),
            bank.patches.len()
        );
    }
}
