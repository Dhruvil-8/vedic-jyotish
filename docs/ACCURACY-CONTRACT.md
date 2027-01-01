# Accuracy and Verification Contract

Status: **PARTIALLY RATIFIED initial baseline (2026-12-30)** - initial
baseline tolerances are ratified only for the independently validated rows
marked below; unvalidated rows and oracle-parity gates remain **PROPOSED**.
Applies to the `0.1.x` pre-release workspace.

This contract defines what the project may claim about accuracy, the evidence
tiers behind each claim, the regression gates, and the independent validation
still required. It complements the evidence documents
[`ACCURACY.md`](ACCURACY.md), [`LEAN-VERIFICATION.md`](LEAN-VERIFICATION.md),
[`API.md`](API.md), [`openapi.json`](openapi.json), and
[`../lean-aeneas/README.md`](../lean-aeneas/README.md). Measured numbers cited
as "recorded" come from those documents; tolerances marked **INITIAL BASELINE
(RATIFIED)** are initial fixture-scoped regression gates supported by the
measured maxima and margins cited in section 3; tolerances marked **PROPOSED**
remain drafts to validate, not ratified limits.

Normative terms: **MUST**, **MUST NOT**, **SHOULD**, **MAY**.

Core rule: "accuracy" is not one property. Four separate claims are defined
below, and each must be supported at the appropriate verification tier:
**Tier A** exact integer rules (zero tolerance), **Tier B** f64 runtime
arithmetic (bounded numerical tolerance), and **Tier C** trusted external
boundaries (Swiss Ephemeris / PyJHora, not formally proved). Passing Tier C
parity is **not** independent astronomical truth.

An **initial baseline** tolerance is a ratified regression gate for the
stated fixture, reference model, and sampled scope only. It is not an
exhaustive guarantee over all dates, locations, or bodies, not full truth
validation, and not a formal proof of `f64`, FFI, or external data.

## 1. What "accuracy" means

| Axis | Question answered | Evidence basis | Current status (per repo docs) |
|---|---|---|---|
| **Internal consistency** | Does the engine agree with itself across equivalent paths, repeated calls, boundary conventions, profiles, and transports? | Determinism tests, cross-endpoint comparison, Lean/Rust differential, profile-isolation tests. Tier A exact; Tier B per-field tolerance. | Rust tests, Lean/Rust differential (730 checks), and endpoint checks exist; comprehensive cross-endpoint/profile/concurrency matrix pending. |
| **Reference parity** | Does the engine match pinned PyJHora + pyswisseph under identical inputs, flags, and ephemeris data? | Golden vectors, module harnesses, endpoint matrix. Exact except an explicit documented-divergence allowlist. | Recorded endpoint matrix (2026-12-30, local PyJHora FastAPI; public hosted Space returned 404 during run): 24 pass, 10 documented divergences, 9 extension checks, 0 stubs, 0 failures (43 rows), plus the classical truth-side corrections documented in ACCURACY.md items 35-50. Snapshot-bound, not a proof. |
| **Independent astronomical truth** | Does the computed astronomy agree with a source independent of Swiss Ephemeris and PyJHora? | Cross-check against JPL DE440/DE441, Horizons, IMCCE/NASA, USNO, with time scale and ayanamsa convention pinned. | **INITIAL BASELINE RATIFIED FOR VALIDATED ROWS**: Sun/Moon 40/40 (max 1.445" tropical, 0.261" sidereal) plus planets 45+45, mean node 9, ascendant 8+8, panchanga 32 = 147/147, plus deep harness 775/775 (houses/MC/ascendant 656 for Placidus/Porphyry/equal × tropical/Lahiri; Sun rise/set 48 plus polar absence/null semantics 14; panchanga boundary side/index probes and transitions 45; two sidereal solar ingresses 12) = **922/922 checks pass** against cached JPL Horizons DE441/independent formulas (stdlib only); initial baseline tolerances are ratified for these scoped rows. Remaining house systems (Koch/Campanus/Regiomontanus/Sripati etc.), eclipses, moonrise/moonset, true node, non-Lahiri profiles, wider grid, and true crossings vs window extrapolation remain **PROPOSED/pending**; polar panchanga windows now return a partial 200 report with explicit `*_error` keys (unit-tested, not independently gated); no full truth claim. |
| **API contract** | Do request/response shapes, validation, error codes, null/error semantics, determinism, capability reporting, and versioning match the documented contract? | Contract tests and schema checks against `API.md` and `openapi.json` for REST, MCP, WASM, and FFI. | Recorded endpoint matrix has 0 failures; MCP advertises 49 tools on both transports; CI covers wasm smoke and Android build. Static OpenAPI/API inventory checker exists and is wired into CI; runtime response-schema and live behavior/profile-isolation gates pending. |

**Convention vs truth.** Sidereal longitudes depend on the selected ayanamsa,
node mode, house method, and time scale. Parity with PyJHora/Swiss under the
same conventions is reference parity, not astronomical truth. Independent
validation MUST test tropical geometry against an independent source and test
the ayanamsa/convention separately against its definition.

## 2. Verification tiers

### Tier A - pure-integer exact rules (zero tolerance)

**Scope**

- **Lean spec:** `lean/LeanSpec.lean`, pinned toolchain
  `leanprover/lean4:v4.38.0-rc2`, core-only library. Recorded state: 608
  public theorems + 8 private helper lemmas, 361 definitions, 9 structures,
  3 inductives, 291 examples, 10036 lines, warning-free build, no `sorry`,
  `admit`, `native_decide`, or custom axioms (`LEAN-VERIFICATION.md`). Covers
  the nakshatra/pada partition, tithi/yoga/karana bands, all 23 varga factors
  D2-D150 plus Round 15 varga method/override semantics (`method`/
  `chart_method` ranges, D2 method defaults/variants 1-6, D150 methods 1-8,
  `base_rasi`/`count_from_end_of_sign` projection, D2 method-5 sign model via
  `Applicability.houseOwner`), nominal seed/balance arithmetic for the 11
  formalized dasha families (default-seed limits and generalized lord
  rotations), rotated balance fractions, nominal depth 4-6 recursion/cycle
  multipliers, fixed-point dasha rows/clamping/partial cursor semantics,
  table-derived Ashtakavarga SAV total 337, extra pure tables for
  Rashmi/Moola/Aayu/Buddhigathi, exact rational `balanceYmd`, integer
  JDN/civil-day conversion, antardhasa orderings, event-seed lord tables, the
  integer applicability model, a conditional bounded rational ephemeris/JD
  crossing model (`BoundedEphemeris`), and a partial IEEE-754 binary64
  bit-layout/classification model (Round 15), and exact nominal row
  emission/cursor/clamping/cycle trees for depths 1-6 and all 11 DashaKind
  families (Round 16: `emitNominalRows`, `vimClampedChildRows`,
  `DashaKind.emissionRows`). The bounded ephemeris and binary64 additions are
  explicitly conditional/structural models, not proofs of Swiss Ephemeris
  values or `f64` arithmetic.
