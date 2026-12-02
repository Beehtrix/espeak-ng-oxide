# espeak-ng-oxide-data-dicts

An aggregate of the eSpeak NG language dictionaries, embedded at compile time.
It is a data crate of [espeak-ng-oxide](https://github.com/ZirekHQ/espeak-ng-oxide), a pure Rust port of eSpeak NG.

It ships every dictionary in one crate. To embed only some languages, use the per-language features of the main crate instead:

```sh
cargo add espeak-ng-oxide --features bundled-data-en,bundled-data-uk
```

The data comes from upstream eSpeak NG. Documentation: <https://zirekhq.github.io/espeak-ng-oxide/>.

License: GPL-3.0-or-later.
