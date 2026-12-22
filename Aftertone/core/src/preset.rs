// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Arsiix and Claude

//! Pembaca preset Sylenth1 (FXP = 1 patch, FXB = 1 bank).
//! Peta parameter: template publik Per Ivar Nerseth (perivar/AudioVSTToolbox).
pub const NP: usize = 243;

#[derive(Clone, Copy)]
pub struct Patch {
    pub p: [f32; NP],
    pub name: [u8; 32],
}

impl Patch {
    pub fn name_str(&self) -> String {
        let n = self.name.iter().position(|&c| c == 0).unwrap_or(32);
        self.name[..n].iter().map(|&c| c as char).collect()
    }
    pub fn set_name(&mut self, s: &str) {
        self.name = [0; 32];
        for (d, c) in self.name.iter_mut().zip(s.bytes()) {
            *d = c;
        }
    }
    /// Patch awal: satu saw, filter terbuka.
    pub fn init() -> Self {
        let mut p = [0.0f32; NP];
        for i in [3, 7, 59, 64, 68, 69, 70, 74, 78, 91] {
            p[i] = 0.8;
        }
        for i in [2, 6] {
            p[i] = 0.3;
        }
        for base in [81, 93, 105, 117] {
            for off in [1, 3, 4, 5] {
                p[base + off] = 0.5;
            }
            p[base + 9] = 0.125;
            p[base + 11] = 0.143;
        }
        for i in [42, 48, 60, 65, 137, 165] {
            p[i] = 0.5;
        }
        for i in 165..181 {
            p[i] = 0.5;
        }
        for i in 181..197 {
            p[i] = 0.787;
        }
        for i in [
            197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 208, 209, 211, 212, 214, 215,
        ] {
            p[i] = 0.5;
        }
        p[54] = 1.0; // master cutoff
        p[46] = 0.333; // lowpass A
        p[44] = 0.0;
        p[50] = 1.0;
        p[139] = 0.5; // 8 suara
        let mut s = Patch { p, name: [0; 32] };
        s.set_name("Init");
        s
    }
}

#[derive(Clone)]
pub struct Bank {
    pub patches: Vec<Patch>,
}

fn be(d: &[u8], o: usize) -> Result<u32, String> {
    d.get(o..o + 4)
        .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
        .ok_or_else(|| "File terpotong".into())
}

/// Satu record: 243 float little-endian lalu nama 32 byte.
fn record(r: &[u8]) -> Result<Patch, String> {
    if r.len() < NP * 4 + 32 {
        return Err("Data patch terpotong".into());
    }
    let mut p = [0.0; NP];
    for (i, v) in p.iter_mut().enumerate() {
        let f = f32::from_le_bytes(r[i * 4..i * 4 + 4].try_into().unwrap());
        *v = if f.is_finite() {
            f.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    let mut name = [0; 32];
    name.copy_from_slice(&r[NP * 4..NP * 4 + 32]);
    Ok(Patch { p, name })
}

impl Bank {
    pub fn parse(d: &[u8]) -> Result<Bank, String> {
        if d.len() < 60 || &d[0..4] != b"CcnK" {
            return Err("Bukan file FXP/FXB".into());
        }
        if &d[16..20] != b"syl1" {
            return Err(
                "Preset ini bukan dari Sylenth1 (format plugin lain tidak bisa dibaca)".into(),
            );
        }
        let size_at = match &d[8..12] {
            b"FPCh" => 56,
            b"FBCh" => 156,
            _ => return Err("Jenis FXP/FXB ini belum didukung".into()),
        };
        let len = be(d, size_at)? as usize;
        let chunk = d.get(size_at + 4..).ok_or("File terpotong")?;
        let chunk = &chunk[..len.min(chunk.len())];
        if chunk.len() < 20 || &chunk[..4] != b"1lys" {
            return Err("Isi preset tidak dikenali".into());
        }
        let le = |o: usize| u32::from_le_bytes(chunk[o..o + 4].try_into().unwrap()) as usize;
        if le(12) != NP {
            return Err(format!(
                "Versi Sylenth lama/beda ({} parameter) belum didukung",
                le(12)
            ));
        }
        let body = &chunk[20..];
        let count = if size_at == 56 {
            1
        } else {
            be(d, 24)? as usize
        };
        if count == 0 || count > 4096 {
            return Err("Jumlah program tidak wajar".into());
        }
        let stride = if count == 1 {
            body.len()
        } else {
            body.len() / count
        };
        if stride < NP * 4 + 32 {
            return Err("Data bank terpotong".into());
        }
        let patches = (0..count)
            .map(|i| record(&body[i * stride..]))
            .collect::<Result<_, _>>()?;
        Ok(Bank { patches })
    }
}