- **Rust exact mirror:** `crates/jyotish-core/src/exact.rs` and
  `exact_dasha.rs`, pure `u64` functions only. The Aeneas translation
  (`lean-aeneas/JyotishCore.lean`, 28 generated defs including 25 callable
  functions, no axioms) is built. All 25 callable functions now have compiled
  refinement theorems across `Refinement.lean`, `RefinementCore.lean`,
  `RefinementDasha.lean`, and `RefinementVarga.lean` (36 public theorems).
- **Production wiring (2026-12-30):** verified integer helpers now back
  production paths for civil-day/JDN conversion (`jyotish-core`,
  `jyotish-panchanga`, `jyotish-dashas`, `jyotish-strengths`,
  `jyotish-vratha`, `jyotish-surya-siddhanta`), rational `balance_ymd`
  date differences, Vimshottari/antardhasa orderings (options 1-6),
  tithi/karana/yoga/event seed lords, nakshatra-lord mappings, and
  Vimshottari milliyear periods. Regression tests sweep the wired paths;
  `cargo test --workspace`, 28/28 real-ephemeris ignored tests, 10,767 edge
  checks, 32,618 exact Rust-vs-Lean checks, and all 13 local PyJHora oracle
  scripts pass after the wiring. Deliberately **not** wired through integer
  milli-degrees: production f64 varga/tithi/yoga/karana/nakshatra-boundary
  and balance paths that retain oracle floating-point boundary semantics
  (documented boundary divergences would otherwise change). `jyotish-eclipse`
  keeps a duplicate civil-day helper because adding the core/panchanga
  dependency would alter `Cargo.lock`.

**Tolerance: zero.** No epsilon, no approximate comparison. Once inputs are
integer milli-degrees (or exact rationals), the integer result MUST equal the
specified value and boundary side exactly. Half-open `floor` conventions are
normative (for example tithi `floor(elongation/12)+1` and the `%30` wrap,
D30 half-open bands, nakshatra/pada partition; see `ACCURACY.md` documented
divergences 10 and 30-32). Converting an f64 longitude into the integer domain
is Tier B and MUST use the documented truncation/rounding rule; behavior at
exact multiples of a boundary MUST be tested explicitly.

**Acceptance gates**

- `lean` build green and warning-free; sorry/axiom scan empty; theorem and
  definition counts match `LEAN-VERIFICATION.md` and are updated in the same
  change as `LeanSpec.lean`.
- `parity/check_lean_executable.py` reports 0 failed (recorded baseline: 730
  passed, 0 failed).
- `parity/check_lean_full.py` reports 0 failed (recorded baseline: 1,425
  LeanSpecFull checks passed, 0 failed).
- Rust `crates/jyotish-core/tests/lean_spec_parity.rs` passes.
- Aeneas refinement build and proofs in `lean-aeneas/Refinement*.lean` MUST be
  green for any claim that the Rust exact core is formally refined. Current
  state: build green/warning-free, all 25 callable translated functions have
  compiled refinement proofs (36 public theorems); standard axioms only.
  This covers only the pure-integer exact modules, not `f64`/ephemeris/FFI.

**Current honest claim.** `LeanSpec.lean` is machine-checked. `exact.rs` and
`exact_dasha.rs` are Aeneas-translated, differential-tested, and (for the
wired integer paths) used by production code; all 25 callable translated
functions now have compiled refinement proofs (36 public theorems,
`#print axioms` shows standard axioms only). f64/ephemeris/FFI paths remain
outside this refinement claim. Raw f64 arithmetic, actual Swiss ephemeris
values, true Sun-crossing runtime rows, and hardware rounding are outside
Tier A (see `LEAN-VERIFICATION.md` section 4). Round 15's bounded rational
ephemeris/JD model and partial binary64 bit-layout/classification model are
conditional/structural results only, not full `f64` or Swiss Ephemeris
correctness proofs. Known exact-boundary floor differences
between the Nat model and f64 paths (for example Yogini at 100.0 degrees and
the Ashtottari wrap segment) are convention/test items, not tolerance items.

### Tier B - f64 runtime arithmetic (bounded numerical tolerance)

**Scope.** All runtime calculations outside Tier A: ephemeris output ingestion
and longitude normalization, ascendant/houses, special lagnas, varga degree
output, panchanga windows, sunrise/sunset, solar-crossing servicing and JD
dating, JD-anchored dasha/annual/Tajaka rows, strength/dosha scores, eclipses,
vratha/calendar windows, and JSON number serialization.

**Rules**

- Angular comparisons MUST use the shortest circular difference modulo 360
  degrees before applying a tolerance.
- Payload numbers MUST be finite; `NaN` or infinite values are contract
  failures.
- Gates apply to the per-field maximum over the sample, not a mean, and MUST
  report the worst case and failing row.
- Tier B tolerances never excuse wrong Tier A discrete outputs (sign, pada,
  tithi/yoga/karana index, varga sign, lord, binary classification).
- Existing harness thresholds vary (for example `check_ephem.py` 0.002 deg,
  `check_chart.py` 0.01 deg, `check_api.py` up to 0.05 deg,
  `check_panchanga.py` 180 s). They are legacy/smoke thresholds and SHOULD be
  reconciled with the initial baseline and proposed gates below during
  ratification.

**Tier B gates (oracle-parity/reference gates; PROPOSED unless marked ratified)**

The Tier A exact-output row is already normative/ratified. The remaining
oracle-parity rows are not ratified by the independent-reference runs in
section 3; they remain **PROPOSED** and are quoted with recorded baselines
from `ACCURACY.md` for context only. Independent-reference initial baselines
are listed separately in section 3.

