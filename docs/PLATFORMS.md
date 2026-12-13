# One engine, three shells: native, WASM and Android

The repository now has **one calculation engine** and thin platform
adapters. No platform owns a second copy of the astrology logic.

```text
                 REST / axum (native)      jyotish-api (server feature)
                         │
Browser ── wasm-bindgen ─┼──> jyotish-engine ──> jyotish-api::service ──> domain crates
                         │                         (pure, FFI-free)
Android ── UniFFI ───────┘
                         │
                  Ephemeris trait (jyotish-ephem)
                   ├─ SwissEphemeris (native/Android, optional `swiss`)
                   └─ JS provider (WASM, wasm-bindgen)
```

## Crates

| Crate | Role | Swiss FFI? |
|---|---|---|
| `jyotish-ephem` | `Ephemeris` trait + pure data types | optional (`swiss` feature) |
| `jyotish-api` | Pure JSON calculation layer; REST/MCP behind `server` | optional (`swiss`) |
| `jyotish-engine` | Typed facade + stable endpoint dispatcher | no |
| `jyotish-wasm` | Browser adapter (`wasm-bindgen`) | no |
| `jyotish-ffi` | Kotlin/Swift adapter (`UniFFI`) | yes (native) |

`cargo check -p jyotish-api --no-default-features` and
`cargo build -p jyotish-wasm --target wasm32-unknown-unknown` must not
compile `sweph-sys`. That is the structural check that the engine is
really shared.

## The shared contract

All three shells accept and return the **same JSON** as the hosted
service. The engine adds a stable endpoint dispatcher:

```rust
let engine = jyotish_engine::Engine::new(backend);
let out = engine.dispatch("chart/full", &request)?; // Value
let out = engine.dispatch_json("/api/v1/chart/full", &request_json)?;
```

Endpoint names are accepted with or without `/api/v1/`, and with `/`
or `_` separators. `Engine::chart_full`, `chart_rasi`, `panchanga`,
`vedic_clock` and `dasha` are typed conveniences; `dispatch` covers
every pure endpoint (19 names, see `jyotish_engine::ENDPOINTS`).

The Vedic clock is **engine-side**, not a client reimplementation:
`panchanga` returns a `vedic_time` block (ishta ghati, ghati/vighati/
vipal, prahar and muhurta) derived from the same sunrise/sunset used
for the rest of the response. REST, WASM and Android therefore agree
by construction; a client only renders and ticks the display.

## Browser WASM

The browser cannot link the Swiss C library through
`wasm32-unknown-unknown`. Instead the Rust engine runs in WASM and
receives ephemeris values from a JavaScript provider:

```js
import init, { WasmEngine } from './pkg/jyotish_wasm.js';
await init();

const provider = {
  planetLongitude(jdUt, planet) { /* swisseph JS */ },
  houses(jdUt, lat, lon, hsys) { /* optional */ },
  riseSetHindu(jdUt, body, rising, lat, lon, elevation) { /* optional */ },
};

const engine = new WasmEngine(provider);
const chart = JSON.parse(engine.chartFull(JSON.stringify(request)));
```

- Required: `planetLongitude(jdUt, planet)`.
- Optional: `planetLongitudeSpeed`, `planetLongitudeAndSpeed`,
  `houses`, `riseSetHindu`, `riseSetApparent`.
- Missing optional methods degrade to the engine's documented
  approximations (legacy lagna, geometric sunrise); they never
  fabricate Swiss-parity values.
- For parity, back the provider with a proven JS Swiss Ephemeris
  package (`swisseph` / a WASM build). The engine code stays the same.

Build:

```bash
rustup target add wasm32-unknown-unknown
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir crates/jyotish-wasm/pkg \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
node crates/jyotish-wasm/js/smoke.mjs   # headless contract smoke test
```

The generated `pkg/` is ignored; rebuild it from source.

### Data strategy

WASM cannot bundle the full 52 MiB `ephe/` set sensibly. Use the JS
provider's own data (the Swiss JS package ships/caches what it needs),
or a reduced 1800–2399 CE subset (`sepl_18.se1` + `semo_18.se1`,
~1.8 MB) if the provider reads `.se1` files. The Rust engine does not
bundle ephemeris data.

## Android

Android is the lower-risk native path: the Swiss C library
cross-compiles with the NDK, and `jyotish-ffi` exposes the engine over
UniFFI. See `crates/jyotish-ffi/android/README.md`.

```bash
cargo ndk -t arm64-v8a build --release -p jyotish-ffi
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/aarch64-linux-android/release/libjyotish_ffi.so \
  --language kotlin --out-dir crates/jyotish-ffi/generated
```

Kotlin:

```kotlin
val engine = JyotishEngine(epheDir.absolutePath, "Lahiri", "Mean")
val chart = engine.chartFull(requestJson)
val eclipse = engine.eclipse(eclipseRequestJson)
```

The FFI object also dispatches the native-only eclipse and
`ext/...` endpoints, so Android has the full service surface, not a
reduced one.

## What has been verified

- `cargo test --workspace`: 433 passed, 26 ignored (the ignored tests
  need Swiss data files).
- `cargo check -p jyotish-api --no-default-features` and the
  `wasm32-unknown-unknown` build both succeed **without** `sweph-sys`
  in the dependency graph.
- WASM release build + `wasm-bindgen` output is ~1.6 MB; the Node
  smoke test dispatches `chart/rasi` and, when the provider supplies
  houses, returns the exact Delhi ascendant `355.888558°`.
- The UniFFI adapter was exercised on the host through generated
  Python bindings: the same `chart/rasi` request returns
  `355.888558°`, 9 planets and 12 houses, and advertises 48 endpoint
  names (19 pure + 2 eclipse + 27 extension).

## CI

- `wasm` job: builds `jyotish-wasm` for `wasm32-unknown-unknown` and
  checks that `jyotish-ephem` builds with `--no-default-features`.
- `android` job: installs the NDK, adds the Android targets, builds
  `jyotish-ffi` for `aarch64-linux-android`, and generates Kotlin
  bindings.
- Existing native jobs run the full test suite and build the server.

## Licensing

The workspace is AGPL-3.0-or-later. The Swiss Ephemeris C library and
`.se1` data carry Astrodienst's AGPL/commercial dual terms. A browser
WASM bundle served to users and an Android app that bundles the
engine are distributions: an AGPL-compatible open-source app is fine;
a proprietary app needs separate permissions from the project authors
and Astrodienst. This is a product decision, not a build detail.
