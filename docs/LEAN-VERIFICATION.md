# Lean Verification Summary (publishing gate evidence)

Status: VERIFIED (independent audit of the 179-theorem Round 9 state
passed; Round 10 expanded to 212 public theorems, Round 11 to 244, and
Round 12 (event seeds + applicability) to 251, Round 13 (dasha-year modes,
event clock fractions, remaining graha tables) to 304, Round 14 (rotated
balances, depth 4-6 nominal recursion, extra bespoke tables) to 372, and
Round 15 (varga method/override semantics, bounded rational ephemeris/JD
rows, partial binary64 bit-layout/classification model) to 524, and Round 16
(exact nominal row emission, cursor, clamping and cycle behavior) to 608
public theorems, all built warning-free; see section 3).
This document summarizes, with
theorem-level traceability, what the Lean spec in `lean/LeanSpec.lean`
machine-checks about the PyJHora-to-Rust port arithmetic core, what it
deliberately does not cover, and how the uncovered classes are covered
instead (parity oracle tests). It is an evidence summary for the owner
gate "full Lean verification before publishing", with the boundary of
"full" stated explicitly in section 5.

Artifact under discussion: `lean/LeanSpec.lean` (10036 lines; 608 public
theorems plus 8 private helper lemmas, and 361 definitions by
`grep -c '^theorem'` / `grep -c '^def '`), built with the pinned toolchain
`leanprover/lean4:v4.38.0-rc2` (`lean/lean-toolchain`), core-only library
(`lean/lakefile.lean` declares no dependencies; only Lean core tactics
such as `omega`, `decide`, `simp`, and `by_cases` are used).

## 1. Scope summary (per expansion round)

Round labels follow the expansion-task sequence that produced the file.
"Cumulative" is the theorem count after that round.

