# Accuracy and Verification Contract

Status: **PROPOSED contract (draft for ratification)** - 2026-12-29.
Applies to the `0.1.x` pre-release workspace.

This contract defines what the project may claim about accuracy, the evidence
tiers behind each claim, the regression gates, and the independent validation
still required. It complements the evidence documents
[`ACCURACY.md`](ACCURACY.md), [`LEAN-VERIFICATION.md`](LEAN-VERIFICATION.md),
[`API.md`](API.md), [`openapi.json`](openapi.json), and
[`../lean-aeneas/README.md`](../lean-aeneas/README.md). Measured numbers cited
as "recorded" come from those documents; tolerances marked **PROPOSED** are
drafts to validate, not ratified limits.

Normative terms: **MUST**, **MUST NOT**, **SHOULD**, **MAY**.

Core rule: "accuracy" is not one property. Four separate claims are defined
below, and each must be supported at the appropriate verification tier:
**Tier A** exact integer rules (zero tolerance), **Tier B** f64 runtime
arithmetic (bounded numerical tolerance), and **Tier C** trusted external
boundaries (Swiss Ephemeris / PyJHora, not formally proved). Passing Tier C
parity is **not** independent astronomical truth.

## 1. What "accuracy" means

| Axis | Question answered | Evidence basis | Current status (per repo docs) |
|---|---|---|---|
| **Internal consistency** | Does the engine agree with itself across equivalent paths, repeated calls, boundary conventions, profiles, and transports? | Determinism tests, cross-endpoint comparison, Lean/Rust differential, profile-isolation tests. Tier A exact; Tier B per-field tolerance. | Rust tests, Lean/Rust differential (730 checks), and endpoint checks exist; comprehensive cross-endpoint/profile/concurrency matrix pending. |
| **Reference parity** | Does the engine match pinned PyJHora + pyswisseph under identical inputs, flags, and ephemeris data? | Golden vectors, module harnesses, endpoint matrix. Exact except an explicit documented-divergence allowlist. | Recorded endpoint matrix (2026-12-12): 27 pass, 7 documented divergences, 9 extension checks, 0 stubs, 0 failures (43 rows). Snapshot-bound, not a proof. |
| **Independent astronomical truth** | Does the computed astronomy agree with a source independent of Swiss Ephemeris and PyJHora? | Cross-check against JPL DE440/DE441, Horizons, IMCCE/NASA, USNO, with time scale and ayanamsa convention pinned. | **BASELINE IMPLEMENTED**: `parity/check_independent_ephemeris.py` + cached JPL Horizons DE441 fixture; 40/40 Sun/Moon checks pass (max 1.445" tropical, 0.261" sidereal). Expanded truth matrix pending. |
| **API contract** | Do request/response shapes, validation, error codes, null/error semantics, determinism, capability reporting, and versioning match the documented contract? | Contract tests and schema checks against `API.md` and `openapi.json` for REST, MCP, WASM, and FFI. | Recorded endpoint matrix has 0 failures; MCP advertises 49 tools on both transports; CI covers wasm smoke and Android build. Automated OpenAPI/schema gate pending. |

**Convention vs truth.** Sidereal longitudes depend on the selected ayanamsa,
node mode, house method, and time scale. Parity with PyJHora/Swiss under the
same conventions is reference parity, not astronomical truth. Independent
validation MUST test tropical geometry against an independent source and test
the ayanamsa/convention separately against its definition.

## 2. Verification tiers

### Tier A - pure-integer exact rules (zero tolerance)

**Scope**

- **Lean spec:** `lean/LeanSpec.lean`, pinned toolchain
  `leanprover/lean4:v4.38.0-rc2`, core-only library. Recorded state: 251
  public theorems + 8 private helper lemmas, 194 definitions, warning-free
  build, no `sorry`, `admit`, `native_decide`, or custom axioms
  (`LEAN-VERIFICATION.md`). Covers the nakshatra/pada partition, tithi/yoga/
  karana bands, all 23 varga factors D2-D150, nominal seed/balance arithmetic
  for the 11 formalized dasha families (default-seed limits and generalized
  lord rotations), table-derived Ashtakavarga SAV total 337, exact rational `balanceYmd`,
  integer JDN/civil-day conversion, antardhasa orderings, event-seed lord
  tables, and the integer applicability model.
