# Aftertone

Synthesizer VST3/CLAP ringan, ditulis dengan Rust, yang bisa membuka preset
Sylenth1 (`.fxp` dan `.fxb`).

- 4 oscillator dengan unison, filter A/B, envelope, 2 LFO, arpeggiator, efek
- Daftar preset dengan pencarian
- 4 tema: Neon green, macOS dark, macOS light, FL Studio

## Build

Pasang [Rust](https://rustup.rs) (Windows: sertakan Visual Studio C++ Build Tools), lalu:

```powershell
./scripts/build.ps1
```

Salin `dist/Aftertone.vst3` ke `C:\Program Files\Common Files\VST3\`, lalu scan
ulang plugin di DAW. Setiap push ke GitHub juga di-build otomatis; hasilnya ada
di tab Actions.

## Batasan

- Suaranya mirip, tidak identik dengan Sylenth1. Skala parameter diperkirakan.
- Hanya preset Sylenth1 dengan 243 parameter.
- Belum bisa menyimpan ke FXP. Ukuran jendela tetap 1280×840.
- Belum diuji di DAW Windows.

## Lisensi dan kredit

Copyright (C) 2026 Arsiix and Claude. Lisensi [GPL-3.0-or-later](LICENSE).

- [nih-plug](https://github.com/robbert-vdh/nih-plug) oleh Robbert van der Helm
  (binding VST3-nya berlisensi GPLv3)
- Peta parameter preset mengacu pada template publik Per Ivar Nerseth di
  [AudioVSTToolbox](https://github.com/perivar/AudioVSTToolbox)

Aftertone tidak berafiliasi dengan LennarDigital. Sylenth1 adalah merek dagang
milik pemiliknya. Repositori ini tidak menyertakan preset apa pun.