| Round | Theorems added (cumulative) | Defs added | Coverage |
|---|---|---|---|
| Base | 5 (5) | 6 | Milli-degree partition core: `circleMilli`, `padaIdx`, `nakIdx`, `padaNum`, `nakIdxDirect`, `navamsaStart`; theorems `padaIdx_lt`, `nakIdx_lt`, `padaNum_bounds`, `nakIdx_eq_direct` (108-partition equals 27-partition on every longitude), `navamsaStart_lt`; Ujjain concrete examples (Moon 306782 -> nakshatra 23 pada 1; Lagna 352828 -> nakshatra 26 pada 2). |
| Round 1 | 8 (13) | 8 | `segIdx` segment index with `segIdx_lt_factor`; first varga sign functions `d2Sign` (Hora), `d3Sign` (Drekkana, via `d3Offset`), `d9Sign` (Navamsa, reusing `navamsaStart`), `d10Sign` (Dasamsa), `d30SignOdd`/`d30SignEven` (Trimsamsa); each `< 12` range theorem; Ujjain decides. |
| Round 2 | 30 (43) | 30 | Remaining varga factors, completing all 19 factors D2-D60: `d4Sign` (offsets [0,3,6,9]), `d5Sign` (absolute odd/even sequence tables, no start addition, via `d5Odd`/`d5Even`), `d6Sign`, `d7Sign`, `d8Sign`, `d11Sign` (anti-zodiacal `(12 - sign % 12) % 12`), `d12Sign`, `d16Sign`, `d20Sign`, `d24Sign`, `d27Sign` (element table 0,3,6,9 - verified different from D9), `d40Sign`, `d45Sign`, `d60Sign`; start-sign and final-sign `< 12` theorems for each; Lagna/Sun decides cross-checked against the Python `serializers.varga_sign` oracle. |
| Round 3 | 14 (57) | 11 | Vimshottari seed: `lordPosOfNak` (nak % 9, nine-lord cycle incl. Mercury 17y), `lordIdOfPos`, `lordIdOfNak`, `nextLordPos`, `mdYearsMilli` table, `nakStartMilli`/`nakEndMilli`, `remainingMilli`/`elapsedMilli`, `balanceMilliYears` (floored milli-years); theorems: lord/id/next bounds (< 9), period bound, cycle sum = 120000, `moon_in_nak_span`, `remainingMilli_mul27_le`, `elapsedMilli_mul27_le`, `balanceMilliYears_le`, `balanceMilliYears_nonneg`; tribhagi: `tribhagiBalanceMilliYears` (exact-third basis), `tribhagiBalanceMilliYears_mul_three_le`, `tribhagiBalanceMilliYears_relates`, `tribhagiCycleSumMilli` = 40000. |
| Round 4 | 9 (66) | 5 | Generalized Vimshottari seed: `lordPosOfNakSeed` (euclidean `(nak - seedStar + 3) mod 9` in truncation-safe Nat form), `lordPosOfNakSeed_lt_9`, `lordPosOfNakSeed_default` (agreement with `lordPosOfNak` at seedStar = 3 for all nak), `lordPosOfNakSeed_eq_add30` (truncated form under `seedStar <= nak + 30`), `lordIdOfNakSeed` + bound. Tribhagi micro-rounding: `tribPeriodMicro`, `tribPeriodMicro_close` (error at most 1 micro-year unit), `tribhagiBalanceMicroYears`, `tribhagiBalanceMicroYears_relates` (within 1001 micro-units of one third of the milli balance). Depth-2 ratios: `subPeriodMilliYears` (parent*child/120000 floored), `subPeriodMilliYears_le_parent`, `subPeriodMilliYears_sum_le`, `subPeriodMilliYears_sum_ge` (floor-loss bound +8). |
| Round 5 | 17 (83) | 16 | Yogini (7 theorems): `yoginiLordPos` (`(nak + 3) % 8`, proved equivalent to the explicit star lists), `yoginiLordId`, `yoginiMdYearsMilli` (1..8y, sum 36000), `yoginiNextLordPos`, `yoginiBalanceMilliYears` + bound/nonneg. Ashtottari (10 theorems): segment-partition defs `ashtottariLordPos` (cumulative thresholds), `ashtottariLordId`, `ashtottariMdYearsMilli` (sum 108000), `ashtottariNextLordPos`, `ashtottariStartIdx`, `ashtottariSegCount` (+ sum = 27), `ashtottariSegStartMilli`, `ashtottariSegEndMilli`, `ashtottariMoonLinear` (wrap +360000), `ashtottariRemainingMilli`, `ashtottariBalanceMilliYears` (segment fraction), `ashtottariRemaining_bound` (segment containment), balance bound/nonneg. |
| Round 6 | 35 (118) | 25 | Generated-mapping clones, five systems (7 theorems + 5 defs each): Shodasottari (116y, generated seed star 8), Dwadasottari (112y, seed star 27, reverse walk), Panchottari (105y, seed star 17), Chathuraaseethi Sama (84y, seed star 15), Shastihayani (60y, block mapping counts 3,4,3,4,3,4,3,4). Per system: affine (or block-threshold) `LordPos`, `LordId` table, `MdYearsMilli` table, cycle-sum decide, `NextLordPos`, `BalanceMilliYears`, balance <= period + nonneg. |
| Round 7 | 21 (139) | 15 | Deferred generated clones, three systems (7 theorems + 5 defs each): Sataatbika (100y, seed star 27), Dwisatpathi (72y, seed star 19), Shattrimsa Sama (36y, Yogini cycle with generated mapping seed star 22, non-Sun seed lord Moon). Same per-system pattern as round 6. |
| Round 8 | 14 (153) | 8 | Generalized seed-star rotations: `lordPosOfNakSeedGen`/`...Rev` (euclidean walk forms mirroring Rust `generated_seed_lord`, bounds + 7 default-agreement theorems for the clone families), Ashtottari and Shastihayani Python `%28` segment-rotation forms (`ashtottariLordPosSeed`, `shastihayaniLordPosSeed`, bounds + default agreements). Defaults remain fully balance-verified by rounds 3-7. |
| Round 9 | 26 (179) | 7 | Structural partition additions: `padaIdx_mono`, exact half-open band iff (`padaIdx_bounds_of_eq` / `padaIdx_eq_iff_bounds`); `tithiIdx_bounds`, `yogaIdx_bounds`, `karanaIdx_bounds`; exact tithi/yoga/karana bands and soundness (`div_band`, `div_band_sound`, `tithiIdx_band`, `tithiIdx_eq_of_band`, `yogaIdx_band`, `yogaIdx_eq_of_band`, `karanaIdx_band`, `karanaIdx_eq_of_band`); modulo-12 injection and D9/D10 segment injectivity (`add_mod12_inj`, `d9Sign_seg_inj`, `d10Sign_seg_inj`); generic varga segment partition (`segIdx_mono`, `segIdx_bounds_of_eq`, `segIdx_eq_iff_bounds`, `segIdx_band_stable`); exact unrounded sub-period sum (`subPeriodProductSum_exact`) and nominal dasha-tree tiling (`subPeriodCums`, `subPeriodCums_tiling`); classical BAV totals (`bavTotals`, `bavTotals_sum` = 337) and table-derived invariant (`bavSourceCounts`, `bavSourceCounts_totals`, `savTotal_337`). Ujjain reference examples. |
| Round 10 | 33 (212) | 16 | Complete varga injectivity for all injective factors D2-D8, D11, D12 (`d2Sign_seg_inj`..`d12Sign_seg_inj`) plus D12 surjectivity (`d12Sign_surj`); higher vargas D81, D108, D144, D150 (`d81Sign`, `d108Sign`, `d144Sign`, `d150UniformSign`, `d150DevaKeralamSign` with `< 12` bounds) and exact Chandra Kala Nadi 150-interval `1/504`-degree grid (`cknGrid504_length` = 151, `cknGrid504_strictMono`, `cknGrid504_all_from_vargas`, `cknGrid504_covers_all_vargas`); dynamic per-chart Ashtakavarga (`bavOffsets`, `bavInSign`, `savInSign`, `bavChartTotal_eq`, and `savChartTotal_337` proved for all `pos : Nat -> Nat`) plus Trikona Sodhana (`trikonaReduce_le`, `trikonaReduce_idem`); perturbation stability (`div_band_margin_stable`) and Tribhagi half-integer exclusion (`tribhagi_never_half_integer`); parameterized `DashaSystem` abstraction (`nextPos_lt`, `balance_le_period`, `balance_nonneg`). |
| Round 11 | 15 (244) | 21 | Reference-extension round (LeanSpec §§13): corrected D2 to the current Rust Uma Shambhu layout (matching refreshed `parity/vectors.json`); factor dispatcher `vargaSign` / `vargaSignLon` with `< 12` theorem for all 23 factors (including D81/D108/D144/D150); exact rational half-even rounding `roundQuotRem` / `roundHalfEvenNat` with proved half-unit error bound; proleptic Gregorian `civilDayNumber` / `julianDayNumber` (8 JDN parity examples) and exact micro-day `balanceYmd` (`panchanga_date_diff`) with month `< 12`, day `≤ 30`, and all 8 vimshottari `balance_raw` vector triples proved by `decide`; `antardhasa_option` 1..6 orderings (`antardhasaPos` range, injectivity, option-1/2 closed forms, nine nominal depth-2 rows with length and parent bound); `emittedRows` cycle-multiplicity length theorem; unified `DashaKind` dispatcher over all 11 formalized families with lord `< 9` and balance `≤ 30000` bounds; single-file verified CLI `leanSpecCli` (`lake exe leanSpecCli`) and `parity/check_lean_executable.py` (716 differential checks passing). |
| Round 12 | 7 (251) | 18 | Event-seeded and applicability round (LeanSpec §§14-15): Tithi/Karana/Yoga seed-lord tables (`tithiSeedLord`, `karanaSeedLord`, `yogaSeedLord`) with range proofs and the `eventSeedLord` dispatcher `< 9`; rational clock-fraction upper-clamp model (`clampFractionNumerator_le`); applicability gating full house-owner strength cascade (`Applicability.*`: `HOUSE_OWNERS`/`HOUSE_STRENGTHS` tables, rāśi-dṛṣṭi, occupant counts, stronger-planet rules 1-4 + degree tiebreak, Scorpio/Aquarius owner override, nine conditional-system bits) with `houseOwnerTable_lt_9`, `applicableBits_length`, and Delhi/Chennai oracle bitmask examples proved by `decide`; CLI `E` and `G` commands; parity suite expanded to 730 checks (12 event seed + 2 applicability). |
| Round 13 | 53 (304) | 34 | Dasha-year and remaining-table round (LeanSpec §§16-17): `DashaYearMode` (`sidereal`, `savana360`, `tropical`, `meanSidereal`, `lunar`) with exact nanoday constants, positivity/day bounds/order/monotonicity/offset proofs; exact rational `eventClock`/`AngleSegment`/`ExactClockSegment` models for clock fractions with valid-clock clamp bounds and Ujjain examples; pure-integer tables for Tara, Saptharishi, Panchasvara, Naisargika, Karaka, and Kaala seed/period/weight properties with examples. Remaining full runtime/event system row generation and f64 clock paths remain out of scope. |
| Round 14 | 68 (372) | 34 | Rotated-balance and recursion round (LeanSpec §18): generalized Ashtottari/Shastihayani rotated balance fractions with default-agreement theorems; nominal depth 4-6 recursive child duration/tiling/row-count arithmetic and emission-cycle multipliers for dasha families; additional pure-integer tables/properties for Rashmi, Moola, Aayu (Pindayu/Nisargayu/combustion/Tithi dwell), and Buddhigathi. Full runtime row generation, ephemeris-dependent crossings, and f64 clock paths remain out of scope. |
| Round 15 | 152 (524) | 76 | Deeper-models round (LeanSpec §§19-21): varga method/override semantics pure-integer mirror (`method`/`chart_method` ranges, D2 default/effective-method precedence, D2 variants 1-6, D150 1-8, `base_rasi`/`count_from_end_of_sign` projection, D2 method-5 Kashinatha sign model via `Applicability.houseOwner`, method-1 agreement with existing `vargaSign`); bounded rational ephemeris + JD-anchored row model (`RationalJd` 1e-9-day ticks, conditional `BoundedEphemeris` monotonicity/Lipschitz/error hypotheses, first-crossing bracketing/uniqueness/error bounds, fixed-point dasha row contiguity/clamping and partial cursor/last-child semantics); partial IEEE-754 binary64 bit-layout/classification model (sign/exponent/fraction fields, exhaustive disjoint kinds, exponent/significand bounds, canonical zero/infinity, NaN payload condition, structural/quantization lemmas). Adds 4 structures, 1 inductive, 36 examples. Still unmodeled: real Swiss ephemeris values/f64 evaluation, true-sidereal Sun crossings, full runtime row emission, real f64 arithmetic/rounding semantics, JSON/API plumbing and f64 varga degree scaling. |
| Round 16 | 84 (608) | 22 | Exact nominal row-emission round (LeanSpec §22): generic `NominalRow`/`ChildCursorEntry` tree and cursor engine (`emitNominalRows`, length `n^d`, path/start/duration bounds, leaf-sum ≤ parent, ordered starts, cursor contiguity); Vimshottari depths 1-6 (`vimTreeRows`, `vimRootCycleRows`, `vimEmissionRows`, counts `9^d` normal and `3*9^d` tribhagi up to 1,594,323 rows at depth 6, cycle sum ≤ 120,000, all antardhasa option orderings); last-child-to-parent-end clamping (`clampedEntriesRows`, `vimClampedChildRows`, exact tiling and duration sum); all 11 `DashaKind` families with cycle multiplicity (normal/tribhagi 1/3, Yogini 3, Shastihayani 2, Dwisatpathi 2, Shattrimsa 3, sum/length/ordering bounds); Ujjain examples. Adds 2 structures, 21 examples. Still unmodeled: real JD/f64 runtime emission, per-leaf f64 rounding, and JSON/API output shape. |

