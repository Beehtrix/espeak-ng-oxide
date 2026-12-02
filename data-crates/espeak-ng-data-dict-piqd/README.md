# espeak-ng-oxide-data-dict-piqd

The compiled eSpeak NG dictionary `piqd_dict` for the language code `piqd`, embedded at compile time.
It is a data crate of [espeak-ng-oxide](https://github.com/ZirekHQ/espeak-ng-oxide), a pure Rust port of eSpeak NG.

## Usage

Most users enable it through the main crate:

```sh
cargo add espeak-ng-oxide --features bundled-data-piqd
```

To write the dictionary to disk yourself:

```rust,no_run
espeak_ng_oxide_data_dict_piqd::install(std::path::Path::new("/tmp/espeak-data")).unwrap();
```

The data comes from upstream eSpeak NG. Documentation: <https://zirekhq.github.io/espeak-ng-oxide/>.

License: GPL-3.0-or-later.
