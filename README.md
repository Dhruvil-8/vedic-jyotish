# vedic-jyotish

A Rust engine for Vedic astrology calculations, built to match PyJHora
outputs. The discrete rule arithmetic (nakshatra/pada partition, varga rules,
dasha seed fractions) is specified and checked in Lean 4.

Note: this project is a Rust reimplementation of PyJHora's Vedic astrology
calculations, developed with LLM assistance and verified against the PyJHora
Python oracle and the Swiss Ephemeris.

Note: this is an AI-assisted implementation. Human expert verification and
independent Jyotish verification are still pending; treat the automated tests
and documented classical corrections as engineering evidence, not a substitute
for review by qualified Jyotish experts.

Status: 0.1.0, not published yet.

## Included

- Sidereal charts D1-D60, panchanga, all dasha families, strengths, sphutas,
  doshas, argala, yogas, compatibility, longevity, annual/Tajaka charts,
  eclipses, vratha observances, Pancha Pakshi, Surya Siddhanta and Khanda
  Khaadyaka.
- A REST + MCP service binary (`jyotish-api`).
- One typed engine facade (`jyotish-engine`) shared by a browser WASM
  adapter (`jyotish-wasm`) and an Android/iOS UniFFI adapter
  (`jyotish-ffi`).
- Library crates plus a `vedic-jyotish` umbrella crate with feature flags.

## Quick start

Build and run the service:

```bash
cargo build --release -p jyotish-api
EPHE_PATH=/path/to/ephe PORT=7860 ./target/release/jyotish-api serve
```

Request a chart:

```bash
curl -s -X POST http://localhost:7860/api/v1/chart/full \
  -H 'Content-Type: application/json' \
  -d @crates/jyotish-api/samples/chart_full.json
```

MCP runs over stdio with `./target/release/jyotish-api mcp`, or over HTTP at
`POST /mcp/`.

## Live API & MCP (Hugging Face Spaces)

- Base URL: `https://dhruvil8-vedicjyotish.hf.space`
- MCP endpoint (49 tools, JSON-RPC 2.0): `POST https://dhruvil8-vedicjyotish.hf.space/mcp/`
- Full AI-agent reference of all REST & MCP endpoints, request shapes, and profile options: [`llms.txt`](./llms.txt)
- Health & ephemeris status: `GET /health`, `GET /readyz`, `GET /api/v1/capabilities`

## Library use

```toml
[dependencies]
vedic-jyotish = { path = "crates/vedic-jyotish", features = ["full"] }
```

```rust
use vedic_jyotish::core::nakshatra_pada;

let (nak_idx, pada) = nakshatra_pada(306.782481);
assert_eq!((nak_idx, pada), (23, 1));
```

`full` enables the domain crates and the typed `engine` facade but not
the Swiss FFI backend; add the `swiss` feature for that. Individual
crates can also be used directly.

With any backend implementing `jyotish_ephem::Ephemeris`:

```rust
use vedic_jyotish::engine::Engine;

let engine = Engine::new(backend);
let out = engine.dispatch("chart/full", &request)?; // serde_json::Value
```

The same facade is what the REST, WASM and Android shells call.

## Platforms: one engine, three shells

The same Rust calculation core now runs in three places:

- **Native REST/MCP** — `jyotish-api` (axum) with the Swiss backend.
- **Browser WASM** — `jyotish-wasm` (`wasm-bindgen`); the page supplies
  ephemeris values through a small JS provider (e.g. a Swiss Ephemeris
  JS/WASM package).
- **Android/iOS** — `jyotish-ffi` (UniFFI); Kotlin/Swift call the same
  engine with the native Swiss backend.

`jyotish-engine` is the typed facade all three call. No platform has a
second copy of the astrology logic. See
[docs/PLATFORMS.md](docs/PLATFORMS.md) for the contract, build
commands, ephemeris-data strategy and licensing notes, and
[docs/ENGINE-STABILITY.md](docs/ENGINE-STABILITY.md) for the stable
0.1.0 surface and target matrix.

```bash
# Browser
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir crates/jyotish-wasm/pkg \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm

# Android (needs NDK + cargo-ndk)
cargo ndk -t arm64-v8a build --release -p jyotish-ffi
cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library target/aarch64-linux-android/release/libjyotish_ffi.so \
  --language kotlin --out-dir crates/jyotish-ffi/generated
```

## Workspace

One workspace, 24 crates, one lockfile.

