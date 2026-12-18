# Accuracy and parity

Version 0.1.0 - last updated 2026-12-18.

This document records how the Rust engine was verified against PyJHora and
the Swiss Ephemeris oracle, the measured parity, the intentional deviations,
and the commands to reproduce the checks. It complements
[`API.md`](API.md) (contract) and [`LEAN-VERIFICATION.md`](LEAN-VERIFICATION.md)
(arithmetic proofs).

## Verification method

1. **Golden vectors.** Python oracle scripts generate expected values from the
   vendored PyJHora tree; Rust outputs are compared field by field.
2. **Independent oracle.** pyswisseph 2.10.03 is queried directly (positions,
   houses, rise/set, eclipses, ayanamsa) with the same flags as the service.
3. **Desktop spot checks.** Representative charts were compared against the
   Jagannatha Hora GUI (planets and Lagna).
4. **Endpoint matrix.** `parity/check_all_endpoints.py` drives the Rust server
   and the hosted PyJHora service with identical payloads and classifies every
   row as pass, documented divergence, stub, extension, or failure.

## Chart calculation parity

| Area | Measured result |
|---|---|
| Planet longitudes | <= 6e-6 deg vs pyswisseph with `.se1` files |
| Lunar nodes (mean/true) | exact; 0.000000 deg at 6 dp |
| Ascendant | Lahiri `352.827653` (identical to hosted at Ujjain); Raman identical; apparent helper <= 0.0005 deg |
| Houses | `swe_houses_ex` 0.000000 deg at 6 dp (Placidus and Koch verified) |
| Divisional charts D2-D60 + D81/D108/D144/D150 | standard 19 factors plus the four extra factors (23 total) verified field-by-field against official PyJHora `charts.py` methods/defaults, including D2 (Uma Shambhu default and method-aware overrides) |
| Arudhas, varnada, special lagnas | D1 arudhas 12/12 exact; V1-V12 exact; extended lagnas sign-exact (rate-amplified sunrise family <= 0.05 deg) |
| Ashtakavarga | BAV/SAV exact; SAV total 337 on the Ujjain sample; reverse/consolidate/Rules A-F: 40/40 checksums exact |
| Shadbala and strengths | components <= 0.02; Bhava <= 0.02; Vimshopaka 0.000000 vs the live service |
| Vimshottari and graha dashas | lord sequences exact; Ujjain starts differ ~25-26 min vs the Python service (0.42-0.44 h); hosted Rust date-only dates differ 1-3 days (nominal-year arithmetic + birth clipping); other vectors <= 0.01 h |
| Rasi dashas (27 systems) | sequences exact; Varnada/Chakra starts <= 0.0083 h |
| Annual dashas | depth 1-3 sequences exact; worst start 450 s (Patyayini), others <= 30 s |
| Panchanga | tithi/yoga/karana/nakshatra exact; tithi/karana windows <= 0.2 s; rise/set <= 1.8 s (exact Swiss path 0.0) |
| Sphutas and upagrahas | supplied Gulika <= 1e-6 deg; exact-Swiss tier <= 4.5e-4 deg |
| Doshas and argala | dosha flags exact; argala engine-correct |
| Yogas | 283/284 message keys; catalogue 18/18 births exact; explicit variants 3,660/3,660 cases |
| Compatibility | exhaustive 11,664 pairs byte-identical to the oracle |
| Tajaka | pravesh 0.0 s vs solcross truth; lagna <= 0.00024 deg; sahams <= 0.00046 deg |
| Eclipses | contacts ~1e-9 day; local solar visibility correct |
| Vratha, Pancha Pakshi, Surya Siddhanta, Khanda | festival and 17-name sets exact; boundaries <= 0.016 min; Siddhanta values exact |

Representative API values: Ujjain `chart/full` ascendant `352.827653`, Moon
`306.782481`, SAV `337`; North compatibility `24.5/36` exact.

The reference chart is Ujjain (Photon coordinates `23.1885131`,
`75.7716562`, IST +5:30). Historical PyJHora parity fixtures retain their
original Delhi-1990 vectors; those are frozen oracle data used for
regression, not the project reference.

Solar-crossing boundaries (Vimshottari/graha dashas, annual and Tajaka
charts, the true-sidereal year) are solved with a mean-motion seed plus a
safeguarded Newton iteration using the exact solar speed. The converged
crossing is accurate to well below `1e-9` day; the former `1e-7` day
bisection remains only as a fallback for invalid derivatives. The dasha
row's residual difference is a convention/algorithm difference: the
Python service uses a nominal year for sub-period boundaries, and the
hosted Rust service additionally clips starts to birth and emits dates
only. It is not solver error.

## Endpoint matrix (2026-12-12)

`parity/endpoint_matrix.json`: **27 pass, 7 documented divergences, 0 stubs,
9 extension checks, 0 failures** (43 rows).