Total varga coverage in the Lean spec: all 23 factors D2, D3, D4,
D5, D6, D7, D8, D9, D10, D11, D12, D16, D20, D24, D27, D30, D40, D45,
D60, D81, D108, D144, and D150 (sign `< 12` theorems for every final
sign function, plus exact 151-point Chandra Kala Nadi boundary grid
verification). Total dasha-seed coverage:
Vimshottari (+ generalized seed, + tribhagi milli/micro, + depth-2
nominal ratios), Ashtottari, Yogini, Shodasottari, Dwadasottari,
Panchottari, Chathuraaseethi Sama, Shastihayani, Sataatbika,
Dwisatpathi, Shattrimsa Sama.

Round 9 scope notes: the generic `segIdx` partition/interval theorems
apply to the 18 factors with equal 30/f segments; D30 uses unequal
Trimsamsa bands (its own `d30SignOdd`/`d30SignEven` range theorems), so
`segIdx` does not model it. Segment injectivity is proved for every
injective factor `<= 12` (`D2`-`D8`, `D9`, `D10`, `D11`, `D12`), and factors
above 12 cannot be injective (more segments than signs). The `subPeriodCums_tiling` theorem is the
exact-rational nominal tiling, not the JD-anchored runtime rows.
`bavSourceCounts` is derived from the classical benefic-house table's
per-source counts; `savTotal_337` is the resulting fixed SAV total, not a
per-chart positional enumeration. The counts-to-`ASHTAKA_VARGA_HOUSES`
transcription was checked externally against the Rust table, not inside
Lean.