| Quantity / layer | Gate / proposed acceptance limit | Recorded baseline in repo docs |
|---|---|---|
| Tier A discrete outputs (sign, pada, tithi/yoga/karana, varga sign, lords, SAV totals) | **RATIFIED (Tier A exact):** exact, 0 tolerance | LeanSpec; 730/730 Lean differential checks; edge matrix 10,767 checks pass |
| Planet and node sidereal longitude vs pyswisseph 2.10.03, same `.se1` files and flags | **PROPOSED:** <= 1e-4 deg (0.36 arcsec) | <= 6e-6 deg; nodes 0.000000 deg at 6 dp |
| Ascendant and house cusps (same JD precision and flags) | **PROPOSED:** <= 0.002 deg (7.2 arcsec) | `swe_houses_ex` 0.000000 deg at 6 dp; apparent helper <= 0.0005 deg; 6 dp input JD rounding explains ~2e-4 deg ascendant deltas |
| Extended/special lagnas (rate-amplified sunrise family) | **PROPOSED:** <= 0.05 deg (180 arcsec) | Sign-exact; rate family <= 0.05 deg |
| Sphutas / sahams / degree outputs with exact signs | **PROPOSED:** <= 5e-4 deg (1.8 arcsec) | Exact-Swiss sphutas <= 4.5e-4 deg; Tajaka sahams <= 0.00046 deg; supplied Gulika <= 1e-6 deg; Tajaka lagna <= 0.00024 deg |
| Strength components, Bhava bala, Shadbala (dimensionless) | **PROPOSED:** <= 0.05 | Components <= 0.02; Bhava <= 0.02; Vimshopaka 0.000000 |
| Tithi/karana boundary instants and windows | **PROPOSED:** <= 1 s | <= 0.2 s |
| Sunrise/sunset/rise/set (same mode and flags) | **PROPOSED:** <= 5 s | <= 1.8 s (exact Swiss path 0.0 s) |
| Solar-crossing instant (solver vs its own backend: ingress, dasha/annual/Tajaka) | **PROPOSED:** <= 1e-6 day (0.0864 s) | Well below 1e-9 day; Tajaka pravesh 0.0 s vs solcross truth |
| Vimshottari/graha dasha boundaries vs hosted PyJHora | **PROPOSED:** <= 0.02 h (72 s) where no documented convention difference; <= 0.15 h (540 s) with documented `dasha_start`/nominal-year convention | Worst ~0.09 h; other vectors <= 0.01 h |
| Rasi dasha starts (Varnada/Chakra) | **PROPOSED:** <= 0.01 h (36 s) | <= 0.0083 h |
| Annual dasha starts | **PROPOSED:** <= 0.167 h (600 s) for Patyayini; <= 0.0167 h (60 s) for others | Worst 450 s (Patyayini); others <= 30 s |
| Eclipse contact times (internal oracle path) | **PROPOSED:** <= 1e-6 day (0.0864 s) | ~1e-9 day |
| Vratha/calendar boundary windows | **PROPOSED:** <= 1 s | <= 0.016 min (~0.96 s) |
| Repeated call / cross-endpoint / cross-transport same input | **PROPOSED:** bit-identical where the same code path is used; otherwise Tier B per-field bound | Partially covered by workspace and endpoint tests; full matrix pending |

### Tier C - trusted external boundary (explicitly trusted, not proved)

**Trusted components**

- The Swiss Ephemeris C library linked through `sweph-sys`, including its
  JPL-derived `.se1` planetary/lunar files and algorithms, and the vendored
  files in `ephe/` (61 files, about 52 MiB per README).
- `pyswisseph` 2.10.03 as the direct Swiss oracle, and the vendored PyJHora
  tree / hosted PyJHora service as the parity oracle.
- Caller-provided timezone offsets and externally supplied place coordinates
  (including Photon `search_city` results).

**Boundary requirements**

- Parity-grade results MUST use the `.se1` data with the documented flags
  (including `TRUEPOS` where applicable, `SE_BIT_HINDU_RISING` for default
  panchanga rise/set, matching ayanamsa and node mode) and matching JD
  precision. Comparing different flags or data is not a valid parity test.
- Moshier fallback is finite but **not parity-grade** (README/API notes). The
  service MUST expose and tests MUST assert the actual source (`last_source`,
  `planet_longitude_strict`, `/capabilities`); silent fallback on a
  parity/strict path is a failure.
- Swiss C calls MUST be serialized by the process-wide lock, with per-instance
  ayanamsa/node settings re-applied before each call. Mixed-profile
  concurrency MUST be tested so profiles cannot leak. One ephemeris directory
  per process is recommended; alternating directories reset file caches.
- The documented 1800-2399 subset (`sepl_18.se1` + `semo_18.se1`) is described
  as sufficient for typical use. Behavior at 1800/2399 boundaries and outside
  the bundled range MUST be validated against the actual bundled file set and
  reported; out-of-range or missing-data behavior MUST be explicit.
- PyJHora differences are allowed **only** where listed as documented
  truth-side choices in `ACCURACY.md` / `API.md`. Any new divergence MUST be
  added to the allowlist with rationale and test coverage. The full endpoint
  matrix MUST have 0 failures and 0 unexplained divergences.

**Explicit trust limit.** Swiss Ephemeris, `.se1` data, PyJHora, the C FFI,
libc/libm, and floating-point hardware are trusted, not formally verified.
They also share assumptions (time-scale/Delta-T models, truncation, flags), so
agreement with them cannot establish independent astronomical truth.

## 3. Independent reference validation matrix (initial baselines ratified for validated rows; expanded matrix pending)

