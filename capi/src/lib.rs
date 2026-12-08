//! C ABI for the pure Rust eSpeak NG port.
//!
//! Exports the `libespeak-ng` symbols declared in `include/espeak-ng/*.h`.
//! Pointer handling is confined to `ptr`, `voicetab` and `delivery`.

mod api;
mod blocks;
mod delivery;
#[cfg(test)]
mod intonation_tests;
mod ops;
#[cfg(test)]
mod panic_tests;
mod phonemes;
mod ptr;
#[cfg(test)]
#[path = "../../tests/repo_data/load_from.rs"]
mod repo_data;
mod settings;
mod state;
mod synth;
mod types;
mod voicetab;
