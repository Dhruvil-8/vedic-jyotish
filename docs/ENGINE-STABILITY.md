# Engine stability contract (0.1.0)

This document marks the reusable calculation core as **stable for
platform integration**. It is source-only: no crates.io/npm/Maven
release is implied.

## Public surface

| Crate | Role | Stability |
|---|---|---|
| `jyotish-engine` | Typed facade + endpoint dispatcher | **stable** |
| `jyotish-api` | Pure calculation service; REST/MCP behind features | **stable** |
| `jyotish-ephem` | `Ephemeris` trait + optional Swiss backend | **stable** |
| `jyotish-wasm` | Browser adapter (`wasm-bindgen`) | **stable adapter** |
| `jyotish-ffi` | Android/iOS adapter (UniFFI) | **stable adapter** |
| `jyotish-muhurta` | Electional evaluator | **stable** |
| Domain crates | Chart, panchanga, dasha, strengths, ... | stable API, additive fields allowed |

The platform adapters contain no astrology logic. The engine is the
single source of truth.

## Targets

| Target | Build | Verified |
|---|---|---|
| Native (Linux/Windows/macOS) | `cargo test --workspace --locked` | 433 passed, 26 ignored |
| Browser WASM | `cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release` | build + Node smoke |
| Android/iOS | `cargo ndk ... -p jyotish-ffi` + UniFFI | host check + Python smoke; CI Android build |
| REST/MCP | `cargo build --release -p jyotish-api` | full test suite + HF Docker package |

The FFI-free check is structural:

```bash
cargo check -p jyotish-ephem --no-default-features
cargo check -p jyotish-api --no-default-features
```

Neither may compile `sweph-sys`.

## Stable JSON contract

The canonical endpoint names are `jyotish_engine::ENDPOINTS` (19 pure
endpoints). They are accepted with or without `/api/v1/` and with `/`
or `_` separators.

New clients should prefer:

```text
POST /api/v1/chart/complete   -> schema "vedic-jyotish/chart-complete/1"
POST /api/v1/chart/muhurtha/evaluate
POST /api/v1/chart/panchanga
```

`chart/complete` returns the core chart plus rich panchanga, strength,
doshas, yogas, sphutas, bhava-chalit, Chara dasha and a Moon block in
one object. This is the web/desktop/skill aggregate.

## Defaults

- **Rise/set default: `hindu`** (PyJHora/Jagannatha Hora disc-centre,
  exact Swiss `swe_rise_trans` Hindu-rising flags), matching hosted
  PyJHora parity.
- **`apparent`** remains selectable for the civil/observational
  convention (upper limb + standard refraction).
- The selected mode drives sunrise/sunset, `vedic_time`, Choghadiya,
  Hora, muhurta windows and the muhurtha verdict.
- Chart defaults: Lahiri / Mean node / WholeSign /
  Sidereal365.256363004.

## Build and smoke

```bash
# Native
cargo test --workspace --locked

# Browser
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target nodejs --out-dir crates/jyotish-wasm/pkg-node \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
node crates/jyotish-wasm/js/smoke.mjs

# Android bindings (NDK required)
cargo ndk -t arm64-v8a build --release -p jyotish-ffi
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/aarch64-linux-android/release/libjyotish_ffi.so \
  --language kotlin --out-dir crates/jyotish-ffi/generated
```

## Not yet stable

These are deliberately outside the 0.1.0 stability promise:

- monthly panchanga calendar (`calculate_calendar`) and the 24-hour
  transition timeline;
- eclipse/extension endpoints in the WASM adapter (native REST/MCP and
  Android FFI have them);
- packaged Android AAR / web npm package;
- desktop shell (use REST or the Rust library).

## Licensing

AGPL-3.0-or-later. Swiss Ephemeris C/data carries Astrodienst's
AGPL/commercial terms. A proprietary web or Android distribution needs
separate permissions; an AGPL-compatible open-source app is fine.