Highlight: `GET /search_city` now passes (`timezone_offset_hours 5.5`),
`chart/sphutas` moved from divergence to pass after the exact-Swiss tier was
adopted (max diff 0.000264 deg), and MCP advertises 49 tools (22 core
+ 27 extensions) on both transports.

## Documented divergences (truth-side choices, not defects)

1. **Argala** - the hosted tokenizer drops planets that share a sign; the
   engine returns all names (a bug-compatible projection exists).
2. **Yogas** - the hosted service returns a text block; the engine returns
   structured Ava-Saha fields plus the classical catalogue.
3. **Tajaka sahams** - the hosted service returns an empty object (upstream
   wrapper bug); the engine returns 36 direct values.
4. **Lunar eclipse maximum** - the hosted service reports null; the engine
   returns the true peak.
5. **Eclipse magnitude** - the hosted service reports null; the engine
   publishes IMCCE/NASA values for solar-local events and umbral/penumbral
   values for lunar events.
6. **Samples** - the hosted deployment serves an empty samples directory; the
   engine ships four sample payloads.
7. **Bhrigu Bindu under a Mean profile** - the hosted `drik` path always uses
   the true-node body; the engine follows the configured node mode.
8. **Samvatsara and Mesha pravesh** - the engine uses the intended algorithm
   and the exact solar crossing where the hosted code raises or is
   phase-dependent near the boundary.
9. **D11 Rudramsa method 5** - the engine implements the documented Somanatha
   Parivritti Alternate. PyJHora's `D11_CHART_METHOD` aliases values 4 and 5,
   so an explicit `chart_method=5` raises and falls back to method 1.
10. **D30 Trimsamsa boundaries** - the engine uses half-open classical bands
    `[lo, hi)` matching PyJHora's `_d30_ruler_index`. PyJHora
    `trimsamsa_chart` uses inclusive `<=` first-match bounds, so only exact
    boundary degrees (5/10/18/25 odd, 5/12/20/25 even) differ.
11. **Bhava shifted signs at low ascendant degree** - the engine keeps the
    Lagna sign fixed for the old `bhava_chart_houses`-style shift, matching
    the geometry of `_bhaava_madhya_new`/`bhava_chart`. PyJHora assigns `L`
    to `asc_house - 1` when the ascendant degree is below 15°, offsetting
    every relative house in `bhava_houses` by one.
12. **Ayana bala declinations** - the engine wraps sidereal + ayanamsa modulo
    360° before the north/south sign class and bhujamsa. PyJHora's
    `declination_of_planets` compares the unnormalised sum against
    `[0, 180)`, flipping the declination sign when the sum crosses 360°
    (for example Mumbai-2000 Mars); the strengths parity checker applies the
    documented correction delta to the affected raw oracle rows.
13. **Drik divisional helper for dvf > 1** - the engine's varga sign/degree
    calculations follow the per-factor PyJHora `charts.py` rules and scale
    the degree inside the amsa. PyJHora `drik.dasavarga_from_long` /
    `dhasavarga` with `divisional_chart_factor > 1` is cyclic-only and leaves
    the degree unscaled; `charts.divisional_chart` already avoids it by
    computing dvf > 1 charts in `charts.py`.

## Caveats

- Some vector comparisons use JDs rounded to 6 dp, which explains ~2e-4 deg
  ascendant deltas. This is input precision, not formula error.
- Panchanga/sunrise/sunset default to PyJHora Hindu-rising flags using exact
  Swiss `swe_rise_trans` (frame-invariant across ayanamsa modes); the
  `rise_set_mode=apparent` option exposes the civil upper-limb convention.
- Charts use whole-sign houses; all PyJHora bhava methods are exposed through
  the bhava-span extension endpoint.
- `dasha_year` applies to Vimshottari and graha dashas (Savana360 uses the
  dynamic sunrise-to-sunrise savana year for duration denominators); the rasi
  and annual crates keep their fixed year model in this release.
- Lean covers the discrete seed and varga arithmetic. JD dating and period
  emission are covered by oracle parity tests instead (see
  `LEAN-VERIFICATION.md`).

## Reproducing the checks

```bash
cargo test --workspace

# full endpoint matrix (Rust server vs hosted PyJHora)
py -3.11 parity/check_all_endpoints.py

# module-level parity
py -3.11 parity/check_tajaka_api.py
py -3.11 parity/check_special_lagnas.py
py -3.11 parity/check_chart_remainder.py

# Lean arithmetic proofs
cd lean && lake build
```

Environment for the Python harnesses: `PYJHORA_DIR` (oracle checkout) and
`JHORA_EPHE_DIR` (Swiss `.se1` directory). The Rust test suite reads
`JHORA_EPHE_DIR` for the ignored real-ephemeris tests.
