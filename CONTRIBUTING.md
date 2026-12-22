# Mengembangkan Aftertone

| Mau mengubah | File |
|---|---|
| Pembaca FXP/FXB | `core/src/preset.rs` |
| Suara, arpeggiator, modulasi | `core/src/synth/mod.rs` |
| Oscillator, envelope, filter | `core/src/synth/{osc,envelope,filter}.rs` |
| Efek | `core/src/synth/fx.rs` |
| Tata letak UI | `plugin/src/ui/mod.rs` |
| Knob dan widget | `plugin/src/ui/widgets.rs` |
| Warna tema | `plugin/src/theme.rs` |
| Parameter host, MIDI, state | `plugin/src/lib.rs` |

Parameter disimpan sebagai array 243 angka (0..1) dengan urutan Sylenth1.

Aturan thread audio: jangan alokasi memori, jangan baca file, jangan menunggu lock.

Sebelum commit: `cargo fmt` dan `cargo test -p aftertone-core`.

Ide berikutnya: kalibrasi kurva parameter, jendela bisa diubah ukurannya,
simpan preset, FFT di scope, filter B di UI.
