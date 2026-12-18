# Android (Kotlin) binding

`jyotish-ffi` is the only Android-specific crate. It owns the native
Swiss Ephemeris backend and calls the same `jyotish-engine` facade as
the REST server and the WASM adapter. No astrology logic lives in
Kotlin.

## Prerequisites

- Rust targets: `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
- Android NDK (r25+ recommended), `ANDROID_NDK_HOME` set
- `cargo install cargo-ndk`
- JDK 17+ and Android Studio for the app shell
- JNA AAR in the app (`net.java.dev.jna:jna:5.14.0@aar`); the generated
  Kotlin bindings use JNA

## Build the native library

From the repository root:

```bash
# arm64 (most phones)
cargo ndk -t arm64-v8a build --release -p jyotish-ffi

# all common ABIs
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 build --release -p jyotish-ffi
```

The libraries are under `target/<triple>/release/libjyotish_ffi.so`.

## Generate Kotlin bindings

```bash
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/aarch64-linux-android/release/libjyotish_ffi.so \
  --language kotlin \
  --out-dir crates/jyotish-ffi/generated
```

Copy the generated `uniffi/jyotish_ffi/*.kt` files into the app's
source set, and copy each `.so` into:

```text
app/src/main/jniLibs/arm64-v8a/libjyotish_ffi.so
app/src/main/jniLibs/armeabi-v7a/libjyotish_ffi.so
app/src/main/jniLibs/x86_64/libjyotish_ffi.so
```

## Ephemeris data

The engine needs Swiss Ephemeris `.se1` files. Two practical options:

1. **Subset (recommended for mobile, ~1.8 MB):** `sepl_18.se1` +
   `semo_18.se1` cover 1800–2399 CE. Ship them as Android assets and
   copy them to `context.filesDir/ephe` on first launch.
2. **Full set (~52 MB):** the repository `ephe/` directory, shipped as
   an asset pack or downloaded on first run.

Pass the extracted directory to the constructor. An empty path makes
the Swiss C library use its default path (and silently fall back to
Moshier if no files are found), so pass an explicit path in production.

```kotlin
val epheDir = File(context.filesDir, "ephe")
val engine = JyotishEngine(epheDir.absolutePath, "Lahiri", "Mean")
```

## Kotlin usage

```kotlin
import uniffi.jyotish_ffi.JyotishEngine

val request = """
{
  "birth_data": {
    "date": "01/01/1990", "time": "12:34", "city": "Delhi",
    "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
  },
  "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"}
}
""".trimIndent()

val chartJson = engine.chartFull(request)
val dashaJson = engine.dasha(request)
val eclipseJson = engine.eclipse("""
  {"kind":"solar","date":"01/01/2026","time":"12:00",
   "lat":28.6139,"lon":77.209,"timezone_offset_hours":5.5}
""".trimIndent())
```

Every method returns the same JSON contract as `POST /api/v1/...`.
`panchanga` defaults to the PyJHora/Jagannatha Hora Hindu-rising sunrise
(exact Swiss `swe_rise_trans`) and includes the `vedic_time` block; pass
`"rise_set_mode": "apparent"` for the civil upper-limb convention. Errors
are `FfiException` with the HTTP-style status embedded in the message
(`... (status 422)`).

## Licensing

The engine is AGPL-3.0-or-later and the Swiss Ephemeris data has
Astrodienst's AGPL/commercial terms. Distributing a closed-source
Android app with this library or the `.se1` files requires separate
permissions; an AGPL-compatible open-source app is fine.