## 2. Verification method

- Nat milli-degree mirror semantics. Longitudes are integers in
  milli-degrees (circle = 360000, `circleMilli`); sign width, pada
  width (30000/3), and nakshatra span (360000/27) enter only through
  exact integer division/multiplication forms mirroring the Rust
  integer variants and the f64 formulas: `padaIdx = (lon*108)/360000`,
  `segIdx = (degMilli*factor)/30000`, nakshatra remaining fraction
  kept exact as `remainingMilli*27/360000` (the span 360000/27 is not
  an integer, so it is never materialized as a rounded constant),
  dasha balances as floored milli-years
  `((remaining*27) * periodMilli) / 360000`. Ashtottari segment
  fractions use `remaining*27 / (count*360000)` with floored segment
  boundaries, mirroring the Rust segment loop including its
  wrap-segment `pl += 360` convention.
- Floor classes (documented per round in LeanSpec comments):
  (a) Exact classes - partition identities, mod-12 sign bounds, lord
  tables, cycle sums: proved exactly by `omega`/`decide`.
  (b) Floored milli-year/micro-year balances vs f64: Nat values are
  floors of the exact rational fractions; they differ from the f64
  value by under 1 milli-year solely because span boundaries are
  floored. The difference is visible only when the exact f64 balance
  lands precisely on a milli-year integer; such boundary inputs are
  excluded from `decide` assertions and named in comments/reports
  (examples: Yogini at 100.0 degrees f64 1500 vs Nat 1499 milli-years;
  Ashtottari wrap segment at 10.0 degrees f64 3750 vs Nat 3749).
  (c) Tribhagi micro-rounding is exact: period thirds in micro-years
  have fractional parts 0, 1/3, 2/3 only (never 1/2), so half-up
  (Nat), half-even (Python `round(-, 6)`), and half-away (Rust f64
  `round()`) coincide; proved bound is 1 micro-unit (round 4).
  (d) Depth-2 sub-periods are Nat floors of the f64 nominal product
  `parent * (child / 120)`; sum bounds (at most parent, at least
  parent - 8) are proved.
- Concrete checks: every round asserts `decide` examples for the
  Ujjain chart (Moon 306782, Lagna 352828, Sun 256890 milli-degrees)
  and at least one additional oracle-matched longitude per system,
  cross-checked by read-only Python 3.11 oracle replication (f64
  fraction arithmetic from the Python const tables, and where
  applicable the generated parity vectors, e.g.
  `parity/vimshottari_vectors.json` Ujjain `balance_raw [17,10,5]`).
  Values are only asserted where f64 floor and Nat floor matched.