Implemented baselines: `parity/check_independent_ephemeris.py` validates
Sun/Moon tropical and sidereal Lahiri longitudes at 10 epochs (1800-2399)
against cached NASA/JPL Horizons DE441
(`parity/independent_ephemeris_vectors.json`): **40/40 pass** (max 1.445"
tropical, 0.261" sidereal). Expanded baseline
`parity/check_independent_ephemeris_extended.py` (+ fixture
`independent_ephemeris_extended_vectors.json`) adds Mercury-Saturn sidereal
45/45 (max 0.054"), tropical 45/45 (max 0.523"), mean Rahu 9/9 (max 0.409"),
ascendant tropical/sidereal 8+8 (max 2.000"/1.795"), and panchanga 32/32 exact
= **147/147 gated checks pass**. Deep baseline
`parity/check_independent_ephemeris_deep.py` (+ fixture
`independent_ephemeris_deep_vectors.json`) adds **775/775 gated checks**:
house cusps/MC/ascendant 656 (8 location-dates × tropical/Lahiri ×
Placidus/Porphyry/equal via the `/api/v1/ext/chart/bhava-spans` span layout),
Sun rise/set 48 plus polar semantics 14, panchanga boundary side/index probes
and transitions 45, and two sidereal solar ingresses 12. All three harnesses
use only the Python standard library and read the checked-in cached fixtures.
Independent means the reference path does not call Swiss Ephemeris or
PyJHora; the epoch-alignment Delta-T model noted below remains a shared
trusted assumption.

These are **initial baseline** passes on the stated fixtures, not full truth
validation. Still pending and **PROPOSED**: other house systems (Koch,
Campanus, Regiomontanus, Sripati, etc.; deep covers only Placidus, Porphyry,
and equal), eclipses, moonrise/moonset, polar/high-latitude present-event
times, true node (diagnostic only), other ayanamsa profiles, dasha boundaries
vs DE440, true panchanga boundary times vs window extrapolation, and the wider
sampling grid. Polar `/api/v1/ext/panchanga/windows` now returns a partial
200 report with explicit `*_error` keys instead of HTTP 500 (Rust unit test;
not part of the independent truth matrix).

**Reference sources and provenance (implemented baseline plus proposed additions)**

- **Implemented baseline fixtures:** Cached NASA/JPL Horizons On-Line
  Ephemeris System API (`https://ssd.jpl.nasa.gov/api/horizons.api`) v1.2 DE441
  fixtures: `parity/independent_ephemeris_vectors.json` (retrieved
  `2026-12-29T18:10:51Z`),
  `parity/independent_ephemeris_extended_vectors.json` (retrieved
  `2026-12-30T03:01:37Z`), and
  `parity/independent_ephemeris_deep_vectors.json` (retrieved
  `2026-12-30T03:22:29Z`). Center is Earth geocenter `500@399`; no
  PyJHora/Swiss-derived numbers are stored in the fixtures.
  - Tropical apparent longitude uses Horizons observer quantity 31
    (`ObsEcLon`, apparent ecliptic-of-date, including light-time, aberration,
    and deflection).
  - Sidereal references combine Horizons geometric J2000 vectors
    (`VEC_CORR='NONE'`) with an independent IAU 1976 precession model and an
    independent Lahiri ayanamsa definition; mean node uses the Meeus
    mean-node polynomial minus the independent Lahiri ayanamsa; ascendant and
    houses use independent GMST, obliquity/precession, low-order nutation, and
    iterative Placidus/Porphyry/equal cusp formulas; rise/set uses an
    independent Meeus solar-position/altitude solver (altitude 0 deg for the
    Hindu convention, -0.8333 deg for the textbook apparent convention).
  - Epochs: 10 UTC epochs 1800-01-01..2399-12-31 for Sun/Moon; 9 epochs
    1800-01-01..2200-01-01 for Mercury-Saturn (Horizons Saturn coverage ends
    2250-01-05 TDB); 9 epochs for mean node; 8 location-dates 1950..2100 for
    ascendant and panchanga; 8 house location-dates across 1950..2100; 6
    non-polar rise/set samples plus 2 Tromso polar-day/night samples.
  - Deep crossing grids: 49-node, 30-min Horizons DE441 geometric Sun/Moon
    grid for `panchanga-1990-01-01T12Z..1990-01-02T12Z`; and two 25-node,
    2-hour Sun ingress grids around Capricorn 1990 and Aries 2024.
  - Time alignment: `JD_TT`/`JD_TDB` are formed from `JD_UT` plus the
    Swiss-default Delta-T model (`JD_TDB = JD_TT`, with `|TDB-TT| < 2 ms`) so
    reference and engine evaluate at the same physical epoch. This Delta-T
    model is a shared trusted assumption for epoch alignment, not an
    independent time-scale proof.
- **Proposed additions for pending rows:** IMCCE/NASA canon or a JPL-based
  integrator for eclipses (TT/TDB first to expose contact errors separately
  from Delta-T); JPL DE440/DE441 via Horizons/SPICE/Skyfield for dasha
  boundaries and expanded rise/set/house/solar/panchanga grids with
  apparent/geometric flags and Earth orientation pinned; independent
  Gregorian/Julian formula and IANA tzdata for client DST checks (the API
  accepts numeric offsets); and definition-level checks for each supported
  ayanamsa, reporting tropical, ayanamsa, and sidereal terms separately.

**Sampling grid (PROPOSED minimum, still pending; current fixtures are smaller)**

- Dates spanning 1800-2399: range boundaries (1799-12-31, 1800-01-01,
  2399-12-31, 2400-01-01), century/leap edges, equinoxes/solstices, leap day,
  eclipse dates, DST transition dates, and existing regression fixtures
  (Delhi-1990, Mumbai-2000, Sydney-2025).
- Locations: Ujjain reference (Photon 23.1885131, 75.7716562, IST +5:30),
  Delhi, Mumbai, Sydney, an equatorial site, northern/southern mid-latitudes,
  high latitudes, polar sites (for example Svalbard ~78 N and McMurdo ~78 S),
  and an antimeridian site near +/-180 deg.
- Times: pre-dawn (before sunrise), sunrise/sunset +/- minutes, local noon,
  late night, and midnight/date-line rollover; explicit offsets including
  half-hour/quarter-hour offsets and both sides of DST transitions.
- Size: at least 60 chart instants across the grid, plus targeted boundary
  probes around each crossing; every supported ayanamsa profile represented,
  with Lahiri and Tropical as mandatory profiles. **Not yet satisfied**: the
  current fixtures cover 10 Sun/Moon epochs, 9 planet/mean-node epochs, 8
  extended location-dates, 8 house location-dates, 6 non-polar + 2 polar
  rise/set samples, a 49-node panchanga grid, and two 25-node ingress grids,
  but not all ayanamsas, all house methods, eclipses, moonrise/moonset, or 60
  chart instants.

**Required checks, tolerances, and status**

Measured maxima below are from the 2026-12-30 offline runs on the cached
fixtures. An **INITIAL BASELINE (RATIFIED)** label is scoped to those samples
and reference models; **PROPOSED** rows are not ratified and MUST NOT be
presented as commitments.

| Area | Check | Status and tolerance | Measured evidence / margin |
|---|---|---|---|
| Tropical apparent longitude: Sun, Moon, Mercury-Saturn | Shortest arc vs Horizons DE441 `ObsEcLon`; 10 epochs Sun/Moon, 9 epochs 1800-2200 planets | **INITIAL BASELINE (RATIFIED 2026-12-30): <= 2.0 arcsec** | 20/20 + 45/45 pass; max 1.445" (Moon, 2399-12-31; Sun 1.157"; planets 0.523"). Worst margin 0.555" (1.38x worst error). |
| Tropical nodes (Rahu/Ketu) | Same independent tropical reference | **PROPOSED/pending:** <= 1 arcsec draft; no independent fixture | Not measured; true-node diagnostic below is non-gated. |
| Sidereal Lahiri Sun/Moon | Horizons geometric J2000 vector -> IAU1976 precession to mean ecliptic of date minus independent Lahiri ayanamsa | **INITIAL BASELINE (RATIFIED 2026-12-30): <= 1.0 arcsec** | 20/20 pass; max 0.261" (Moon, 2399-12-31); margin 0.739" (3.83x). |
| Sidereal Lahiri Mercury-Saturn | Same independent sidereal reference | **INITIAL BASELINE (RATIFIED 2026-12-30): <= 1.0 arcsec** | 45/45 pass; max 0.054" (Saturn, 2000-01-01); margin 0.946" (18.5x). |
| Sidereal mean node (Rahu) | Meeus mean-node polynomial minus independent Lahiri ayanamsa | **INITIAL BASELINE (RATIFIED 2026-12-30): <= 1.0 arcsec** | 9/9 pass; max 0.409" (Rahu, 1800-01-01); margin 0.591" (2.44x). |
| True node | Diagnostic vs instantaneous osculating node from Horizons Moon state vector | **NON-GATED diagnostic; PROPOSED/pending** | Max diff 700.930" (0.1947 deg); models differ, so this is not a tolerance failure or baseline claim. |
| Ayanamsa profiles/decomposition | Verify tropical minus defined ayanamsa for each supported profile | **INITIAL BASELINE (RATIFIED 2026-12-30) for Lahiri component** (exercised by sidereal rows); **PROPOSED/pending** for other profiles | Lahiri rows pass within the 1.0" gates above; no independent fixtures yet for other profiles. |
| Ascendant (tropical and sidereal) | Independent GMST + low-order nutation + IAU1976 at 8 location-dates 1950-2100; plus 8 house location-dates × 2 frames × 3 methods via `bhava-spans` | **INITIAL BASELINE (RATIFIED 2026-12-30): <= 5.0 arcsec tropical and <= 5.0 arcsec sidereal** | 8+8 extended + 48 deep pass; extended max tropical 2.000" (CapeTown-2080; margin 3.000", 2.50x), max sidereal 1.795" (margin 3.205", 2.79x); deep max 2.000" (CapeTown-2080 tropical Placidus; margin 3.000", 2.50x). Not polar; deep houses only Placidus/Porphyry/equal. |
| MC, house cusps, full house systems | Independent GMST/nutation/obliquity + iterative Placidus, Porphyry, and equal cusp formulas via `/api/v1/ext/chart/bhava-spans` span layout (`ascendant_deg` + 12 `begin`/`madhya`/`end` spans; for P/O house 10 `madhya` = MC), 8 locations × tropical/Lahiri × 3 methods | **INITIAL BASELINE (RATIFIED 2026-12-30) for Placidus/Porphyry/equal only:** cusps <= 10 arcsec; MC and ascendant <= 5 arcsec. **PROPOSED/pending:** other house systems (Koch, Campanus, Regiomontanus, Sripati, etc.) and wider location-date grids | 656/656 pass (576 cusps + 48 ascendant + 32 MC). Max errors: cusps Placidus 3.197" (margin 6.803", 3.13x), Porphyry 2.238" (margin 7.762", 4.47x), equal 2.000" (margin 8.000", 5.00x); MC 2.238" (margin 2.762", 2.23x). No standalone MC/cusp field in REST/OpenAPI. |
| Panchanga indices at fixed sampled instants | Tithi, nakshatra+pada, yoga, karana from Horizons geometric Sun/Moon + independent Lahiri | **INITIAL BASELINE (RATIFIED 2026-12-30): exact indices, 0 mismatches** | 32/32 exact at 8 location-dates; minimum boundary margin 416.9" (Delhi-1990 nakshatra+pada). Fixture-scoped; not crossing-time validation. |
| Panchanga boundary crossings / transitions | 30-min Horizons Sun/Moon grid + independent Lahiri root-finding; API indices at +/-120 s around 5 limb crossings (karana/yoga/tithi/nakshatra+pada) | **INITIAL BASELINE (RATIFIED 2026-12-30):** exact limb index/side at +/-120 s and transitions exact (5/5); **PROPOSED/pending:** boundary time <= 60 s, finer/expanded grids, long-span flapping, and true crossings vs `ext/panchanga/windows` (constant-speed extrapolations, not gated as exact crossings) | 40/40 index checks + 5/5 transitions pass across 4 crossing groups from 49-node grid (`panchanga-1990-01-01T12Z..1990-01-02T12Z`); boundary instant not measured/gated. |
| Panchanga windows / polar windows | `ext/panchanga/windows` exact crossing semantics; polar-date behavior | **PROPOSED/pending:** windows are constant-speed extrapolations, not exact crossings; polar dates now return a partial 200 report (`tithi_window`/`karana_window` null + `*_error`, Choghadiya omitted + `*_error`, `sunrise_error`/`sunset_error`) instead of HTTP 500, covered by a Rust unit test | None of the 775 deep checks gates window instants; deep script deliberately gates indices around crossings instead; no independent window-time validation; polar partial-report semantics are unit-tested but not part of the independent matrix. |
| Solar crossings (Mesha pravesh/ingress, dasha/annual/Tajaka, Savana day) | Independent Horizons DE441 Sun crossing for two sidereal sign ingresses (Capricorn 1990, Aries 2024) vs `sign-entries` and `chart/rasi` at +/-120 s; broader solstices/equinoxes/leap/midnight/date-line and dasha/annual/Tajaka/Savana pending | **INITIAL BASELINE (RATIFIED 2026-12-30) for those two ingresses only:** crossing time <= 10 s; sign index/side exact at +/-120 s; Sun longitude diagnostic <= 2 arcsec. **PROPOSED/pending:** other ingresses/solstices/equinoxes, dasha/annual/Tajaka/Savana day, wider grids, own-backend residual <= 1e-6 day (0.0864 s) | 12/12 pass: crossing errors 0.16 s (Capricorn 1990) and 0.17 s (Aries 2024), max 0.17 s (margin 9.83 s, 58.8x); sign index/side matched at +/-120 s (8 checks); Sun longitude diagnostic max 0.009" (margin 1.991", 222x). Other crossing types not independently validated. |
| Sunrise/sunset/rise/set | Independent Meeus solar solver vs `exact-rise-set` and `chart/panchanga` in both modes; 6 non-polar sites + Tromso polar-day/night absence | **INITIAL BASELINE (RATIFIED 2026-12-30) for scoped samples:** Hindu <= 60 s; apparent <= 90 s (different limb/refraction convention); exact-vs-panchanga consistency <= 2 s; polar absence/null+`*_error` exact. **PROPOSED/pending:** moonrise/moonset, polar/high-latitude present events, wider dates/sites, exact apparent-mode convention alignment | 48/48 non-polar pass: max exact Hindu 1.60 s (margin 58.40 s, 37.5x), panchanga Hindu 1.92 s (margin 58.08 s, 31.25x), apparent panchanga 68.10 s at Reykjavik high latitude (margin 21.90 s, 1.32x), exact-vs-panchanga string 0.49 s (margin 1.51 s, 4.08x). 14/14 polar Tromso checks pass (independent absence 4/4, exact null 2/2, panchanga null+`*_error` 4/4, dependent limbs 4/4). |
| Eclipses | Solar/lunar contacts, maximum, local visibility across 1800s-2300s | **PROPOSED/pending:** contact/max <= 5 s with pinned Delta-T; local visibility boolean exact | Not independently validated against IMCCE/NASA canon. |
| Dasha period boundaries | Vimshottari, graha, rasi, annual/Tajaka starts; recompute target solar longitude at emitted JD; check drift per depth | **PROPOSED/pending:** target residual <= 1e-6 day equivalent; vs DE440 <= 120 s per solar-year boundary; no cumulative drift beyond bound | Not independently validated against DE440; ACCURACY.md/PyJHora parity baselines only. |
| Civil time / timezone / DST | Local civil + explicit offset to UT JD; DST gap/overlap; half/quarter-hour offsets; antimeridian; 23:30/00:30 rollovers | **INITIAL BASELINE (RATIFIED 2026-12-30, edge gate, non-astronomical): <= 1e-9 day; offset echoed exactly** | 98 `timezone_dst` + 400 `fuzz_timezone_dst` checks pass; 19 explicit-offset fixture cases measured max JD diff 0 day, fractional-hour 3.3e-13 vs <= 1e-9. No hidden tz dependency in tested numeric-offset path. |
| Polar latitudes | Rise/set absence must return null plus `*_error` (never sentinel); polar day/night; panchanga limbs; house behavior; polar panchanga windows | **INITIAL BASELINE (RATIFIED 2026-12-30, exact classification/edge gate): absence/null+`*_error` exact, no fabricated `00:00:00`; deep Tromso absence/null semantics exact (14/14)**; **PROPOSED/pending:** present events <= 60 s; independent polar house-panchanga validation; polar `ext/panchanga/windows` partial-report behavior is unit-tested (Tromso summer/winter), not independently gated | 42 `polar_high_latitude` checks pass (Svalbard/McMurdo/Tromso, high-lat chart); deep Tromso polar-day/night checks pass (independent absence 4/4, exact null 2/2, panchanga null+`*_error` 4/4, dependent limbs 4/4); polar windows unit test passes; no independent polar present-event or window-time check. |
| 1800-2399 boundaries and source strictness | 1799-12-31, 1800-01-01, 2399-12-31, 2400-01-01; source strictness; out-of-range behavior | **INITIAL BASELINE (RATIFIED 2026-12-30, edge gate): tested in-range points MUST be Swiss source; missing-path strictness MUST fail closed (never silent Moshier); deterministic output**; **PROPOSED/pending:** exhaustive out-of-range policy/documentation | 211 `ephem_range_boundaries` + 6 `ephem_source_strictness` checks pass; tested adjacent out-of-range dates observed `strict_ok source=swiss`. Longitude gates apply above. |
| Exact rule boundaries | 0/30/.../330 deg signs; nakshatra 13 deg 20 min and pada 3 deg 20 min; tithi 12 deg; karana half-tithi; yoga 13 deg 20 min; D30 5/10/18/25; D2/D11/D150 edges; +/- 1e-6 day probes | **INITIAL BASELINE (RATIFIED, Tier A exact): discrete index/side exact, 0 tolerance**; **PROPOSED/pending:** astronomical transition-instant tolerance | LeanSpec + 730 Lean differential + edge matrix exact/fuzz boundaries (7,078 varga + 986 fuzz + 1,370 panchanga + 438 nakshatra + 27 date checks) pass. |
| Wide sampling grid / all ayanamsa profiles / full houses | >= 60 chart instants across the full grid, all ayanamsas, all house methods, polar/antimeridian and eclipse dates | **PROPOSED/pending (sampling grid not satisfied)** | Current fixtures: 10 Sun/Moon epochs, 9 planet/mean-node epochs (1800-2200), 8 ascendant/panchanga location-dates (1950-2100), 8 house location-dates, 6 non-polar + 2 Tromso rise/set samples, 49-node 30-min panchanga grid, 2×25-node ingress grids. Still no all-house-methods/all-ayanamsas/eclipses/polar-present matrix. |

