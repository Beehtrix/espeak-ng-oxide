# espeak-ng-oxide-data-dict-ca

The compiled eSpeak NG dictionary `ca_dict` for the language code `ca`, embedded at compile time.
It is a data crate of [espeak-ng-oxide](https://github.com/ZirekHQ/espeak-ng-oxide), a pure Rust port of eSpeak NG.

## Usage

Most users enable it through the main crate:

```sh
cargo add espeak-ng-oxide --features bundled-data-ca
```

To write the dictionary to disk yourself:

```rust,no_run
espeak_ng_oxide_data_dict_ca::install(std::path::Path::new("/tmp/espeak-data")).unwrap();
```

The data comes from upstream eSpeak NG. Documentation: <https://zirekhq.github.io/espeak-ng-oxide/>.

License: GPL-3.0-or-later.
