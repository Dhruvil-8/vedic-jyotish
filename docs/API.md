# vedic-jyotish API reference

Version 0.1.0 - last updated 2026-12-11.

Measured accuracy and the documented deviations are summarized in
[`ACCURACY.md`](ACCURACY.md).

`jyotish-api` is the REST + MCP service binary of the vedic-jyotish engine, a
PyJHora-compatible Vedic astrology calculation engine written in Rust.

The service exposes two surfaces:

- **Hosted-parity endpoints** that mirror the PyJHora hosted API payloads.
- **Extension endpoints** under `/api/v1/ext/` that expose calculations beyond
  the hosted surface (vratha, Pancha Pakshi, Surya Siddhanta, chart extras,
  full classical yogas, exact sphuta tier, eclipse magnitude, and more).

MCP is served over JSON-RPC 2.0 at `POST /mcp/` and is documented in
[section 5](#5-mcp-reference). A machine-readable OpenAPI 3.1 document for the
REST surface is available at [`docs/openapi.json`](openapi.json).

### Platform adapters

The REST server is one shell over the shared `jyotish-engine` facade.
The same request/response JSON is available from:

- **WASM:** `jyotish-wasm` (`WasmEngine.dispatch`, `chartFull`,
  `panchanga`, ...), with ephemeris values supplied by a JS provider.
- **Android/iOS:** `jyotish-ffi` (`JyotishEngine.dispatch`,
  `chartFull`, `eclipse`, `ext/...`), with the native Swiss backend.

See [`PLATFORMS.md`](PLATFORMS.md). The pure endpoint names are listed
in `jyotish_engine::ENDPOINTS`; they are the same names used by the
REST paths without the `/api/v1/` prefix.

---

## 1. Running the service

One binary, two modes selected by the first CLI argument:

| Mode | Invocation | Transport |
|---|---|---|
| REST (default) | `jyotish-api` or `jyotish-api serve` | HTTP (axum) on `0.0.0.0:$PORT` |
| MCP stdio | `jyotish-api mcp` | JSON-RPC 2.0, one message per line on stdin/stdout |

An unknown first argument prints usage and exits with code 2. A failed REST
bind exits with code 1.

### Environment variables

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `7860` | REST listen port. Invalid or unset values fall back to 7860. |
| `EPHE_PATH` | `./ephe` when present (bundled full Swiss set), else unset | Directory containing the Swiss Ephemeris `.se1` files. The repository ships the full data set in `ephe/`; when unset, `ephe/` (or `../ephe`) is auto-detected. If no data is found, the C library falls back to its built-in Moshier ephemeris. The live `capabilities` response reports the active path. |
| `SAMPLES_DIR` | `<crate>/samples` | Directory served by the samples endpoints. |
| `RATE_LIMIT_PER_MIN` | `120` | Default per-IP rate tier. Values `<= 0` fall back to 120. |
| `RATE_LIMIT_TIERS` | `true` | Apply the hosted per-path caps below. `false`/`0`/`off` applies only `RATE_LIMIT_PER_MIN` to every route, for self-hosted deployments and load tests. |
| `LOG_REQUESTS` | unset | `true` emits one stderr access-log line per request (method, path, status, elapsed ms). |
| `API_KEYS` | unset | Comma-separated API keys. A non-empty value enables the API-key gate and takes precedence over the `REQUIRE_API_KEY` + `API_SECRET_KEY` pair. |
| `REQUIRE_API_KEY` | unset | `true` (case-insensitive) enables the gate using the single `API_SECRET_KEY`. Consulted only when `API_KEYS` is unset or empty. |
| `API_SECRET_KEY` | empty | Single hosted-parity key. Empty with the gate enabled means fail-closed: no key is valid. |
| `TRUSTED_PROXY` | unset | `true` makes the rate limiter honor `x-forwarded-for` / `x-real-ip`. Set this only behind a reverse proxy you control that sanitizes those headers. |
| `PHOTON_URL` | `https://photon.komoot.io/api/` | Photon geocoder endpoint used by `/search_city`; point at a self-hosted instance if required. |

### Cross-cutting behaviour

- **Body limit:** 1 MB on all routes.
- **CORS:** any origin, GET/POST, any headers.
- **Health probes:** `GET /healthz` is liveness (never touches disk or
  the ephemeris backend); `GET /readyz` is readiness (503 when an
  explicitly configured `EPHE_PATH` directory is missing, otherwise
  reports `files` or `moshier-fallback`). Both are exempt from rate
  limiting and the API-key gate.
- **Response compression:** gzip when the client advertises it, at the
  fastest compression level (JSON compresses about 10x with a few
  milliseconds of CPU on a full chart).
- **`chart/full` cache:** successful chart-only requests (a `modules`
  array without `transits`) are cached in-process for 1 hour, up to 512
  entries, FIFO eviction, mirroring the hosted service. Requests that
  include `transits` are always computed fresh and bypass the cache.
- **Rate limiting:** per-client-IP sliding 60-second window. The client
  identity is the socket peer address. `x-forwarded-for` (first token) and
  `x-real-ip` are honored only when `TRUSTED_PROXY=true`; otherwise spoofed
  headers cannot change buckets. Requests without connect info share an
  `"unknown"` bucket. Over-limit responses are **429** with a `Retry-After`
  header and `{"detail": "Rate limit exceeded (free-tier fair use); retry shortly"}`.
- **Rate tiers** (first prefix match wins; disabled by `RATE_LIMIT_TIERS=false`):

| Tier | Routes |
|---|---|
| 20/min | `/api/v1/chart/full`, `/complete`, `/rasi`, `/varga`, `/tajaka` |
| 30/min | `/api/v1/chart/dasha`, `/api/v1/match`, `/mcp` |
| 60/min | `/search_city`, `/calculate_transits`, `/api/v1/chart/eclipse`, `/api/v1/chart/panchanga`, `/api/v1/chart/muhurtha` |
| 120/min (default) | every other route, including all `/api/v1/ext/` routes and samples |

- **API-key gate:** when enabled, non-exempt requests must send a matching
  `x-api-key` header (constant-time comparison). Missing or invalid keys get
  **401** `{"detail": "Missing or invalid X-API-Key"}`. The gate runs before
  rate limiting and also covers HTTP MCP. Exempt routes are `/` and
  `/api/v1/capabilities` (exact match or with a trailing `/`). The stdio MCP
  transport is a local process and is not gated. The `capabilities` document
  carries a live `auth` object describing the gate state.

### Error conventions

All REST errors are JSON `{"detail": "<message>"}`:

| HTTP | Meaning |
|---|---|
| 401 | API-key gate enabled, key missing or invalid |
| 404 | Unknown route or unknown sample name (the sample response lists available names) |
| 422 | Validation failure, including malformed JSON bodies (`invalid JSON body: ...`), bad dates/times, unsupported profile spellings, unknown dasha systems, out-of-range `years_completed` |
| 429 | Rate limited; includes `Retry-After` |
| 502 | Upstream dependency failure (Photon geocoder unreachable) |
| 501 | Reserved for hosted features not integrated in this release (none of the chart/panchanga routes currently return 501 for house_system) |
| 500 | Internal failure, sanitized as `Internal error (<TypeLabel>)`; details are logged server-side only |

MCP failures are not HTTP errors: tool calls return a normal JSON-RPC result
with `isError: true`.

---

## 2. Common request shapes

### Birth input (`birth_data`)

```json
{
  "date": "01/01/1990",
  "time": "12:34",
  "city": "Ujjain",
  "lat": 23.1885131,
  "lon": 75.7716562,
  "timezone_offset_hours": 5.5
}
```

Required: `date` (`DD/MM/YYYY`), `time` (`HH:MM` or `HH:MM:SS`, 24-hour),
`lat` (-90..90), `lon` (-180..180), and a timezone offset:
`timezone_offset_hours` or its alias `timezone` (-12..14). `city` is
optional and defaults the place name to `"Custom"`. Numbers must be finite
JSON numbers; wrong types are 422.

Place-moment inputs (panchanga, muhurta, eclipse, extension place routes) use
the flat variant: `date` (required), `time` (default `12:00`), `lat`, `lon`,
`timezone_offset_hours`/`timezone` (required), `place_name` (optional).
Panchanga and muhurta also accept optional `rise_set_mode`:

- `hindu` (default) - PyJHora/Jagannatha Hora criterion: solar disc centre,
  geometric horizon, no refraction (`SE_BIT_HINDU_RISING`, exact Swiss
  `swe_rise_trans`). This is the hosted PyJHora parity default.
- `apparent` - civil/observational criterion: upper limb with standard
  refraction (centre altitude about -0.8333 deg), matching ordinary almanac
  expectations (e.g. Ujjain 1990-01-01: 07:08 / 17:53).

The selected mode drives sunrise/sunset, the `vedic_time` ghati/prahar/muhurta
block, and every derived window (Choghadiya, shubha hora, muhurtas). The two
conventions differ by about 4 minutes at Ujjain; do not mix them within one
request. Invalid values return 422.

### Profile (`profile`, all fields optional)

Defaults: Lahiri / Mean / WholeSign / Sidereal365.256363004. The parsed
profile is echoed in chart responses with the caller's original spellings.

| Field | Supported values | Unsupported behaviour |
|---|---|---|
| `ayanamsa` | `Lahiri`, `Raman`, `KP`/`Krishnamurti`, `Yukteshwar`, `TrueChitra`, `TruePushya`/`Pushyapaksha`, `Fagan`/`FaganBradley`, `Tropical`, `SuryaSiddhanta`, `SsCitra`/`SS-Citra`, `Ushashashi`, `SuryaSiddhanta-Msun`/`SuryaSiddhanta_MSUN`, `Aryabhata`, `Aryabhata-Msun`/`Aryabhata_MSUN`, `SS-Revati`/`SS_REVATI`, `TrueRevati`/`True_REVATI`, `TrueMula`/`True_MULA`, `KP-Senthil`/`KP-SENTHIL` (case, space, hyphen and underscore insensitive); `True-Lahiri`/`TrueLahiri` is an alias of `TrueChitra` (PyJHora maps `TRUE_LAHIRI` to `SIDM_TRUE_CITRA`) | anything else -> **422** |
| `node_type` | `Mean`, `True` (case-insensitive) | anything else -> **422** |
| `house_system` | Accepted and echoed like the hosted service (chart_core/bhava-chalit use the hosted default divisions); alternate bhava methods are available per request through `/api/v1/ext/chart/bhava-spans`, including PyJHora codes `1`..`5`, `P,K,A,E,O,S,W,V,B,C,R,M,H,T,X`, `sripathi`, `kp`, `vehlow` | - |
| `dasha_year` | `Sidereal365.256363004` (default, true-sidereal), `Savana360`, `Tropical365.2422`, `MeanSidereal365.256364`, `Lunar354.36707`; applied to Vimshottari and graha dasha systems | anything else -> **422**; rasi/annual systems keep their fixed year model in this release |

Chart ascendants are ayanamsa-aware: the service computes the ascendant with
`swe_houses_ex('P')` under the configured ayanamsa mode, so planets and
ascendant share one frame. Measured Ujjain 1990-01-01: Lahiri ascendant
`352.827653`, Raman `354.273954`. Endpoints without a hosted profile field
(panchanga, muhurta, eclipse, compatibility) force Lahiri/Mean.

---

## 3. Hosted-parity REST endpoints

All chart endpoints take `birth_data` and an optional `profile` unless noted.

| Method | Path | Request | Response summary |
|---|---|---|---|
| GET | `/` | - | `{status, engine, version}` |
| GET | `/healthz` | - | liveness `{status, version}` |
| GET | `/readyz` | - | readiness; 503 when a configured ephemeris directory is missing |
| GET | `/api/v1/capabilities` | - | implemented/planned features, profile support, auth state, extension inventories |
| POST | `/api/v1/chart/full` | birth_data, profile, optional `modules` | planetary table, ascendant, houses, D2-D60, ashtakavarga, jaimini block (arudhas, varnada, 11 special lagnas, chara_karakas, karakamsa), upagrahas, panchanga summary, Vimshottari timeline, transits |
| POST | `/api/v1/chart/complete` | birth_data, profile | canonical aggregate: core chart + rich panchanga + strength + doshas + yogas + sphutas + bhava-chalit + Chara dasha + Moon block; schema `vedic-jyotish/chart-complete/1` |
| POST | `/api/v1/chart/rasi` | birth_data | rasi chart + arudhas |
| POST | `/api/v1/chart/varga` | birth_data, `division`, optional `method`/`chart_method`/`base_rasi`/`count_from_end_of_sign` | one divisional chart (D2-D60 plus D81/D108/D144/D150; method-aware PyJHora parity) |
| POST | `/api/v1/chart/bhava-chalit` | birth_data | 12 bhava spans with assigned planets |
| POST | `/api/v1/chart/dasha` | `system`, optional `level` 1-3 (default 2), optional `depth` 1-6, optional `seed_star` 1-27 and `antardhasa_option` 1-6 (Vimshottari) | pivoted dasha periods |
| POST | `/api/v1/chart/annual-dasha` | `system`, `years_completed` (0..=1000; 0 = birth-year rows), optional `depth` (default 2) | annual periods |
| POST | `/api/v1/chart/tajaka` | `target_year` | pravesh, annual lagna, planets, lord (raw or `lord_of_the_year_error`), muntha, 36 sahams, yogas |
| POST | `/api/v1/chart/eclipse` | `kind` (solar/lunar), date/time/place, optional `backward` | found flag, eclipse type, ISO local contacts, magnitude extension (`magnitude_nasa` for local solar, `magnitude_penumbral` for lunar; null only for global solar), `raw_valid_times_local`, direction |
| GET | `/api/v1/chart/eclipses` | `year`, place query params | `{year, count, eclipses[]}` |
| POST | `/api/v1/chart/panchanga` | place, optional `rise_set_mode` | tithi, yoga, karana, nakshatra, rise/set times, Vedic clock (`vedic_time`: ishta ghati/ghati/vighati/vipal, prahar, muhurta), Gauri and North Choghadiya, Durmuhurtam, Shubha Hora, Abhijit, Amrit Kaalam, samvatsara, lunar month |
| POST | `/api/v1/chart/muhurta` | place | panchanga essentials + amrit windows |
| POST | `/api/v1/chart/muhurtha/evaluate`, `/api/v1/muhurtha/evaluate`, `/calculate_muhurtha` | place, optional `activity`, `direction`, `birth_moon_nakshatra`, `birth_moon_sign`, `rise_set_mode` | electional verdict: score/quality, Tarabala, Chandrabala, Disha Shoola, factors and recommendation |
| POST | `/api/v1/chart/strength` | birth_data | shadbala, bhava bala, bhava drishti, panchavargeeya, dwadasavargeeya, harsha, Vimshopaka (3 hosted sets + shodhasavarga), 9x9 aspect matrix |
| POST | `/api/v1/chart/sphutas` | birth_data | 14 sphutas with `source` labels and `gulika_source` |
| POST | `/api/v1/chart/doshas` | birth_data | 8 dosha checks + moon nakshatra/pada |
| POST | `/api/v1/chart/argala` | birth_data | 12 houses argala/virodhargala |
| POST | `/api/v1/chart/yogas` | birth_data | structured Ava-Saha fields + classical list |
| POST | `/api/v1/chart/longevity` | birth_data, optional `mode` | life-span classification + 3 check groups |
| POST | `/calculate_transits` | birth_data, optional `date` | 9 transit planets + Sade Sati phase |
| POST | `/api/v1/match/compatibility` | `boy`, `girl`, optional `classical_south`, optional `use_astroyogi_method` (North vashya table) | North and South scores |
| GET | `/search_city` | `q`, optional `limit` (1-10) | Photon place array `{name, city, state, country, label, latitude, longitude, timezone_offset_hours, source}`; 502 when Photon is unreachable |
| GET | `/api/v1/samples` | - | list of sample names |
| GET | `/api/v1/samples/{name}` | - | one sample request payload |

Dasha systems include Vimshottari and every graha/rasi system (Varnada and
Chakra use the place-aware path, Sudarsana is available as a system). Annual
dashas include Mudda, Patyayini, Varsha Narayana and Varsha Vimsottari.

---

## 4. Extension endpoints (`/api/v1/ext/...`)

These endpoints are additive beyond the hosted surface. They serve structured
crate output; field names are documented in the source and in
[`docs/openapi.json`](openapi.json).

### Panchanga

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/panchanga/exact-rise-set` | place | exact Swiss sunrise/sunset/moonrise/moonset (ISO + UT JD) |
| `/api/v1/ext/panchanga/sign-entries` | birth_data, optional target/direction | next/previous Sun and Moon sign entries, Mesha solar year |
| `/api/v1/ext/panchanga/windows` | place | tithi/karana windows, Gauri and North Choghadiya, next Mesha |
| `/api/v1/ext/panchanga/nakshatra-pada` | `longitude` | sign, degree-in-sign, nakshatra, pada |

### Vratha

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/vratha/observances` | place, optional `mode` (`day` default PyJHora day-search semantics, or `instant`) | rule-based observances for the date |
| `/api/v1/ext/vratha/festivals` | place, optional `end_date` | Hindu festival names (337-row embedded table) |
| `/api/v1/ext/vratha/tithi-pravesha` | birth_data, `year_number` | pravesha date, hours, description |
| `/api/v1/ext/vratha/nakshatra-dates` | birth_data, `nakshatra_index` | dates |
| `/api/v1/ext/vratha/sankalpa-mantra` | place | structured fields + mantra string |
| `/api/v1/ext/vratha/conjunctions` | birth_data, optional `separation_deg`, `end_date` | conjunction hits |

### Pancha Pakshi, Surya Siddhanta

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/pancha-pakshi` | birth_data, optional `bird` | birth bird, 10 periods x 5 sub-periods |
| `/api/v1/ext/surya-siddhanta/positions` | place | 10 classical Siddhanta positions |
| `/api/v1/ext/surya-siddhanta/panchanga` | place | tithi, nakshatra, solar month |

### Chart

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/chart/bhava-spans` | positions, `method`, `ascendant_is_middle` | spans for the requested method |
| `/api/v1/ext/chart/graha-arudhas` | positions, optional lagna sign | 10 arudhas |
| `/api/v1/ext/chart/stronger-rasi` | positions | stronger rasi + index |
| `/api/v1/ext/chart/arudha-varga` | positions, `factor`, optional `method` | projected arudha longitudes |
| `/api/v1/ext/chart/ashtakavarga-options` | positions, reverse/consolidate/include_lagna, rules A-F | BAV/SAV grids |

### Dasha, Strength, Sphuta

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/dasha/applicability` | birth_data | 9 systems with applicability and rule text |
| `/api/v1/ext/dasha/sudarsana` | place | Sudarsana rows |
| `/api/v1/ext/sphuta/exact` | birth_data | 14 sphutas, `ExactSwiss` |
| `/api/v1/ext/sphuta/upagrahas-exact` | birth_data, optional `vyatipada_method` | `upagrahas` Maandi+Gulika plus additive `drik_upagrahas` (all six: Kaala, Mrityu, Artha Praharaka, Yama Ghantaka, Gulika, Maandi) and `solar_upagrahas` (Dhuma, Vyatipaata, Parivesha, Indrachaapa, Upaketu) |
| `/api/v1/ext/sphuta/gulika-exact` | birth_data | Gulika longitude |

Hosted routes additionally accept extension options: `depth`/`seed_star`/`antardhasa_option` on dasha routes, `mode` on longevity, `classical_south` and `use_astroyogi_method` on compatibility, and the `vimshopaka_shodhasavarga` block in strength responses.

### Yogas, Eclipse, Khanda

| Path | Request | Response |
|---|---|---|
| `/api/v1/ext/yogas/classical` | birth_data | full classical catalogue (283 of 284 keys) |
| `/api/v1/ext/yogas/raja` | birth_data | raja yogas, pairs, and the 245 checker |
| `/api/v1/ext/eclipse/magnitude` | `jd_ut`, place, optional elevation | IMCCE/NASA magnitude + raw attr[20] |
| `/api/v1/ext/khanda/ahargana` | `jd_ut` | both epoch offset values |

---

## 5. MCP reference

One JSON-RPC core serves both transports.

- **stdio:** `jyotish-api mcp` - line-delimited JSON-RPC on stdin/stdout.
  Blank and unparseable lines are skipped; notifications produce no output.
  Local process: no rate limiting, no API-key gate.
- **HTTP:** `POST /mcp/` (also `/mcp`) with `application/json`, plain
  request/response JSON-RPC 2.0. Notifications (no `id`) return **202** with an
  empty body. Protocol errors are JSON-RPC error objects inside a 200
  response; a malformed JSON body returns 422 like REST. `GET /mcp/` returns
  transport info including the live tool count.

### Tools (49)

Core tools (22): `calculate_full_chart`, `get_complete_chart`,
`get_rasi_chart`, `get_varga_chart`, `get_muhurta_windows`,
`get_dasha_periods`, `calculate_transits`, `get_panchanga`,
`evaluate_muhurtha`, `get_bhava_chalit_chart`, `match_compatibility`,
`get_sphutas`, `get_doshas`, `get_argala`, `get_yogas`,
`get_longevity_classification`, `get_strengths`, `get_annual_dasha`,
`get_tajaka_annual_chart`, `get_next_eclipse`, `list_eclipses`,
`search_city`.

Extension tools (27): `get_exact_rise_set`, `get_sign_entries`,
`get_panchanga_windows`, `get_nakshatra_pada`, `get_vratha_observances`,
`get_vratha_festivals`, `get_tithi_pravesha`,
`get_nakshatra_dates`, `get_sankalpa_mantra`,
`get_conjunctions`, `get_pancha_pakshi`,
`get_surya_siddhanta_positions`, `get_surya_siddhanta_panchanga`,
`get_bhava_spans`, `get_graha_arudhas`, `get_stronger_rasi`,
`get_arudha_varga`, `get_ashtakavarga_options`,
`get_dasha_applicability`, `get_sudarsana`, `get_exact_sphutas`,
`get_upagrahas_exact`, `get_gulika_exact`, `get_classical_yogas`,
`get_raja_yogas`, `get_eclipse_magnitude`, `get_khanda_ahargana`.

---

## 6. Documented deviations from hosted payloads

These differences are intentional and verified:

1. **Argala** returns engine-correct planet names. The hosted tokenizer drops
   planets that share a sign.
2. **Yogas** returns structured Ava-Saha fields; the hosted service returns
   only a text block.
3. **Tajaka `sahams`** returns 36 direct values. The hosted service returns an
   empty object because of an upstream wrapper arity bug.
4. **Lunar eclipse `maximum_local`** is the true peak. The hosted service
   reports null for the lunar maximum.
5. **Eclipse `magnitude`** is an additive extension: local solar uses the
   IMCCE attr[0] value with NASA attr[8] in `magnitude_nasa`; lunar uses the
   umbral attr[0] with penumbral attr[1] in `magnitude_penumbral`; global
   solar has no C attr array and stays null. The extension route
   `/api/v1/ext/eclipse/magnitude` still exposes the raw local-solar array.
6. **Eclipse contacts** are labeled as umbral/partial windows; the hosted
   service returns a five-entry raw contact list.
7. **Samples** are bundled in this build; the hosted deployment currently
   serves an empty samples directory.
8. **Bhrigu Bindu (BBL)** follows the configured node mode. The hosted
   `drik` path always uses the true node body, so a Mean-profile BBL differs
   by roughly 0.6-0.8 degrees.
9. **`chara_karakas`** is empty and **Karakamsa** is emitted as an extension
   field. The hosted service never emits either due to its karaka-block bug;
   the engine implements the intended ordering.

Additional truth-side choices: samvatsara runs the intended algorithm where
the hosted service raises, and pravesh uses the exact solar crossing where the
hosted Lagrange path can be wrong near the Mesha boundary.

---

## 7. Ephemeris notes

- The Swiss Ephemeris C library is linked through `sweph-sys`.
- Point `EPHE_PATH` at the directory holding the `.se1` century files. The
  1800-2399 subset (`sepl_18.se1` + `semo_18.se1`, about 1.71 MiB) is enough
  for typical use.
- Without files the C library falls back to Moshier; positions remain finite
  but are not parity-grade. The `capabilities` response reports the active
  path.
- The ephemeris layer exposes strict mode (`last_source`,
  `planet_longitude_strict`) so callers can detect a silent fallback.

---

## 8. Versioning

The HTTP surface is versioned under `/api/v1/`. Additive fields and new
extension routes do not bump the API version. Breaking changes require a new
prefix.

---

## 9. Limitations in this release

- Non-WholeSign profile `house_system` values are accepted/echoed for hosted
  compatibility; alternate bhava systems are selected per request via
  `/api/v1/ext/chart/bhava-spans` (all PyJHora numeric/western codes).
- `dasha_year` applies to Vimshottari and graha dasha systems (including
  place-aware dynamic `Savana360` durations); the rasi and annual dasha
  crates keep their fixed year model in this release.
- PyJHora's Hijri/Umm-al-Qura festival rows (`calendar_type=3`) are
  intentionally not embedded (they require the external `hijridate`
  package); the embedded festival table contains the other 337 rows.
- Eclipse `magnitude` is an additive extension (null only for global solar;
  see section 6).

---

## 10. License

AGPL-3.0-or-later. See `LICENSE` and `NOTICE` at the repository root.