The validation harness, pinned fixtures, reference provenance metadata,
flags, and time-scale choices are committed; each run prints per-row errors
and per-field maxima. Any new independent row or truth claim MUST add pinned
fixtures/provenance and ratify its tolerance first. Any exceedance of a
ratified gate is a release blocker or an explicit, documented trusted-boundary
limitation. Initial baselines remain fixture-scoped and do not constitute
full astronomical truth validation or a formal proof of `f64`/FFI.

## 4. Required regression and CI gates

**Status of current CI (workflows inspected 2026-12-30):**
`.github/workflows/ci.yml` runs `cargo test --workspace --locked` (with
`JHORA_EPHE_DIR` pointing at `ephe/`), builds `jyotish-api` on Linux/Windows,
checks/builds WASM plus its Node smoke test, and builds the Android FFI
bindings. `.github/workflows/lean-verification.yml` adds Lean build/sorry scan,
provenance capture, static OpenAPI/API contract check, Lean executable and
exact Rust differentials, the edge-case matrix, the baseline, extended, and
deep cached independent-reference harnesses, an optional pinned Aeneas job,
and an optional oracle-parity job. `ci.yml` runs 27 ignored real-ephemeris
tests; the remaining live-Python year-mode test runs in the optional
`oracle-parity` job when the PyJHora environment is available. Locally all
13 selected oracle-parity scripts passed against PyJHora + pyswisseph
2.10.03, and the 28th ignored live-Python year-mode Rust test
(`real_ephemeris_year_modes_match_live_python_oracle`) passed with
`PYTHON=/tmp/opencode/oracle-venv/bin/python`; that test is wired into the
optional `oracle-parity` job. The full `check_all_endpoints.py` 43-row matrix
is also wired into that job (starting the PyJHora FastAPI locally via
uvicorn), and the live API/profile-isolation gate runs in
`lean-differential`. Hosted workflow run on commit `a38970b`: `ci` success,
`lean-differential` success, `lean-aeneas` (provisioned backend) success,
`oracle-parity` skipped because no repo variables were configured. The
subsequent live-gate/matrix workflow edits are pending the next hosted run.