- **Rust exact mirror:** `crates/jyotish-core/src/exact.rs` and
  `exact_dasha.rs`, pure `u64` functions only. The Aeneas translation
  (`lean-aeneas/JyotishCore.lean`, 28 generated defs including 25 callable
  functions, no axioms) is built. All 25 callable functions now have compiled
  refinement theorems across `Refinement.lean`, `RefinementCore.lean`,
  `RefinementDasha.lean`, and `RefinementVarga.lean` (36 public theorems).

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
- Rust `crates/jyotish-core/tests/lean_spec_parity.rs` passes.
- Aeneas refinement build and proofs in `lean-aeneas/Refinement*.lean` MUST be
  green for any claim that the Rust exact core is formally refined. Current
  state: build green/warning-free, all 25 callable translated functions have
  compiled refinement proofs (36 public theorems); standard axioms only.
  This covers only the pure-integer exact modules, not `f64`/ephemeris/FFI.

**Current honest claim.** `LeanSpec.lean` is machine-checked. `exact.rs` and
`exact_dasha.rs` are Aeneas-translated and differential-tested; all 25 callable
translated functions now have compiled refinement proofs (36 public theorems,
`#print axioms` shows standard axioms only). f64/ephemeris/FFI paths remain
outside this refinement claim. Raw f64 arithmetic, ephemeris values, JD-anchored runtime
period rows, and hardware rounding are outside Tier A (see
`LEAN-VERIFICATION.md` section 4). Known exact-boundary floor differences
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
  reconciled with the proposed gates below during ratification.

**Proposed Tier B gates (PROPOSED - validate before ratification)**

Recorded baselines are quoted from `ACCURACY.md` for context only; they are not
by themselves acceptance gates.

| Quantity / layer | Proposed acceptance gate | Recorded baseline in repo docs |
|---|---|---|
| Tier A discrete outputs (sign, pada, tithi/yoga/karana, varga sign, lords, SAV totals) | Exact, 0 tolerance | LeanSpec; 730/730 Lean differential checks |
| Planet and node sidereal longitude vs pyswisseph 2.10.03, same `.se1` files and flags | <= 1e-4 deg (0.36 arcsec) | <= 6e-6 deg; nodes 0.000000 deg at 6 dp |
| Ascendant and house cusps (same JD precision and flags) | <= 0.002 deg (7.2 arcsec) | `swe_houses_ex` 0.000000 deg at 6 dp; apparent helper <= 0.0005 deg; 6 dp input JD rounding explains ~2e-4 deg ascendant deltas |
| Extended/special lagnas (rate-amplified sunrise family) | <= 0.05 deg (180 arcsec) | Sign-exact; rate family <= 0.05 deg |
| Sphutas / sahams / degree outputs with exact signs | <= 5e-4 deg (1.8 arcsec) | Exact-Swiss sphutas <= 4.5e-4 deg; Tajaka sahams <= 0.00046 deg; supplied Gulika <= 1e-6 deg; Tajaka lagna <= 0.00024 deg |
| Strength components, Bhava bala, Shadbala (dimensionless) | <= 0.05 | Components <= 0.02; Bhava <= 0.02; Vimshopaka 0.000000 |
| Tithi/karana boundary instants and windows | <= 1 s | <= 0.2 s |
| Sunrise/sunset/rise/set (same mode and flags) | <= 5 s | <= 1.8 s (exact Swiss path 0.0 s) |
| Solar-crossing instant (solver vs its own backend: ingress, dasha/annual/Tajaka) | <= 1e-6 day (0.0864 s) | Well below 1e-9 day; Tajaka pravesh 0.0 s vs solcross truth |
| Vimshottari/graha dasha boundaries vs hosted PyJHora | <= 0.02 h (72 s) where no documented convention difference; <= 0.15 h (540 s) with documented `dasha_start`/nominal-year convention | Worst ~0.09 h; other vectors <= 0.01 h |
| Rasi dasha starts (Varnada/Chakra) | <= 0.01 h (36 s) | <= 0.0083 h |
| Annual dasha starts | <= 0.167 h (600 s) for Patyayini; <= 0.0167 h (60 s) for others | Worst 450 s (Patyayini); others <= 30 s |
| Eclipse contact times (internal oracle path) | <= 1e-6 day (0.0864 s) | ~1e-9 day |
| Vratha/calendar boundary windows | <= 1 s | <= 0.016 min (~0.96 s) |
| Repeated call / cross-endpoint / cross-transport same input | Bit-identical where the same code path is used; otherwise Tier B per-field bound | Partially covered by workspace and endpoint tests; full matrix pending |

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