- Proof discipline: core-only tactics. `split_ifs` does not exist in
  core-only Lean v4.38.0-rc2; if-based range theorems use the
  `by_cases` + `ite_eq_left`/`ite_eq_right` + `omega` pattern
  (deprecated `if_pos`/`if_neg` avoided). No `sorry`, `admit`, or
  custom axioms anywhere (scan command in section 5). No theorem was
  downgraded to examples-only in rounds 3-7; where a proof shape
  resisted (round 5 Ashtottari segment bound), the formulation was
  restructured (segment-start bound + floored-end bound + linear
  assembly) with the statement and semantics unchanged, and the
  change is documented in the LeanSpec comments and round reports.
- Build: `& "$env:USERPROFILE\.elan\bin\lake.exe" build` with working
  directory `lean/`. Last build: success, warning-free. Re-run commands
  are in section 5.

- Executable reference and differential test: `lean/LeanSpec.lean` also builds
  the `leanSpecCli` executable (same single file; `lake build` builds both the
  library and executable). Every CLI response is produced by the proved
  functions in `LeanSpec`; `parity/check_lean_executable.py` drives it over:
  228 updated varga vectors, 12 nakshatra milli vectors, 8 panchanga
  tithi/yoga/karana samples, 8 nakshatra and 8 JDN samples, 8 `balance_ymd`
  vectors, 38 dasha seed lords across all 11 formalized families, 54
  antardhasa option/position cases, 12 event-seeded dasha seed lords
  (Tithi/Karana/Yoga), 2 applicability bitmasks (Delhi stub + Chennai demo),
  and 352 direct Rust `parity_dump` varga comparisons (factors 2..144; D150
  lives in `chart_ext` not `varga_sign`).
  Latest run: **730 passed, 0 failed**.
- Exact rational balance model: `balanceYmd` replaces the f64 sidereal-year
  divmod by exact micro-day integer arithmetic (`365.256364` days =
  `365256364` micro-days, one twelfth computed as `(12*rem)/Y`) with
  half-to-even rounding. The rounding theorem bounds the error by half a day
  (`2*round*d <= 2*n+d` etc.). All eight recorded `balance_raw` triples and all
  eight JDN sample dates are kernel-checked by `decide`.

## 3. Congruence basis and verification status

Sources mirrored (every definition traces to one of these):
- Rust `crates/jyotish-core/src/varga.rs` - all varga starting-sign
  rules and final-sign formulas (`varga_sign`, all factors).
- Rust `crates/jyotish-dashas/src/lib.rs` - Vimshottari seed
  (`vimshottari_lord_id_for_nakshatra`, `DEFAULT_SEED_STAR`,
  `VIMSOTTARI_ADHIPATI_IDS`, `VIMSOTTARI_YEARS_BY_PLANET_ID`,
  `ONE_STAR_DEG`, `working_years` tribhagi scaling, balance
  `seed_period * (1 - fraction_elapsed)` in `vimshottari_rows`).
- Rust `crates/jyotish-dashas/src/graha.rs` - `moon_nak` fraction
  helper, `generated_seed_lord`/`clone_from_generated`, Yogini star
  lists and cycle (lines 824-843), Shodasottari/Dwadasottari/
  Panchottari/Sataatbika/Chathuraaseethi/Dwisatpathi/Shastihayani/
  Shattrimsa entries (lines 875-1040ff), Ashtottari segments
  (line 1162, lines 1311-1360).
- Rust `crates/jyotish-panchanga/src/lib.rs` - tithi/yoga/karana
  indexing conventions and the varga segment formulas mirrored by the
  band theorems.
- Rust `crates/jyotish-chart/src/lib.rs` - `ASHTAKA_VARGA_HOUSES`, the
  source of the per-source counts in `bavSourceCounts`.
- Python oracles in the vendored PyJHora tree
  (`jhora/horoscope/dhasa/graha/{vimsottari,ashtottari,yogini,shodasottari,dwadasottari,panchottari,chathuraaseethi_sama,shastihayani,sataatbika,dwisatpathi,shattrimsa_sama}.py`,
  `jhora/const.py` tables, `app/serializers.py` `varga_sign` for the
  round-2 varga concrete values). Rust was confirmed to mirror these
  tables and generation walks exactly; oracle replication verified
  closed forms against the Python walks for all 27 stars wherever a
  generated mapping is used.
- Recorded parity artifacts: `parity/vimshottari_vectors.json`,
  `parity/graha_dasha_vectors.json` (Rust-vs-Python parity, not Lean).

Status: VERIFIED.
- Writer-verified: every round above was built green by the writing
  agent in-session before being reported.
- Independently verified: the 153-theorem round-1..8 state was
  re-checked by an independent verifier against the Rust sources and the
  Python oracle: `lake build` green with all `#eval` outputs reproduced,
  zero `sorry`/`admit`/`native_decide`/`axiom`, and congruence spot-checks
  with zero mismatches (Dwadasottari reverse walk, Shastihayani block
  thresholds, Shattrimsa Moon-seed mapping, Ashtottari `%28` rotations
  across seven seeds, plus the Ujjain balances). Two documentation-level
  notes were raised and are recorded in section 3 (a rotation-count
  wording nuance and one endpoint-derived balance not re-derived from
  pivoted period ends); neither affects soundness.