| Gate | Command / evidence | Required result | Timing / status |
|---|---|---|---|
| Rust workspace tests | `cargo test --workspace --locked` | 0 failed. Recorded baseline: 532 passed, 28 ignored (README; JHORA_EPHE_DIR set); new ignores require justification. | Per PR; already in CI |
| Real-ephemeris tests | Run the ignored tests with `JHORA_EPHE_DIR` / `EPHE_PATH` set to `ephe/` | 0 failed; no silent skip of ephemeris-dependent cases | Per PR: **27 tests configured in `ci.yml`**; 28th live-Python-oracle test in optional `oracle-parity` job; 28/28 pass locally |
| Platform builds | `cargo build --release --locked -p jyotish-api`; wasm check/build + `node crates/jyotish-wasm/js/smoke.mjs`; Android NDK FFI build | All succeed | Per PR; already in CI |
| Lean spec | `cd lean && lake build`; sorry/axiom scan; counts match docs | Warning-free, zero `sorry`/`admit`/`native_decide`/axiom, counts updated together with `LEAN-VERIFICATION.md` | Per PR when Lean/spec changes; **configured in `lean-verification.yml`** |
| Lean executable differential | Build `lean`, then `SKIP_LEAN_BUILD=1 python3 parity/check_lean_executable.py` | 0 failed (recorded baseline: 730 passed, 0 failed); never silently drop checks | Per PR; **configured in `lean-verification.yml`** |
| Edge-case matrix | `python3 parity/check_edge_cases.py` | 0 failed, 0 skipped: recorded 10,767 pass (boundaries, polar, DST/timezone, range/source) | Per PR; **configured in `lean-verification.yml`** |
| Offline parity / vector harnesses | `parity/check_*.py` vector/differential checks that do not require the hosted service, plus Rust parity/vector tests | 0 failures; only allowlisted documented divergences | Per PR; **partially configured** (edge, OpenAPI, baseline+extended+deep independent-reference, and exact harnesses wired; remaining module vector harnesses still need CI coverage) |
| Full parity matrix (pinned oracle environment) | `python3 parity/check_all_endpoints.py` plus module checks with Python 3.11, pyswisseph 2.10.03, `PYJHORA_DIR`, `EPHE_DIR` pinned | 0 failures (recorded 43-row matrix: 24 pass, 10 documented divergences, 9 extension, 0 stubs, 0 failures); no new divergence without updating docs/allowlist | **Local full matrix PASS** (2026-12-30, 43 rows, 0 failures) against local PyJHora FastAPI (public hosted Space returned 404 during run); 13 selected scripts also pass; wired into optional `oracle-parity` CI job (hosted run pending) |
| API contract | Static OpenAPI/API inventory via `python3 parity/check_openapi_contract.py`; live REST/MCP gate via `python3 parity/check_live_api.py` (health/readyz, chart/full determinism, 422 validation, polar panchanga + windows partial reports, three-profile concurrent isolation, MCP HTTP + stdio 49 tools, missing-EPHE_PATH 503) | 0 mismatches; MCP 49-tool inventory matches; no profile cross-talk | **Static + live gates configured in `lean-verification.yml`**; local live gate **26/26 passed**; hosted workflow run **pending** |
| Aeneas refinement | `cd lean-aeneas && lake build`; regenerate `JyotishCore.lean` when `exact.rs`/`exact_dasha.rs` changes | Build warning-free; all callable translated functions have refinement proofs; no `sorry`/axiom | **PASS (integer exact modules)**: 25/25 callable functions proved, 36 theorems, standard axioms only; optional pinned job configured |
| Independent reference matrix | Baseline + expanded + deep harnesses and cached JPL Horizons DE441 fixtures (`check_independent_ephemeris[_extended|_deep].py --offline`) | 0 exceedances under ratified initial baselines for validated rows; remaining rows required | **INITIAL BASELINE PASS** (40/40 + 147/147 + 775/775 = 922/922; initial baselines ratified for validated rows; remaining matrix **PROPOSED/pending**); baseline + extended + deep **configured in `lean-verification.yml`** |
| Provenance capture | `python3 scripts/capture_provenance.py` capturing rustc/toolchain, `sweph-sys`/Swiss version, `.se1` checksums, pyswisseph version, PyJHora commit/tree, Python version, OS; upload artifact | Attached to every CI/parity/validation run; required fields asserted | **Capture implemented and configured in `lean-verification.yml`**; checksum/provenance assertion gate **pending** |