## 3. Independent reference validation matrix (baseline implemented; expanded matrix pending)

Baseline now exists: `parity/check_independent_ephemeris.py` validates
Sun/Moon tropical and sidereal Lahiri longitudes at 10 epochs spanning
1800-2399 against a cached NASA/JPL Horizons DE441 fixture
(`parity/independent_ephemeris_vectors.json`), with no third-party Python
packages. Current baseline: 20/20 tropical (max 1.445" vs 2.0" proposed) and
20/20 sidereal (max 0.261" vs 1.0" proposed). The broader matrix below
(additional bodies, ascendants/houses, panchanga crossings, eclipses,
rise/set) and tolerance ratification are still required before any
truth-grade or independently validated claim. Independent means the reference
path does not call Swiss Ephemeris or PyJHora.

**Reference sources (proposed)**

- Primary positions, rise/set, and solar crossings: JPL DE440/DE441 via
  SPICE/Skyfield or JPL Horizons, with apparent/geometric flags, Earth
  orientation, and time scale (TT/TDB/UT1, Delta-T) pinned and recorded.
- Eclipses: IMCCE/NASA canon or a JPL-based integrator with Delta-T pinned;
  compare TT/TDB first where possible so Delta-T does not hide contact errors.
- Civil time: independent Gregorian/Julian day formula and IANA tzdata for
  client-side DST conversion tests (the API accepts numeric offsets).
- Ayanamsa: check against the stated definition of each supported ayanamsa,
  separately from DE440 geometry. Sidereal longitude = tropical longitude
  minus the defined ayanamsa; verify that decomposition and report both terms.

**Sampling grid (proposed minimum, to be pinned as a versioned fixture)**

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
  with Lahiri and Tropical as mandatory profiles.

**Required checks and proposed tolerances (PROPOSED - validate)**

| Area | Check | Proposed tolerance |
|---|---|---|
| Tropical longitudes, Sun/planets/nodes | DE440/Horizons vs engine with same flags and apparent/geometric mode; shortest arc | <= 1 arcsec (0.00028 deg) |
| Tropical Moon longitude | Same, lunar-specific | <= 3 arcsec (0.00083 deg) |
| Sidereal longitude and ayanamsa | Verify tropical minus defined ayanamsa and compare to Swiss-matched convention | <= 2 arcsec (0.00056 deg) total; convention formula checked separately |
| Ascendant / MC / house cusps | Independent GMST/obliquity/house formula at sample locations including high latitude | Asc/MC <= 5 arcsec (0.0014 deg); cusps <= 10 arcsec (0.0028 deg) |
| Panchanga boundary instants (tithi, karana, yoga, nakshatra, sign ingress) | DE440-derived crossings; verify index at instant and crossing time; test +/- 1e-6 day around crossing | Boundary time <= 60 s; index side exact once the epoch is fixed; exactly one transition, no flapping |
| Solar crossings (Mesha pravesh/ingress, dasha/annual/Tajaka, Savana day) | Solstices/equinoxes, leap years, midnight/date-line straddling; compare crossing JD and recompute residual | vs DE440 <= 30 s; own-backend residual <= 1e-6 day (0.0864 s) |
| Sunrise/sunset/rise/set | Both `rise_set_mode` values with matched limb/refraction convention; polar day/night | <= 60 s when conventions match; event exists/absent classification exact |
| Eclipses | Solar/lunar contacts, maximum, local visibility across 1800s-2300s | Contact/max <= 5 s with pinned Delta-T; local visibility boolean exact |
| Dasha period boundaries | Vimshottari, graha, rasi, annual/Tajaka starts over full lifespan; recompute target solar longitude at emitted JD; check drift at each depth | Target residual <= 1e-6 day equivalent; vs DE440 <= 120 s (2 min) per solar-year boundary; no cumulative drift beyond same bound |
| Civil time / timezone / DST | Local civil + explicit offset to UT JD; DST gap/overlap and half/quarter-hour offsets; odd local date at 23:30/00:30 | <= 1e-9 day (0.0864 ms) vs independent formula; offset echoed exactly; no hidden timezone database dependency |
| Polar latitudes | Rise/set absence must return null plus `*_error` (never sentinel times); polar day/night; panchanga dependent limbs; house behavior | Absence classification exact (0 tolerance); present events <= 60 s; no fake `00:00:00` values |
| 1800-2399 boundaries | 1799-12-31, 1800-01-01, 2399-12-31, 2400-01-01; source strictness; out-of-range behavior | In-range MUST be Swiss source (not Moshier); no silent fallback; out-of-range deterministic and documented; positions within longitude gates |
| Exact rule boundaries | 0/30/.../330 deg signs; nakshatra 13 deg 20 min and pada 3 deg 20 min; tithi 12 deg elongation; karana half-tithi; yoga 13 deg 20 min sum; D30 5/10/18/25 bands; D2/D11/D150 edges; +/- 1e-6 day probes | Discrete index exact (0 tolerance); transition instant within boundary tolerance; single transition; documented half-open side |