- Independently audited current state: the 179-theorem Round 9 state was
  re-checked by a separate auditor. Build green, warning-free, counts
  match (179/131/2909), `sorry`/`admit`/`axiom`/`native_decide` all zero;
  `#print axioms` shows only standard axioms; the new Round 9 statements
  are non-vacuous. The audit confirmed the table-count transcription
  against the Rust table externally and flagged only documentation
  wording/traceability items, which are fixed in this revision. No proof
  statement was weakened.
- Latest local verification (2026-12-30, toolchain `v4.38.0-rc2`): clean
  `lake build` success, no warnings, 608 public theorems / 8 private helper
  lemmas / 361 definitions / 9 structures / 3 inductives / 291 examples; no
  `sorry`/`admit`/`axiom`/`native_decide`; `parity/check_lean_executable.py`
  reports 730 passed, 0 failed.
- This file is the verification summary of record.

## 4. Explicit NON-coverage (final list)

The following Rust/Python arithmetic classes are NOT (or not fully)
machine-checked by LeanSpec and must not be described as Lean-verified.
Items updated by Round 11 state explicitly which sub-parts are now covered:

1. JD dating and boundary placement: integer JDN conversion and civil-day
   differences are now formalized (`civilDayNumber`, `julianDayNumber`,
   `balanceYmd`), and the fractional JD part is checked against the local-JD
   sample vectors. Still NOT formalized: seed back-stepping and all
   period-end dating (`dasa_start_jd_ut`, `dasa_end_jd_ut`, true Sun-arc
   solcross searches, sunrise/sunset searches), year-duration resolution
   (true/mean/savana sidereal years), f64 ephemeris/time arithmetic, and
   time-of-day/fractional-JD conversions in f64. Round 15 adds a conditional
   bounded rational ephemeris/JD model (`RationalJd`, `BoundedEphemeris`,
   crossing-bracketing and error bounds, fixed-point dasha row arithmetic),
   but it is an abstract/bounded model, not a proof of Swiss Ephemeris
   values or true Sun-arc runtime rows.
2. Calendar balance triples: **now formalized** in exact rational
   micro-day arithmetic as `balanceYmd` (month `< 12`, day `≤ 30`, proved
   half-to-even rounding error at most half a unit, and all 8 oracle
   `balance_raw` triples proved by `decide`). This is a rational model of
   the decimal sidereal year `365.256364`, not an IEEE-754 bit-level model;
   raw f64 ulp behavior remains unmodeled.
3. Row emission and chaining at depths 2-6: nominal antardhasa option
   1..6 child orderings, depth-2 duration-row length/parent bounds, and
   `emittedRows` cycle multiplicity are now formalized (Round 11). Still
   NOT formalized: JD cursor advancement, last-child parent-end clamping at
   runtime, emitted-duration f64 rounding (`py_round` / Python
   `round_duration`), cycle-duplication interaction with individual systems
   beyond the generic `emittedRows` length theorem, tribhagi row variants,
   and actual JD-anchored rows. Round 15 adds fixed-point `dashaRows`,
   `clampJdStart`, and `childRowsWithParentEnd` contiguity/last-child
   arithmetic; Round 16 adds exact nominal row emission/cursor/clamping/cycle
   trees for depths 1-6 and all 11 DashaKind families (`NominalRow`,
   `emitNominalRows`, `vimClampedChildRows`, `DashaKind.emissionRows`).
   Actual f64/JD runtime emission, per-leaf rounding, and full chart pivot
   output remain outside.
4. Clock-time/event-seeded systems: the Tithi/Karana/Yoga seed-lord
   tables are now formalized (Round 12: `tithiSeedLord`,
   `karanaSeedLord`, `yogaSeedLord`, `eventSeedLord`), and the rational
   upper-clamp shape of `get_fraction` is modeled. Still NOT formalized:
   the f64 planet-speed clock computations that produce `start/end/birth_h`
   and the exact event fraction used to start these dashas; also
   Tara/Karana clones and Kaala/Panchasvara/Rashmi estimators remain
   outside the Lean model.
5. Applicability gating (`applicability_check` per system) **is now
   formalized** in Round 12 in the integer milli-degree model (`Applicability`
   house-owner strength cascade and nine conditional bits; Delhi and Chennai
   oracle bitmasks proved by `decide`). Raw f64 degree comparisons inside the
   Rust stronger-planet tiebreak and dynamically computed ascendant/planet
   positions remain outside the arithmetic model. `antardhasa_option`
   orderings 1..6 are formalized in Round 11 (`antardhasaPos`, injectivity,
   closed forms, nominal rows); seed fractions are verified for default
   options.
6. Generalized `seed_star` rotations: lord positions under rotation
   are machine-checked (round 8: clone-family affine forms, Ashtottari
   and Shastihayani `%28` segment rotations, with default-agreement
   theorems; Vimshottari generalized seed in round 4), and Round 14 adds
   generalized rotated Ashtottari/Shastihayani balance fractions with
   default-agreement theorems. Full runtime seed-row generation and exact
   boundary/rounding interaction remain outside.
