# jyotish-ffi

UniFFI adapter for Android (Kotlin) and Apple (Swift). It owns one
`SwissEphemeris` backend and calls the shared `jyotish-engine` facade;
no astrology logic lives in the platform shell.

## Build and generate bindings

```bash
cargo build -p jyotish-ffi
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/debug/libjyotish_ffi.so \
  --language kotlin --out-dir crates/jyotish-ffi/generated
```

Use the platform library path (`libjyotish_ffi.so` on Linux/Android,
`jyotish_ffi.dll` on Windows, `libjyotish_ffi.dylib` on macOS) and the
matching `--language kotlin` or `--language swift`.

For Android, see [`android/README.md`](android/README.md). The Kotlin
bindings use JNA; add `net.java.dev.jna:jna:5.14.0@aar` to the app.

## Host smoke test

The generated Python bindings are a quick way to verify the FFI object
on the host before packaging:

```bash
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/debug/jyotish_ffi.dll \
  --language python --out-dir crates/jyotish-ffi/generated-python
cp target/debug/jyotish_ffi.dll crates/jyotish-ffi/generated-python/
python crates/jyotish-ffi/scripts/smoke.py
```

The checked-in `scripts/smoke.py` example builds a Delhi chart and
prints the ascendant, planet count and house count. With the
bundled `ephe/` data it returns the exact Swiss ascendant
(`355.888558°` for the reference birth), which is the same value the
REST oracle reports.

## API

`JyotishEngine(ephePath, ayanamsa, nodeType)` then:

- `chartFull`, `chartRasi`, `chartVarga`, `panchanga`, `muhurta`,
  `dasha`, `transits`, `compatibility`, `eclipse`
- `dispatch(endpoint, requestJson)` for all 48 endpoint names
  (`endpoints()` returns the list)
- `version()`

Every method returns the same JSON string as the REST API. Errors are
`FfiException` with the HTTP-style status embedded in the message.