| Crate | Purpose |
|---|---|
| `jyotish-core` | Signs, nakshatra/pada, DMS, varga rules, solar crossings |
| `jyotish-panchanga` | Panchanga, rise/set, muhurtas, sankranti |
| `jyotish-ephem` | Swiss Ephemeris backend and `Ephemeris` trait |
| `jyotish-dashas` | Vimshottari and graha dashas |
| `jyotish-chart` | Charts, ashtakavarga, arudhas, special lagnas |
| `jyotish-rasi-dashas` | Rasi dasha systems |
| `jyotish-strengths` | Shadbala, vargeeya, bhava and aspect strengths |
| `jyotish-sphuta` | Sphutas, upagrahas, doshas, argala |
| `jyotish-match` | Compatibility |
| `jyotish-yogas` | Ava-Saha and classical yoga catalogue |
| `jyotish-longevity` | Longevity classification |
| `jyotish-annual` | Annual dashas and Sudarsana |
| `jyotish-tajaka` | Tajaka charts, sahams, yogas |
| `jyotish-eclipse` | Eclipse search |
| `jyotish-vratha` | Festival and vratha observances |
| `jyotish-khanda` | Khanda Khaadyaka ahargana |
| `jyotish-pancha-paksha` | Pancha Pakshi |
| `jyotish-surya-siddhanta` | Surya Siddhanta models |
| `jyotish-api` | Pure JSON calculation layer; REST + MCP behind `server` |
| `jyotish-engine` | Typed facade + stable endpoint dispatcher (all platforms) |
| `jyotish-wasm` | Browser adapter (`wasm-bindgen`) |
| `jyotish-ffi` | Android/iOS adapter (UniFFI) |
| `vedic-jyotish` | Umbrella facade |

## Verification

- `cargo test --workspace`: 532 passed, 28 ignored (the ignored tests need
  Swiss Ephemeris data files).
- Lean: 608 public theorems and 361 definitions (plus 8 private helper lemmas), build green, no `sorry`; verified single-file CLI (`lake exe leanSpecCli`) with 730 differential checks passing; modular `LeanSpecFull` suite adds 82 public theorems / 139 definitions with 1,425 checks passing.
- Endpoint parity matrix against the hosted PyJHora service: 0 failures.
  Remaining differences are listed in [docs/API.md](docs/API.md).
- Accuracy details and tolerances are in the API and Lean documents.

## Performance

Local HTTP benchmark on the same 4-core laptop (Ryzen 5 2500U), release
build, Ujjain reference chart, identical payloads, medians/ranges after
warm-up. Python is the hosted
PyJHora FastAPI service (uvicorn, its own in-process chart cache); Rust is
`jyotish-api serve` with the bundled Swiss data.

| Measure | Rust | Python |
|---|---|---|
| Startup to first 200 OK | 0.02-0.6 s | 6.7 s |
| `chart/full`, first request | 0.13-0.23 s | 0.37-0.42 s |
| `chart/full`, unique charts | 0.13-0.18 s | 0.36-0.38 s |
| `chart/full`, cached repeat | 3.5-5.2 ms | 34-41 ms |
| `panchanga` | 52-136 ms | 224-249 ms |
| `dasha` level 1 | 9.7-10 ms | 11-16 ms |
| `strength` | 55-56 ms | 75-117 ms |
| RSS at startup | 5.8-6.7 MB | 90-97 MB |
| RSS after 200 unique charts | 28-31 MB | 96 MB |

Ranges span repeated local runs under different background load. Startup
includes process launch to the first 200 OK, so the low end is a warm
process and the high end is a loaded machine. Sequential throughput is
about 5-7 unique charts/s; eight simultaneous requests serialize on the
single event loop (median latency ~2.3 s), so concurrency does not raise
throughput. Scale with separate processes/containers, not threads.

A 200-request sequential run plus 40 concurrent requests completed with zero
failures. Machine load moves these numbers by tens of percent; the ratios are
the reliable part.

### Rust revalidation (2026-12-30)

Rerun after the exact-integer production wiring using
`scripts/bench_api.py` on the same Ryzen 5 2500U (release build, bundled
`ephe/`, one keep-alive HTTP connection, 200 unique `chart/full` requests):

| Measure | Revalidated Rust | Old Rust baseline |
|---|---:|---:|
| Startup to `/readyz` 200 | 0.01 s median (0.01-0.22) | 0.02-0.6 s |
| `chart/full`, first request | 188 ms | 130-230 ms |
| `chart/full`, unique charts | 66 ms median (63-140) | 130-180 ms |
| `chart/full`, cached repeat | 0.58 ms median (0.49-0.82) | 3.5-5.2 ms |
| `panchanga` | 2.57 ms median (2.15-3.20) | 52-136 ms |
| `dasha` level 1 | 3.40 ms median (3.08-3.92) | 9.7-10 ms |
| `strength` | 3.45 ms median (3.25-41.85) | 55-56 ms |
| RSS at startup | 7.21 MB | 5.8-6.7 MB |
| RSS after 200 unique charts | 28.32 MB | 28-31 MB |
| 200 sequential / 40 concurrent | 14.41 s, 13.88 charts/s, 0 failures / 40/40 OK in 82 ms | zero failures |

