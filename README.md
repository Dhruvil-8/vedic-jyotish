# vedic-jyotish

A Rust engine for Vedic astrology calculations, built to match PyJHora
outputs. The discrete rule arithmetic (nakshatra/pada partition, varga rules,
dasha seed fractions) is specified and checked in Lean 4.

Note: this project is a Rust reimplementation of PyJHora's Vedic astrology
calculations, developed with LLM assistance and verified against the PyJHora
Python oracle and the Swiss Ephemeris.

Status: 0.1.0, not published yet.

## Included

- Sidereal charts D1-D60, panchanga, all dasha families, strengths, sphutas,
  doshas, argala, yogas, compatibility, longevity, annual/Tajaka charts,
  eclipses, vratha observances, Pancha Pakshi, Surya Siddhanta and Khanda
  Khaadyaka.
- A REST + MCP service binary (`jyotish-api`).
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

`full` enables the domain crates but not the Swiss FFI backend; add the
`swiss` feature for that. Individual crates can also be used directly.

## Workspace

One workspace, 20 crates, one lockfile.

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
| `jyotish-api` | REST + MCP service |
| `vedic-jyotish` | Umbrella facade |

## Verification

- `cargo test --workspace`: 418 passed, 26 ignored (the ignored tests need
  Swiss Ephemeris data files).
- Lean: 170 theorems and 128 definitions, build green, no `sorry`.
- Endpoint parity matrix against the hosted PyJHora service: 0 failures.
  Remaining differences are listed in [docs/API.md](docs/API.md).
- Accuracy details and tolerances are in the API and Lean documents.

## Performance

Local HTTP benchmark on the same 4-core laptop (Ryzen 5 2500U), release
build, identical payloads, medians after warm-up. Python is the hosted
PyJHora FastAPI service (uvicorn, its own in-process chart cache); Rust is
`jyotish-api serve` with the bundled Swiss data.

| Measure | Rust | Python |
|---|---|---|
| Startup to first 200 OK | 0.014 s | 6.7 s |
| `chart/full`, first request | 0.18 s | 0.42 s |
| `chart/full`, unique charts | 0.11-0.17 s | 0.36 s |
| `chart/full`, cached repeat | 3 ms | 40 ms |
| `panchanga` | 46 ms | 228 ms |
| `dasha` level 1 | 8.6 ms | 11 ms |
| `strength` | 40 ms | 75 ms |
| RSS at startup | 5.7 MB | 90 MB |
| RSS after 200 unique charts | 27.5 MB | 96 MB |

A 200-request sequential run plus 40 concurrent requests completed with zero
failures. Machine load moves these numbers by tens of percent; the ratios are
the reliable part.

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

- Only the WholeSign house system is supported; other house divisions are
  available through the bhava-span extension endpoint.
- `dasha_year` applies to Vimshottari and graha dasha systems; rasi and
  annual dashas keep their fixed year model in this release.
- Eclipse magnitude is published for solar-local (IMCCE/NASA) and lunar
  (umbral/penumbral) events; global solar has no C magnitude attribute and
  stays null.

## License

AGPL-3.0-or-later. See `LICENSE` and `NOTICE`.