The validation harness, pinned fixture, reference source versions, flags,
time-scale choice, and a per-field max/mean report MUST be committed (or
generated as a checked artifact) before a truth claim is made. Any exceedance
is a release blocker or an explicit, documented trusted-boundary limitation.

## 4. Required regression and CI gates

**Status of current CI (`.github/workflows/ci.yml`, inspected 2026-12-29):**
it runs `cargo test --workspace --locked` (with `JHORA_EPHE_DIR` pointing at
`ephe/`), builds `jyotish-api`, checks/builds WASM plus its Node smoke test,
and builds the Android FFI bindings. It does **not** yet run Lean, the Lean
differential, parity harnesses, Aeneas, ignored real-ephemeris tests, or the
independent matrix. The gates below are therefore partly proposed CI work.

| Gate | Command / evidence | Required result | Timing / status |
|---|---|---|---|
| Rust workspace tests | `cargo test --workspace --locked` | 0 failed. Recorded baseline: 433 passed, 26 ignored (README); new ignores require justification. | Per PR; already in CI |
| Real-ephemeris tests | Run the ignored tests with `JHORA_EPHE_DIR` / `EPHE_PATH` set to `ephe/` | 0 failed; no silent skip of ephemeris-dependent cases | Per PR / scheduled; **pending CI job** |
| Platform builds | `cargo build --release --locked -p jyotish-api`; wasm check/build + `node crates/jyotish-wasm/js/smoke.mjs`; Android NDK FFI build | All succeed | Per PR; already in CI |
| Lean spec | `cd lean && lake build`; sorry/axiom scan; counts match docs | Warning-free, zero `sorry`/`admit`/`native_decide`/axiom, counts updated together with `LEAN-VERIFICATION.md` | Per PR when Lean/spec changes; **add CI job** |
| Lean executable differential | Build `lean`, then `SKIP_LEAN_BUILD=1 python3 parity/check_lean_executable.py` | 0 failed (recorded baseline: 730 passed, 0 failed); never silently drop checks | Per PR; **add CI job** |
| Offline parity / vector harnesses | `parity/check_*.py` vector/differential checks that do not require the hosted service, plus Rust parity/vector tests | 0 failures; only allowlisted documented divergences | Per PR; **add CI job** |
| Full parity matrix (pinned oracle environment) | `python3 parity/check_all_endpoints.py` plus module checks with Python 3.11, pyswisseph 2.10.03, `PYJHORA_DIR`, `EPHE_DIR` pinned | 0 failures (recorded 43-row matrix: 27 pass, 7 documented divergences, 0 stubs, 9 extension, 0 failures); no new divergence without updating docs/allowlist | Scheduled and pre-release; **add gate** |
| API contract | Validate REST/MCP responses and route/tool inventory against `API.md` and `openapi.json`; polar null/`*_error`, 422 rules, explicit timezone requirement, determinism, profile isolation | 0 mismatches; MCP 49-tool inventory matches; no profile cross-talk | Per PR / pre-release; **pending automated gate** |
| Aeneas refinement | `cd lean-aeneas && lake build`; regenerate `JyotishCore.lean` when `exact.rs`/`exact_dasha.rs` changes | Build warning-free; all callable translated functions have refinement proofs; no `sorry`/axiom | **PASS (integer exact modules)**: 25/25 callable functions proved, 36 theorems, standard axioms only |
| Independent reference matrix | Baseline harness + cached JPL Horizons DE441 fixture exists (`parity/check_independent_ephemeris.py`) | 0 exceedances under ratified tolerances; expanded matrix required | **BASELINE PASS** (40/40 Sun/Moon); expanded matrix/tolerance ratification pending |
| Provenance capture | Record rustc/toolchain, `sweph-sys`/Swiss version, `.se1` file checksums, pyswisseph version, PyJHora commit/tree, Python version, OS | Attached to every CI/parity/validation run | **Pending** automated capture |

