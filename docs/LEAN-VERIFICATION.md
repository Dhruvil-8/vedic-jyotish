# Lean Verification Summary (publishing gate evidence)

Status: VERIFIED (independent audit of the 179-theorem Round 9 state
passed, and Round 10 expansion to 212 theorems built warning-free; see section 3).
This document summarizes, with
theorem-level traceability, what the Lean spec in `lean/LeanSpec.lean`
machine-checks about the PyJHora-to-Rust port arithmetic core, what it
deliberately does not cover, and how the uncovered classes are covered
instead (parity oracle tests). It is an evidence summary for the owner
gate "full Lean verification before publishing", with the boundary of
"full" stated explicitly in section 5.

Artifact under discussion: `lean/LeanSpec.lean` (3317 lines at time of
writing; 212 theorems and 147 definitions by `grep -c '^theorem'` /
`grep -c '^def '`), built with the pinned toolchain
`leanprover/lean4:v4.36.0` (`lean/lean-toolchain`), core-only library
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
`segIdx` does not model it. D9/D10 injectivity is proved; D2-D8, D11 and
D12 injectivity are not proved, and factors above 12 cannot be injective
(more segments than signs). The `subPeriodCums_tiling` theorem is the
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
  core-only Lean v4.36.0; if-based range theorems use the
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
- This file is the verification summary of record.

## 4. Explicit NON-coverage (final list)

The following Rust/Python arithmetic is NOT machine-checked by
LeanSpec and must not be described as Lean-verified:

1. JD dating and boundary placement: seed back-stepping and all
   period-end dating (`dasa_start_jd_ut`, `dasa_end_jd_ut`, true
   Sun-arc solcross searches, sunrise/sunset searches), year-duration
   resolution (true/mean/savana sidereal years), and proleptic
   Gregorian JD/tuple conversions. f64 ephemeris/time arithmetic.
2. Calendar balance triples: `balance_ymd` from
   `panchanga_date_diff` (calendar-date diff divmod by
   `SIDEREAL_YEAR_DAYS = 365.256364`). The verified quantity is the
   fractional `balance_years` (milli/micro forms); its calendar
   rendering is not formalized.
3. Row emission and chaining at depths 2-6: JD cursor advancement,
   last-child parent-end clamping, emitted-duration rounding
   (`py_round` / Python `round_duration`), and cycle duplication
   (Yogini/Shastihayani/Shattrimsa/Dwisatpathi emission cycles,
   tribhagi row variants). Exceptions: round 4 verifies the depth-2
   nominal milli-year ratios (floored forms and per-parent sum bounds),
   and round 9 verifies the exact-rational nominal tiling of the nine
   children (`subPeriodCums_tiling`); neither verifies JD-anchored rows.
4. Clock-time/event-seeded systems: Tithi Yogini and Tithi
   Ashtottari (tithi clock fraction), Karana Chathuraaseethi Sama
   (karana clock fraction), Tara/Karana clones, and the
   Kaala/Panchasvara/Rashmi estimation systems. Their seeds are
   event/clock fractions, not Moon-longitude fractions.
5. Applicability gating (`applicability_check` per system) and
   `antardhasa_option` orderings (child starting offsets and
   directions). Seed fractions are verified for default options.
6. Generalized `seed_star` rotations: lord positions under rotation
   are machine-checked (round 8: clone-family affine forms, Ashtottari
   and Shastihayani `%28` segment rotations, with default-agreement
   theorems; Vimshottari generalized seed in round 4). What is NOT
   formalized is the rotated-frame *balance fraction* for rotated
   Ashtottari/Shastihayani segments (count-based fractions under the
   `%28` labelling quirk); default-seed balances are fully verified
   (rounds 4-5).
7. f64 evaluation details: `tribhagi_never_half_integer` and
   `div_band_margin_stable` formally verify the integer-arithmetic
   half-integer exclusion and margin stability, while all emitted f64
   duration rounding and IEEE-754 hardware semantics remain unmodeled
   (the Lean spec has no f64 model).
8. Rust refinement: there is no Aeneas/Charon translation of the Rust
   functions and no proof that the executable f64 code refines
   LeanSpec. `segIdx_band_stable` and the pāda interval theorems are
   integer-model stability statements, not f64 rounding proofs.
9. Actual JD-anchored dasha rows: `subPeriodCums_tiling` proves the
   exact-rational nominal tiling of the nine children, but the runtime
   timestamps are produced by true Sun crossings and remain covered by
   the parity oracle harnesses, not by this tiling theorem.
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
nominal tiling of Vimshottari children, and the table-derived SAV total
337. Every remaining class in section 4 is covered instead by the parity
oracle test harnesses in `parity/` (Python-oracle-generated vectors
checked against Rust: `check_vimshottari.py`, `check_graha_dashas.py`,
`check_vectors.py`, `check_chart.py`, `check_ephem.py`, and the
`gen_*.py` vector generators), plus Rust unit tests in the dashas crate
(e.g. `ujjain_seed_balance_and_first_mahadasha`).

Pre-publish checklist (re-run at current HEAD):

- [ ] Lean build green, warning-free:
      `& "$env:USERPROFILE\.elan\bin\lake.exe" build`
      (working directory `lean/`; toolchain pinned by
      `lean/lean-toolchain` to `leanprover/lean4:v4.36.0`).
- [ ] Sorry scan clean (expect no matches):
      `Select-String -Path lean\LeanSpec.lean -Pattern 'sorry|admit|axiom'`
      (or ripgrep equivalent from the repository root).
- [ ] Counts match this document (212 theorems / 147 definitions,
      3317 lines at time of writing; update both together if
      LeanSpec changes):
      `(Select-String -Path lean\LeanSpec.lean -Pattern '^theorem').Count`
      `(Select-String -Path lean\LeanSpec.lean -Pattern '^def ').Count`
- [x] Independent re-verification reported for the round-1..8 153-theorem
      state and the current 179-theorem Round 9 state (see section 3);
      both build-verified with no `sorry`.
- [ ] Parity harnesses for the section-4 classes re-run green
      (`parity/check_vimshottari.py`, `parity/check_graha_dashas.py`,
      and the chart/ephemeris checks), since those classes are
      parity-covered, not Lean-covered.
- [ ] This document updated in the same change as any LeanSpec
      change (counts, scope, status).