The harness measures client-perceived round-trip latency over one persistent
connection, so short/cached endpoint times are lower than the earlier
one-shot measurements; treat that as a client-overhead methodology
difference, not purely a compute speedup. `chart/full` first request and RSS
after 200 unique charts stay within the old range, RSS at startup is about
0.5 MB higher, and no Rust metric regressed materially.

Two implementation details drive most of the gap:

- The Swiss Ephemeris path is applied once per process/path instead of before
  every calculation. `swe_set_ephe_path` internally calls `swe_close()`, so
  re-applying it per calculation closed every ephemeris file and dropped its
  caches (about 8 s per `chart/full` on this machine before the fix).
- Solar crossings use a mean-motion seed and a safeguarded Newton solve with
  the exact solar speed, instead of a 2-day scan plus bisection. This is both
  faster and more accurate: crossings are solved to well below 1e-9 day,
  versus the previous 1e-7 day bisection tolerance.

`chart/full` also mirrors the hosted 1-hour, 512-entry result cache (serialized
response bytes, so an entry costs about 90 KB rather than a parsed JSON tree).
Requests that include live `transits` bypass the cache.

## Operational notes

- `GET /healthz` is liveness; `GET /readyz` reports whether the configured
  ephemeris directory is usable and returns 503 if it is missing.
- `SIGTERM` / Ctrl-C trigger a graceful shutdown that stops accepting new
  connections and drains in-flight requests.
- A handler panic is logged and returned as JSON `500`; it does not take down
  the process or drop the connection.
- `LOG_REQUESTS=true` emits one stderr access-log line per request.
- The service is intentionally one process / one event-loop. Swiss Ephemeris
  keeps process-global C state, so scale out with separate processes or
  containers rather than threads; each process has its own cache and limiter.

## Ephemeris data

The full Swiss Ephemeris data set is bundled in `ephe/` at the repository
root (61 files, about 52 MiB, including the `.se1` century files and the
fixed-star/auxiliary tables). When `EPHE_PATH` is unset, the API auto-detects
`ephe/` (or `../ephe`) relative to the working directory, so a fresh clone
runs without extra setup.

Set `EPHE_PATH` to use your own Swiss Ephemeris directory instead. Without
any data the C library falls back to Moshier; results remain finite but are
not parity-grade. The data files are Astrodienst's, redistributed under the
AGPL-3.0 terms described in `NOTICE`.

## Documentation

- [API reference](docs/API.md)
- [OpenAPI 3.1 specification](docs/openapi.json)
- [Accuracy and parity](docs/ACCURACY.md)
- [Lean verification summary](docs/LEAN-VERIFICATION.md)

## Limitations

- Charts use whole-sign houses; every PyJHora bhava/house method (numeric
  1-5, western codes, Sripathi/KP) is available through the bhava-span
  extension endpoint and the bhava-chalit `method` option.
- `dasha_year` applies to Vimshottari and graha dasha systems; rasi and
  annual dashas keep their fixed year model in this release.
- Eclipse magnitude is published for solar-local (IMCCE/NASA) and lunar
  (umbral/penumbral) events; global solar has no C magnitude attribute and
  stays null.

## License

AGPL-3.0-or-later. See `LICENSE` and `NOTICE`.

The shared interpretation layer (`crates/jyotish-interpret`) embeds
curated classical reference data in
`crates/jyotish-interpret/data/classical_interpretations.json` (used by the
REST/MCP API, Web WASM, desktop and Android FFI builds). That dataset adapts
PyJHora's English language resources under AGPL-3.0 — © Open Astro
Technologies, USA / Sundar Sundaresan — and VedAstro sign metadata under the
MIT License — © 2014–2022 VedAstro @ VedAstro.org. Exact files, extracted
fields, modifications and the full MIT notice text are documented in `NOTICE`
and `crates/jyotish-interpret/data/README.md`.

Because this project ports PyJHora (AGPL) and uses the Swiss Ephemeris
(AGPL or commercial from Astrodienst), the combined work is AGPL. If you
run a modified version as a network service, AGPL section 13 requires you
to offer the corresponding source to its users. Proprietary/closed-source
use needs a separate licensing decision; nothing here grants one.