7. f64 evaluation details: `tribhagi_never_half_integer`,
   `div_band_margin_stable`, and the exact rational rounding theorem
   `roundHalfEvenNat_spec` formalize half-integer exclusion, margin
   stability, and nearest-half-even error bounds. Round 15 adds a partial
   IEEE-754 binary64 bit-layout/classification model (§21: sign/11-bit
   exponent/52-bit fraction, exhaustive disjoint kinds, exponent/significand
   bounds, canonical zero/infinity, NaN payload condition, structural and
   small quantization lemmas). Real floating-point arithmetic, IEEE rounding
   with overflow/underflow/inexact flags, NaN propagation, f64 emitted
   durations, and hardware/Rust f64 equivalence remain unmodeled.
8. Rust refinement: the pure-integer mirrors in `crates/jyotish-core/src/exact.rs`
   and `exact_dasha.rs` are Aeneas-translated (`lean-aeneas/JyotishCore.lean`);
   verified integer helpers for civil-day/JDN, `balance_ymd`, dasha orderings,
   seed lords, nakshatra lords, and Vimshottari milliyears are wired into
   production paths (f64 boundary paths intentionally retain oracle semantics)
   and refined to LeanSpec for all 25 callable translated functions (36 public
   theorems across `Refinement*.lean`, `#print axioms` standard axioms only;
   build warning-free). Still NOT refined: the production f64 engine paths,
   ephemeris FFI, and runtime rows. Differential testing (730 Lean checks and
   32,618 exact Rust-vs-Lean checks) remains additional evidence, not a
   replacement for the refinement proofs of the integer core.
9. Actual JD-anchored dasha rows: `subPeriodCums_tiling` proves the
   exact-rational nominal tiling of the nine children. Round 15 adds the
   abstract `BoundedEphemeris` crossing model and fixed-point `dashaRows`/
   clamp/cursor arithmetic under explicit monotonicity/Lipschitz/error
   hypotheses; runtime timestamps are still produced by true Sun crossings
   and Swiss/f64 evaluation, so real rows remain covered by the parity oracle
   harnesses rather than this bounded model.
10. Varga method/override semantics: Round 15 (§19) models pure-integer
   method ranges, D2 default/effective-method precedence, D2 variants 1-6,
   D150 methods 1-8, `base_rasi`/`count_from_end_of_sign` projection, D2
   method-5 Kashinatha signs via `Applicability.houseOwner`, and method-1
   agreement with `vargaSign`. Still outside: f64 within-sign degree scaling,
   floating-point boundary quirks, degrees under D2 method 5, and JSON/API
   validation/error plumbing.
10. Varga injectivity scope: segment injectivity is proved for all
   factors `<= 12` (`D2`–`D12`, plus `D12` surjectivity). For factors
   greater than 12, injectivity is mathematically impossible (more
   segments than signs). The generic `segIdx` partition/interval
   theorems cover the equal-segment factors; D30 uses unequal
   Trimsamsa bands and is covered only by its own sign-range theorems.

## 5. Gate checklist mapping

