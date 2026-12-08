# espeak-ng-oxide-capi

C ABI for the pure Rust eSpeak NG port: `libespeak-ng.so.1` / `libespeak-ng.a`
with the symbols of upstream's `speak_lib.h` and `espeak_ng.h`.

```sh
cargo build --release -p espeak-ng-oxide-capi
capi/scripts/package.sh /usr/local          # lib, headers, espeak-ng.pc
```

Cargo rejects hyphens in library names, so the build produces
`libespeak_ng_capi.{so,a}` (`.dylib` on macOS); `package.sh` installs them
under the C names (SONAME `libespeak-ng.so.1`; macOS `libespeak-ng.1.dylib`).  Headers are hand-written copies of the C
declarations (cbindgen cannot reproduce upstream's typedef and union layout).

## Differences from the C library

- `AUDIO_OUTPUT_PLAYBACK` / `AUDIO_OUTPUT_SYNCH_PLAYBACK` fail:
  `espeak_Initialize` returns -1 and `espeak_ng_InitializeOutput` returns
  `ENS_AUDIO_ERROR`.  Follow-up: an audio backend.
- `AUDIO_OUTPUT_RETRIEVAL` runs synthesis inside `espeak_Synth` on the calling
  thread; the callback fires before the call returns.  `espeak_Synchronize`
  and `espeak_IsPlaying` are therefore trivial.  Unique identifiers and the
  `MSG_TERMINATED` event follow C's retrieval mode.
- Initialization never calls `exit`; a missing data directory returns -1.
- Events: `SAMPLERATE`, `SENTENCE`, `WORD`, `MARK`, `END` and the buffer
  layout (60 ms buffers, one flush per clause) follow C.  Word positions come
  from the engine's scan of the input, so they drift where a token expands to
  several words, and `audio_position` can differ from C by a few ms.
- `espeak_Synth` honours character, word and sentence start positions;
  `end_position` is ignored.  After a character start, word numbers, some
  word starts and sentence events can differ from C.  `espeak_Synth_Mark` starts after the
  named `<mark>`.
- `espeak_SetParameter` stores values unclamped and returns -1 for the
  parameters C rejects (`espeakPUNCTUATION`, `espeakCAPITALS`, ...), as C does;
  the engine clamps when it uses them.
- `espeak_ng_SetOutputHooks`, `SetConstF0`, `SetRandSeed` and every
  `espeak_ng_Compile*` function except `CompileDictionary` return `ENS_NOT_SUPPORTED`.
- With `espeak_SetPhonemeTrace` bit 3 set, SSML requests print no `Replace:` lines.
- Invalid pointers are not detected; null pointers return error codes.
