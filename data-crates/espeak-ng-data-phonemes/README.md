# espeak-ng-oxide-data-phonemes

The core eSpeak NG phoneme tables, language definitions and voice definitions shared by every language, embedded at compile time.
It is a data crate of [espeak-ng-oxide](https://github.com/ZirekHQ/espeak-ng-oxide), a pure Rust port of eSpeak NG.

| File | Description |
|------|-------------|
| `phondata` | Formant frame sequences and WAV samples |
| `phonindex` | Phoneme bytecode index |
| `phontab` | Phoneme name and attribute table |
| `intonations` | Intonation contour data |
| `lang/*` | Language definition files |
| `voices/*` | Voice definition files |
| `mbrola_ph/*` | MBROLA phoneme mappings |

## Usage

Any `bundled-data-*` feature of the main crate pulls it in:

```sh
cargo add espeak-ng-oxide --features bundled-data-en
```

To write the files to disk yourself:

```rust,no_run
espeak_ng_oxide_data_phonemes::install(std::path::Path::new("/tmp/espeak-data")).unwrap();
```

The data comes from upstream eSpeak NG. Documentation: <https://zirekhq.github.io/espeak-ng-oxide/>.

License: GPL-3.0-or-later.