## 5. Pending items and non-claims

### Pending items

| Item | Current state | Closure criterion |
|---|---|---|
| Aeneas refinement of Rust exact core | `JyotishCore.lean` generated (28 defs / 25 callable functions, no axioms); `lake build` green/warning-free; 36 compiled refinement theorems across 4 proof files covering all 25 functions | Keep regenerated translation/proofs green on future `exact*.rs` changes; extend to f64/ephemeris only if modeled |
| Independent astronomical truth validation | Initial baselines ratified for validated rows: Sun/Moon 40/40 + expanded planets/mean-node/ascendant/panchanga 147/147 + deep 775/775 = 922/922 pass vs cached JPL Horizons DE441/independent formulas (stdlib only); deep coverage includes 656 house/MC/ascendant checks (Placidus/Porphyry/equal, tropical/Lahiri), 48 non-polar Sun rise/set + 14 polar semantics, 45 panchanga boundary probes/transitions, and 12 checks for two solar ingresses | Expand remaining house systems (Koch/Campanus/Regiomontanus/Sripati etc.), eclipses, moonrise/moonset, present polar/high-latitude events, true node, other ayanamsas, wider grid, exact panchanga boundary/window times vs true crossings, dasha vs DE440; gate polar windows partial-report regression; publish full report |
| Ratification of tolerances | **Partially complete:** initial baseline tolerances ratified 2026-12-30 for validated independent-reference rows (longitudes, ascendant, mean node, panchanga indices, Placidus/Porphyry/equal houses, non-polar Sun rise/set and polar absence semantics, panchanga boundary side/index+transitions at +/-120 s, two solar ingresses) and edge-matrix civil-time/polar-classification/source/date/exact-boundary gates; Tier B oracle-parity gates and unvalidated independent rows remain **PROPOSED**; legacy harness thresholds still inconsistent (0.002 deg to 0.05 deg; up to 180 s) | Validate and ratify remaining rows on wider + cross-platform samples; reconcile legacy harness thresholds with ratified tables |
| CI coverage of verification tiers | `ci.yml` covers workspace tests and 27 ignored real-ephemeris tests (WASM and Android builds); `lean-verification.yml` covers Lean build/sorry scan, exact Rust differential, edge matrix, independent JPL baseline+extended+deep, provenance capture, static OpenAPI contract, live API/MCP/profile-isolation gate (`check_live_api.py`), optional pinned Aeneas setup, and an optional oracle-parity job | Verify oracle-parity/Aeneas provisioning and all workflows on hosted GitHub runners; hosted 49-tool/live behavior remains verified locally pending hosted run |
| Polar panchanga windows | `/api/v1/ext/panchanga/windows` now returns a partial 200 report at polar dates with explicit `*_error` keys (Tromso summer/winter Rust unit test added); Rust panchanga/windows times remain constant-speed extrapolations, not exact crossings | Keep polar regression test green; gate window behavior separately from true crossing instants if independent crossing data is added |
| Edge-case coverage | `parity/check_edge_cases.py` + `edge_probe` example: 10,767 checks pass (0 failed, 0 skipped) covering boundaries/fuzz, polar, DST/timezone, date range, source gates, vector regressions | Keep green in CI; expand with oracle-dependent fixtures/tolerances |
| Provenance pinning | Independent fixtures include Horizons API/DE441 provenance and retrieval timestamps; `scripts/capture_provenance.py` exists and CI uploads provenance artifact; pyswisseph 2.10.03 recorded in docs; `.se1` checksums, linked Swiss version, PyJHora commit, and toolchains not yet asserted as a gate | Capture and assert provenance/checksums in CI and validation reports |
| OpenAPI/schema gate | Static `parity/check_openapi_contract.py` exists and is wired into `lean-verification.yml`; runtime REST/MCP response schema snapshots and live behavior checks pending | Add runtime schema/snapshot tests for REST and MCP and live API checks |
| Deeper LeanSpec models (beyond pure integer) | Round 15 adds (a) conditional bounded rational ephemeris/JD crossing + dasha row/clamp model, (b) partial binary64 bit-layout/classification model, (c) pure-integer varga method/override semantics; Round 16 adds exact nominal depth-1-6 row emission/cursor/clamping/cycle arithmetic for all 11 DashaKind families. Real Swiss values, true Sun-crossing/JD runtime rows, f64 arithmetic/rounding, and JSON/API plumbing remain outside | Extend only with faithful models/assumptions where feasible; keep parity oracle tests for unmodeled runtime behavior; do not claim full f64/ephemeris formal verification |