## 5. Pending items and non-claims

### Pending items

| Item | Current state | Closure criterion |
|---|---|---|
| Aeneas refinement of Rust exact core | `JyotishCore.lean` generated (28 defs / 25 callable functions, no axioms); `lake build` green/warning-free; 36 compiled refinement theorems across 4 proof files covering all 25 functions | Keep regenerated translation/proofs green on future `exact*.rs` changes; extend to f64/ephemeris only if modeled |
| Independent astronomical truth validation | Baseline JPL Horizons DE441 Sun/Moon check implemented and passing (40/40) via `parity/check_independent_ephemeris.py`; broader truth matrix not yet covered | Expand section 3 matrix (planets, houses, crossings, eclipses, rise/set), ratify tolerances, publish full report |
| Ratification of proposed tolerances | All gates marked PROPOSED; existing harness thresholds are inconsistent (0.002 deg to 0.05 deg; up to 180 s) | Validate on expanded + cross-platform samples; ratify or replace; reconcile harness thresholds |
| CI coverage of verification tiers | New `.github/workflows/lean-verification.yml` covers Lean, exact Rust differential, edge matrix, independent JPL baseline; Aeneas job currently skips unless local backend exists; oracle parity/provenance/OpenAPI jobs still missing | Provision portable Aeneas dependency in CI; add oracle parity, provenance, OpenAPI/API contract jobs; verify workflow on GitHub |
| Edge-case coverage | `parity/check_edge_cases.py` + `edge_probe` example added: 10,767 checks pass (0 failed, 0 skipped) covering boundaries, polar, DST/timezone, date range, source gates | Keep green in CI; expand with oracle-dependent fixtures/tolerances |
| Provenance pinning | pyswisseph 2.10.03 recorded in docs; `.se1` checksums, linked Swiss version, PyJHora commit, and toolchains not a gate | Capture and assert provenance in CI and validation reports |
| OpenAPI/schema gate | `docs/openapi.json` exists; no automated schema diff/contract test found | Add schema/snapshot tests for REST and MCP and wire into CI |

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
  explicit `*_error` fields are the contract.
- Behavior outside the validated date range (including beyond 1800-2399) MUST
  NOT be claimed parity-grade without explicit ephemeris data and validation.
- Proposed tolerances in this file are drafts, not measured results or
  ratified commitments.
- No claim is made that all classical rules or interpretive conventions are
  universally correct across traditions; the contract covers implemented
  rules and stated conventions.

## 6. Ratification checklist

- [ ] Pin and record provenance (Swiss library/data, pyswisseph, PyJHora
      commit, toolchains) and baseline measured diffs.
- [ ] Validate and ratify the Tier B and independent-matrix tolerances;
      reconcile legacy harness thresholds with the ratified table.
- [ ] Add CI jobs for Lean build/sorry scan, 730-case Lean differential,
      pinned oracle parity matrix, ignored real-ephemeris tests, API schema
      contract, and provenance capture.
- [x] Implement baseline independent reference validation harness + fixture
      (`parity/check_independent_ephemeris.py`, 40/40 Sun/Moon pass); expanded
      matrix remains pending.
- [x] Complete Aeneas refinement proofs for the pure-integer Rust exact core
      (25/25 callable functions, 36 theorems, build green/warning-free,
      standard axioms only).
- [ ] Re-run the full gate set at each release and update this contract,
      `ACCURACY.md`, `API.md`, and `LEAN-VERIFICATION.md` in the same change
      whenever tolerances, divergences, counts, or claims change.