Interpretation of "full Lean verification before publishing" with the
boundary above: the Nat-formalizable quantities listed below are
machine-checked in LeanSpec: the pāda and generic equal-segment varga
partitions, all varga sign functions (including D30's unequal bands),
the tithi/yoga/karana partitions, the seed/balance arithmetic of
Vimshottari, Ashtottari, Yogini and the eight generated/block clone
families, the generalized seed-star lord rotations, the exact-rational
nominal tiling of Vimshottari children, the Round 16 nominal row-emission/
cursor/clamping/cycle trees (depth 1-6, all 11 DashaKind families), and the
table-derived SAV total 337. Every remaining class in section 4 is covered instead by the parity
oracle test harnesses in `parity/` (Python-oracle-generated vectors
checked against Rust: `check_vimshottari.py`, `check_graha_dashas.py`,
`check_vectors.py`, `check_chart.py`, `check_ephem.py`, and the
`gen_*.py` vector generators), plus Rust unit tests in the dashas crate
(e.g. `ujjain_seed_balance_and_first_mahadasha`).

Pre-publish checklist (re-run at current HEAD):

- [x] Lean build green, warning-free:
      `lake build` (working directory `lean/`; toolchain pinned by
      `lean/lean-toolchain` to `leanprover/lean4:v4.38.0-rc2`). Builds both
      `LeanSpec` library and `leanSpecCli` executable.
- [x] Sorry scan clean (expect no matches):
      `grep -nE 'sorry|admit|native_decide|^axiom ' lean/LeanSpec.lean`.
- [x] Counts match this document (608 public theorems + 8 private helper
      lemmas / 361 definitions / 9 structures / 3 inductives / 291 examples,
      10036 lines at time of writing; update both together if LeanSpec changes):
      `grep -c '^theorem' lean/LeanSpec.lean`
      `grep -c '^def ' lean/LeanSpec.lean`
- [x] Independent re-verification reported for the round-1..8 153-theorem
      state and the Round 9 179-theorem state (see section 3); Round 10/11
      states build-verified warning-free with no `sorry`.
- [x] Parity harnesses for the section-4 classes re-run green:
      `SKIP_LEAN_BUILD=1 python3 parity/check_lean_executable.py`
      (latest: 730 passed, 0 failed) in addition to the Python-oracle
      harnesses (`check_vimshottari.py`, `check_graha_dashas.py`, etc.).
- [x] This document updated in the same change as the LeanSpec change
      (counts, scope, status, remaining non-coverage).

## 6. Modular `LeanSpecFull` Suite (all 9 pure-Jyotish domains)

Added alongside `lean/LeanSpec.lean` as incremental modules under
`lean/LeanSpecFull/`, built via `lake build LeanSpecFull leanSpecFullCli`
(warning-free, zero `sorry`/`admit`/`native_decide`/`axiom`):

| Module | Theorems | Defs | Key Formulas & Proved Invariants |
|---|---:|---:|---|
| `LeanSpecFull/Match.lean` | 26 | 31 | All 8 North Ashtakoota Kootas (half-point `Nat`, `total2 ≤ 72 = 36.0`), South Vashya/Maitri/Yoni symmetry, classical 13-pair Vedha, Mahendra/Rajju/Sthree-Dheerga |
| `LeanSpecFull/Chart.lean` | 8 | 11 | Bhava Arudhas (`A1..A12` with proved 1st/7th exception), Jaimini Rasi Drishti (irreflexive + symmetric), Argala/Virodhargala (`2nd/4th/5th/11th`), Ekadhipatya Sodhana (equal-value rules, non-increasing), Shodhya Pinda multipliers |
| `LeanSpecFull/Sphuta.lean` | 10 | 23 | All 14 sphutas mod `360000` + algebraic identities, classical day/night 8-part rotating ruler tables (correct 7-lord night start rotation), day & night Gulika part proofs |
| `LeanSpecFull/RasiDashas.lean` | 7 | 12 | Odd/even-footed Chara/Narayana durations (`0..=13`, 7-planet + Rahu/Ketu exaltation/debilitation rows), Shoola (108y), full 12-sign Mandooka order (24 seed/direction entries), Varnada |
| `LeanSpecFull/Strengths.lean` | 10 | 13 | Milli-shashtiamsa `digBala` (`≤ 60`), `pakshaBala` (`≤ 60` / Moon `≤ 120`, waning-Moon malefic branch), `uchchaBala` (`≤ 60`), Naisargika strict ordering, Shadvarga/Saptavarga/Dasavarga/Shodasavarga Vimshopaka (correct weights) |
| `LeanSpecFull/Longevity.lean` | 7 | 6 | Jaimini three-pairs (`0..=2`, symmetric), majority classifier with all-different Moon-in-Lagna/7th tiebreak, Pindayu (`sum = 127`) & Nisargayu (`sum = 120`) |
| `LeanSpecFull/Yogas.lean` | 4 | 11 | Classical natural & tithi-based benefic/malefic rules (no Lagna-as-malefic quirk), Kendra/Trikona symmetry, Pancha Mahapurusha, Gaja Kesari (kendra from Lagna/Moon + support + strength flags), Budhaditya, Chandra Mangala, Neecha-Bhanga kendra-rule core |
| `LeanSpecFull/Tajaka.lean` | 5 | 11 | Wrapped shortest-arc combustion (Moon 12° and Jupiter 11°/Venus 10° direct orbs + `0°/360°` wrap), classical natal-Lagna/completed-years Muntha, Sahams (day/night + mandatory 30° arc condition), exact-speed retrograde, Mudda duration bounds |
| `LeanSpecFull/Panchanga.lean` | 5 | 21 | 30 classical Tithi names (`Purnima ≠ Amavasya`), standard Gauri North Choghadiya day/night tables, disjoint Rahu/Yamaganda/Gulika slots, Tarabala (`1..=9`), Chandrabala (`{1,3,6,7,10,11}`), Purnimanta Adhika non-increment, core Vratha predicates |

Total new coverage: **82 public theorems, 139 definitions** (combined with
`LeanSpec.lean`: **690 public theorems, 500 definitions**).
Verified by `parity/check_lean_full.py` (**1,425 passed, 0 failed**),
`parity/check_lean_executable.py` (**730 passed, 0 failed**), and exhaustive
live Rust-vs-Lean matchmaking verification (**11,664 / 11,664** after the
classical Bhakoot `RAASI_ARRAY[10][3] = 7 → 0` correction in `jyotish-match`).
The core `LeanSpec` D2 method-2/5 Parasara Le/Cn projection, D150 method-8
movable base, symmetric-classical Applicability Rule 2/3, and combustion
orb table were also corrected in this audit (608 public theorems + 8 private
lemmas / 361 definitions / 291 examples).

Remaining non-Lean boundary: Swiss Ephemeris C FFI (`jyotish-ephem`),
hardware IEEE-754 `f64` rounding/trigonometry, and REST/MCP/JSON plumbing.
