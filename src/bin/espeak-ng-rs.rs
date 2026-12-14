//! `espeak-ng-rs` — Rust port of the eSpeak NG CLI. This target is always built (`cargo build`,
//! `cargo install --no-default-features`, or `cargo install --bin espeak-ng-rs`).

#![deny(
    clippy::cast_possible_truncation,
    clippy::indexing_slicing,
    clippy::unwrap_used
)]

include!("espeak_cli.rs");