### Non-claims (MUST NOT be stated)

- Swiss Ephemeris/PyJHora parity is **not** independent astronomical truth;
  both share the trusted external boundary and are not formally verified.
- The engine is **not** end-to-end formally verified. Tier A covers the
  integer LeanSpec (and all 25 callable `exact.rs`/`exact_dasha.rs` functions refined via Aeneas); f64 code, FFI, Swiss C,
  PyJHora, OS/libm, and WASM/Android adapters are outside formal proof.
- The engine is **not** bit-for-bit identical to PyJHora on all inputs:
  documented truth-side divergences are intentional, and parity evidence is
  snapshot-bound to pinned vectors and oracle versions.
- Results under Moshier fallback or missing `.se1` data are **not**
  parity-grade and MUST NOT be presented as such.
- Polar dates MUST NOT be given fabricated rise/set/window times; null plus
  explicit `*_error` fields are the contract for rise/set fields.
  `/api/v1/ext/panchanga/windows` now follows that partial-report contract
  with HTTP 200 and explicit `*_error` keys (unit-tested); no accuracy claim
  is made for polar window instants beyond that behavior.
- Behavior outside the validated date range (including beyond 1800-2399) MUST
  NOT be claimed parity-grade without explicit ephemeris data and validation.
- Initial baseline tolerances are fixture-scoped regression gates ratified
  only for the sampled independent-reference rows listed in section 3; they
  are not exhaustive guarantees, not full astronomical truth validation, and
  not formal proofs of `f64`/FFI or external ephemeris data.
- Tolerances marked **PROPOSED** remain drafts, not measured results or
  ratified commitments.
- No independent validation is claimed beyond the scoped rows listed in
  section 3 for: other house systems (Koch, Campanus, Regiomontanus, Sripati,
  etc.), eclipses, moonrise/moonset, polar/high-latitude present-event times,
  true node, non-Lahiri ayanamsas, dasha boundaries vs DE440, the wide
  sampling grid, polar panchanga windows, or exact panchanga-window/boundary
  instants (the boundary checks validate limb indices at +/-120 s, not window
  times or extrapolated crossings).
- No claim is made that all classical rules or interpretive conventions are
  universally correct across traditions; the contract covers implemented
  rules and stated conventions.

## 6. Ratification checklist

- [x] Record provenance for the independent baseline fixtures (NASA/JPL
      Horizons API v1.2, DE441, query types, retrieval timestamps including
      deep fixture `2026-12-30T03:22:29Z`, epoch alignment notes), measured
      diffs (40/40 + 147/147 + 775/775), and edge-matrix baseline (10,767
      pass).
- [ ] Pin and assert full run provenance (Swiss library/data checksums,
      pyswisseph, PyJHora commit, toolchains); `scripts/capture_provenance.py`
      capture exists and CI uploads the artifact, but assertion is not a gate.
- [x] Ratify initial baseline tolerances for independently validated rows:
      tropical Sun/Moon/Mercury-Saturn <= 2.0"; sidereal Lahiri Sun/Moon,
      Mercury-Saturn, and mean node <= 1.0"; ascendant <= 5.0" (tropical and
      sidereal); panchanga indices exact; Placidus/Porphyry/equal cusps <=
      10.0" and MC <= 5.0" (scoped to deep span-layout samples); non-polar Sun
      rise/set Hindu <= 60 s, apparent <= 90 s, exact-vs-panchanga consistency
      <= 2 s; polar absence/null semantics exact; panchanga boundary limb
      index/side exact at +/-120 s and transitions exact; two solar ingress
      crossing times <= 10 s with sign/side exact at +/-120 s and longitude
      diagnostic <= 2.0"; plus edge-matrix civil-time, polar-classification,
      source/range, and exact-boundary gates.
- [ ] Validate and ratify remaining independent-matrix tolerances (other
      house systems, eclipses, moonrise/moonset, present polar/high-latitude
      events, true node, other ayanamsas, wide grid, exact panchanga
      boundary/window times, dasha vs DE440, polar windows fix/gate) and Tier B
      oracle-parity tolerances; reconcile legacy harness thresholds with the
      ratified table.
- [x] Configure CI workflow jobs for Lean build/sorry scan (LeanSpec +
      LeanSpecFull), 730-case Lean differential, 1,425-case LeanSpecFull
      modular suite, exact Rust differential, edge matrix, static OpenAPI/API
      contract, provenance capture, and baseline + extended cached
      independent-reference harnesses (`lean-verification.yml`).
- [x] Wire the deep independent harness into `lean-verification.yml`.
- [x] Add ignored real-ephemeris tests to `ci.yml` (27/27 pass locally) and
      wire the live-Python year-mode test into the optional `oracle-parity` job
      (28/28 pass locally with the PyJHora environment).
- [x] Run the 13 selected oracle-parity scripts locally against PyJHora +
      pyswisseph 2.10.03 (all pass).
- [x] Add live API/MCP/profile-isolation behavior gate
      (`parity/check_live_api.py`; 26/26 pass locally; wired into
      `lean-verification.yml`).
- [x] Hosted CI verified on `a38970b`: `ci` success, `lean-verification`
      (`lean-differential` + provisioned `lean-aeneas`) success.
- [x] Full `check_all_endpoints.py` matrix local-oracle PASS (24 pass,
      10 documented divergences, 9 extension, 0 failures, 43 rows); wired into
      optional `oracle-parity` job.
- [ ] Verify the next hosted workflow run (live API gate + full matrix step)
      and optionally run `oracle-parity` with configured PyJHora variables.
- [x] Implement baseline + expanded + deep independent reference validation
      harnesses and fixtures (40/40 Sun/Moon + 147/147 planets/mean-node/
      ascendant/panchanga + 775/775 houses/MC/rise-set/polar/boundary/ingress
      checks pass; 32/32 panchanga indices exact); remaining other house
      methods/eclipses/moonrise-moonset/wider-grid/polar-windows matrix
      pending.
- [x] Complete Aeneas refinement proofs for the pure-integer Rust exact core
      (25/25 callable functions, 36 theorems, build green/warning-free,
      standard axioms only).
- [x] Wire verified integer exact helpers into production paths (civil-day/
      JDN, `balance_ymd`, Vimshottari/antardhasa orderings, event seed lords,
      nakshatra lords, milliyears) with regression/parity tests.
- [x] Add Round 15 deeper LeanSpec models: pure-integer varga method/override
      semantics, conditional bounded rational ephemeris/JD row model, and
      partial IEEE-754 binary64 bit-layout/classification model (counts in
      `LEAN-VERIFICATION.md`).
- [x] Add Round 16 exact nominal row emission/cursor/clamping/cycle behavior
      for depths 1-6 and all 11 DashaKind families.
- [ ] Re-run the full gate set at each release and update this contract,
      `ACCURACY.md`, `API.md`, and `LEAN-VERIFICATION.md` in the same change
      whenever tolerances, divergences, counts, or claims change.
