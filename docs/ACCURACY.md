# Accuracy and parity

Version 0.1.1 - last updated 2026-12-29.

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
| Shadbala and strengths | components <= 0.02; Bhava <= 0.02; Vimshopaka exact vs live service on Delhi/Sydney and Mumbai except the documented classical stronger-varga co-lord correction (Mumbai Jupiter shad/sapta/dasa 14.8/14.0/13.0 -> 14.65/13.7/12.775); `check_strengths.py` PASS (0 exceedances) after documented dig/paksha wrap corrections |
| Vimshottari and graha dashas | lord sequences exact; true-sidereal default (`Sidereal365.256363004`); boundaries within ~0.09 h across vectors; default `dasha_start=birth` clamps starts whereas hosted emits pre-birth starts (pass `dasha_start=pre_birth` for hosted parity); other vectors <= 0.01 h |
| Rasi dashas (27 systems) | sequences exact; Varnada/Chakra starts <= 0.0083 h; Paryaaya returns its hosted integer `engine_balance_raw` (1/2/3) |
| Annual dashas | depth 1-3 sequences exact; worst start 450 s (Patyayini), others <= 30 s; `years_completed >= 1`; `depth > 3` rejected 422 |
| Panchanga | tithi/yoga/karana/nakshatra exact; 30-tithi names ending Amavasya; `karana_raw` window hours match hosted; tithi/karana windows <= 0.2 s; rise/set <= 1.8 s (exact Swiss path 0.0); `rise_set_mode` propagated to lunar month and windows |
| Sphutas and upagrahas | supplied Gulika <= 1e-6 deg; exact-Swiss tier <= 4.5e-4 deg; night births use classical true night interval (intentional PyJHora divergence) |
| Doshas and argala | dosha flags exact; argala engine-correct |
| Yogas | 283/284 message keys; catalogue 18/18 births verified (classical Rule-2/3, Gaja-Kesari, Neecha-Bhanga corrections documented below); explicit variants 3,660 cases |
| Compatibility | exhaustive 11,664 pairs verified against classical tables; intentional PyJHora corrections documented below |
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
crossing is accurate to well below `1e-9` day; bisection remains only as
a fallback for invalid derivatives or bracket-only synthetic backends.
The dasha residual difference is a convention difference: PyJHora's
service uses a nominal-year nominal-time string path in places, and the
engine's default `dasha_start=birth` clamps the initial period to birth
where hosted Python retains the theoretical pre-birth start. Passing
`dasha_start=pre_birth` reproduces hosted starts. The old `1-3 days`
caveat was a symptom of the wrong default `dasha_year`; the default is
now `Sidereal365.256363004` in both the API and hosted service.

Lunar-month/new-moon lookups use a phase-anchored safeguarded Newton
solve (with a 32-day bracket and bisection fallback) instead of the old
±2-day sample window that failed on ~9% of Delhi timestamps. Exact-boundary
conventions remain half-open (`floor(elongation/12)+1`, wrapped `%30` for
the tithi-30 -> 1 transition).

## Endpoint matrix (2026-12-12)

`parity/endpoint_matrix.json`: **24 pass, 10 documented divergences, 0 stubs,
9 extension checks, 0 failures** (43 rows; updated for the classical
matchmaking correction; the 2026-12-12 baseline was 27 pass / 7 divergences).

Highlight: `GET /search_city` now passes (`timezone_offset_hours 5.5`),
`chart/sphutas` moved from divergence to pass after the exact-Swiss tier was
adopted (max diff 0.000264 deg), and MCP advertises 49 tools (22 core
+ 27 extensions) on both transports.

## Performance after the audit fixes (Delhi, warm release build)

Measured 2026-12-29 against a local release `jyotish-api serve` with the
repository `.se1` files (compare the audit baseline in
`docs/AUDIT-FIXES.md`):

| Path | Before | After |
|---|---:|---:|
| `chart/panchanga` | 16.7 ms (894 calls) | ~3 ms |
| `chart/muhurta` | 31.6 ms (1,786 calls) | ~2 ms |
| `chart/rasi` | 1.6 ms | ~1 ms |
| `chart/strength` | 3.7 ms | ~2-3 ms |
| `chart/dasha` Vimshottari L3 Sidereal | 129.5 ms (7,069 calls) | ~65-105 ms |
| `chart/calendar` (Gregorian / lunar) | 1,181 ms | ~95-160 ms (single-process warm; under host load up to ~250 ms) |
| `chart/full` core-only | 3.7 ms | ~1-2 ms |
| `chart/full` chart-only (cached hit) | - | ~1 ms |

The main wins are the Sun-crossing jump fix, Newton new-moon/sign-entry
solvers, Samvatsara transition caching, single-pass Muhurta/panchanga
payload, `planet_longitude_and_speed` batching, strength Ctx caching,
calendar lunar-month transition caching, and depth-3 dasha row caps.
Pivoted API dasha responses intentionally stop at depth 3 (`depth>3` is
422), removing the former depth-6 exponential CPU/memory allocation.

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
14. **Night Gulika/Maandi and derived sphutas** - the engine uses the
    classical true night intervals (`sunset -> next sunrise`, or
    `previous sunset -> sunrise` for pre-dawn births). PyJHora
    `_upagraha_longitude_full` anchors the night part at sunrise/next-sunrise
    as a float-hour quirk, differing by up to ~180 deg for night births
    (Mumbai-2000 00:30: Gulika 136.399265 vs oracle 299.287175; Maandi
    147.332994 vs oracle 329.532298). Dependent sphutas (`chatur`, `deha`,
    `mrityu`, `pancha`, `tri`, ...) inherit the corrected night values.
15. **Shadbala `dig_bala` and `paksha_bala` wrap** - the engine normalizes
    the shortest 0..360 arc for both components (classical 0..60 range).
    PyJHora computes raw `abs(diff)` without wrapping, so its values can
    exceed 60 when pair positions straddle 0/360 (e.g. Sydney-2025 Moon
    dig_bala 103.84). `parity/check_strengths.py` records the exact deltas
    in `DIG_PAKSHA_WRAP_CORRECTIONS`.
16. **Tithi naming** - Amavasya (index 30) is named Amavasya. The hosted
    wrapper reuses a 15-name list `TITHI_NAMES[(idx-1)%15]` and mislabels
    index 30 as Purnima; the Rust API uses all 30 names.
17. **Polar panchanga** - absent rise/set/kaala/abhijit/karana/lunar-month
    limbs return `null` plus explicit `*_error` fields; the hosted wrapper
    returns sentinel strings such as `"06:30:00 (-2448247)"` or
    `"00:00:00"` that look like real times.
18. **Mercury/Jupiter/dispositor Rule 2 counting** - the engine counts each
    unique witness once for conjunction and rasi aspect (classical rule).
    PyJHora's three-element witness list double-counts Mercury/Jupiter when
    it is also the sign dispositor; the Rust dedupe avoids that multiplicity.
19. **Rasi `moola_rasi`/`nirayana` rows** - PyJHora's `_normalize_rows`
    raises on `" PM"` hour strings >12 and silently drops rows (15/24 and
    14/24 kept); the engine returns all rows from the raw module output.
20. **TrueChitra/TruePushya wrapper flags and Tropical frame** - PyJHora's
    hosted `_node_longitude`/`_speed` call `swe.calc_ut` without
    `FLG_TRUEPOS` (while `drik` itself uses it), causing small node/speed
    differences (vargas up to ~0.3 deg); the engine matches raw `drik`
    (`TRUEPOS`). Hosted `setup_profile` Tropical only swaps planet lists and
    never activates `drik._TROPICAL_MODE`, yielding mixed sidereal planets
    with a tropical node; the engine returns a coherent tropical chart.
21. **Purnimanta adhika-month labelling** - the calendar extension keeps the
    amanta label through an adhika month for Purnimanta display; PyJHora's
    `lunar_month_date` increments unconditionally for `lunar_day > 15` even
    during a leap month. The example calendar is an extension, not a hosted
    payload.
22. **Pradosham weekday** - both `vrathas_for_date` and `vrathas_for_day`
    tag the observance from the classical post-sunrise weekday; PyJHora's
    `pradosham_dates` samples at local midnight (previous civil weekday)
    and differs by one day.
23. **Lunar eclipse local contacts** - the engine reports true local
    contact times and maximum; PyJHora sorts valid tuples that include an
    unshifted maximum JD, mislabeling `start_local`/`maximum_local` in
    positive-timezone lunar events.
24. **Aayu `krurodaya` cancellation** - the engine compares the actual
    benefic and closest-malefic degrees. PyJHora `aayu.py` uses
    `planet_positions[sp][1][1] < planet_positions[mp][1][1]` with the Lagna
    row at index 0, indexing the wrong planet by one and occasionally
    flipping the cancellation.
25. **Prastara Ashtakavarga shape** - the engine returns the full
    `8 x 10 x 12` grid with per-planet totals; PyJHora slices the inner axis
    and returns `8 x 9 x 12`.
26. **Special-lagna continuity=false** - the engine evaluates the Sun at the
    true sunrise instant; PyJHora mixes local and UT JD in that branch
    (`sunrise[2] + tz/24`), shifting rate-family lagnas.
27. **Tajaka combustion Moon orb** - the engine includes the Moon in
    combustion checks with the classical 12 deg orb. PyJHora's loop starts at
    Moon but indexes `COMBUSTION_RANGE[p-2]`, hitting Python's negative-index
    last element (15 deg) for the Moon.
28. **Default dasha start/depth** - API/MCP default `dasha_start=birth`
    clamps starts to birth (pass `pre_birth` for hosted parity), and pivoted
    responses reject `depth>3` with 422 instead of generating discarded
    deeper rows. Default `dasha_year` is `Sidereal365.256363004`.
29. **Dasha engine_balance_raw** - tuple-valued balances serialize as JSON
    arrays (`[y,m,d]`), numeric enum returns as JSON numbers (Kaala/Aayu),
    and Paryaaya carries its hosted dhasa type (1/2/3).
30. **Exact tithi boundaries (BUG-13/38)** - the engine consistently uses
    the half-open `floor(elongation/12)+1` convention (and `%30` wrap) in
    panchanga, yoga benefic/malefic helpers, aayu and strengths. PyJHora
    `drik.tithi` uses `ceil` in the planet-speed path, so only exact
    multiples of 12 deg (for example elongation 180 deg: tithi 15 vs 16)
    differ.
31. **One-arcsecond sign-boundary nudge (BUG-33)** - the engine does not
    promote a longitude within 1/3600 deg of a sign end into the next sign;
    a body remains in its sign until the true crossing. PyJHora
    `dik.dasavarga_from_long` applies this tolerance nudge.
32. **Nakshatra boundary convention (BUG-34)** - the Rust f64 helper uses
    `lon_norm - floor(lon_norm/span)*span` matching the hosted
    `app/serializers.py` and `parity/vectors.json` (e.g. 90 deg -> pada 4);
    PyJHora's library `drik.nakshatra_pada` uses a different modulo
    expression that yields pada 3 at exact boundaries. This is an upstream
    internal inconsistency, not a Rust calculation error.
33. **Tajaka upstream TODO stubs (BUG-46)** - `get_gairi_kamboola` and
    `get_khallasara` return empty/false in both implementations because the
    Python functions are TODO stubs; `ishkavala`/`induvara` remain omitted in
    the service view to mirror the broken upstream flags.
34. **Surya Siddhanta vaara (BUG-45)** - the API computes the sunrise-based
    vedic weekday and passes it through `kali_ahargana_with_vaara`, shifting
    a pre-sunrise epoch back one day (instead of the broken Python Sunday
    wrap/+6-day and missing-place `TypeError`). Direct crate helpers without
    a place/eph retain their documented civil-day fallback.
35. **Stronger-planet / stronger-rasi Rule 2 and Rule 3 (all crates)** -
    every engine path now counts unique Mercury/Jupiter/dispositor
    witnesses with their actual occupied signs (no planet-id-as-sign
    comparison or duplicate witnesses) and applies Rule 3 exaltation
    symmetrically. PyJHora's list-duplication units bug and dead `s2 > s2`
    branch are not replicated. The corrected co-lord choice also flows into
    Varga relation owners and Vimshopaka scores (e.g. Mumbai-2000 Jupiter
    shad/sapta/dasa 14.8/14.0/13.0 -> 14.65/13.7/12.775 in the ignored
    real-ephemeris strength test); Delhi and Sydney scores are unchanged.
36. **Combustion orbs and API `combust` flag** - all engines use the
    classical Surya Siddhanta orbs (Moon 12, Mars 17, Mercury 14/12°,
    Jupiter 11°, Venus 10/8°, Saturn 15/16°); PyJHora's direct Jupiter/Venus
    entries are swapped. The public planet record's `combust` flag now uses
    these orbs with retrograde handling instead of the Tajaka Deeptamsa
    orbs.
37. **Tajaka Muntha** - the exposed annual-chart `muntha` uses the classical
    natal Lagna + completed years (`(natal + target_year - birth_year) % 12`)
    rather than PyJHora's `_get_lord_candidates` call-site quirk (annual
    Lagna + inclusive year). The internal lord-of-year candidate list retains
    the oracle call-site behaviour for hosted parity.
38. **Matchmaking classical corrections** - South varna/nadi use the actual
    VarnaArray/NadiArray tests (not the tuple-truthiness always-true bug);
    South neck-aaroga includes nakshatras 4 and 13 (`[4,13,22]`, not `[413,22]`);
    Pushya (8) is Deva only; Vedha uses the 13 classical pairs instead of the
    over-broad sum shortcut; North Bhakoot fixes girl-Aquarius/boy-Cancer to 0.
39. **North Indian Choghadiya** - both `choghadiya` and Gauri tables now use
    the standard Gauri day/night sequences (Sunday day starts Udveg, Sunday
    night starts Shubh, Monday night starts Char, etc.), not the hosted
    service's non-standard cycle/start table. Pre-sunrise current-segment
    lookup uses the previous local date's night table (not a double-decremented
    vedic weekday).
40. **Chandrabala 11th house** - transit Moon in the 11th from natal Moon is
    favourable (`{1,3,6,7,10,11}`), matching classical almanacs/LeanSpec;
    PyJHora's set omits 11.
41. **Calendar ritu, samvatsara, Vikram/Shaka boundaries** - `ritu` maps
    Mesha/Vrishabha..Kumbha/Meena pairs from Aries (not shifted one sign);
    the samvatsara cache recomputes after the Mesha crossing sunrise;
    Gujarat Vikram Samvat advances at Kartika (Oct/Nov) and Chaitra-based
    Shaka/Vikram advance at the actual Chaitra new year (no Jan/early-April
    premature rollover).
42. **API panchanga `vara`** - uses the sunrise-based Vedic weekday for the
    queried instant (consistent with the core panchanga `vaara` and
    Muhurtha), rather than the civil-date weekday.
43. **Gaja Kesari / Neecha-Bhanga rules** - Gaja Kesari requires Jupiter in
    kendra from Lagna or Moon, supported by another benefic (excluding
    Jupiter itself) and not debilitated/combust/enemy; Neecha-Bhanga Rule 1
    evaluates the dispositor's actual occupied sign (exaltation or kendra
    from Moon) and Rule 2 requires `== EXALTED` rather than treating own
    signs (strength 5) as exalted.
44. **Narayana/Chara dasha node rows** - LeanSpec models the Rahu/Ketu
    exaltation/debilitation strength rows used by the engine (Ketu in
    Scorpio as Scorpio co-lord can extend a duration to 13 years; 0-year
    debilitated cases allowed).
45. **Vimshottari explicit `depth`** - `/chart/dasha` honours the documented
    `depth` override for Vimshottari (generation, pivot and response echo),
    matching every other dasha family.
46. **Table/housekeeping typos** - Ujjain Moon row-9 value corrected to
    144.2389; Tajaka Aquarius hadda final bound corrected to 30°.
47. **Vratha Pradosham day mode and Mahalaya stop rule** - `vrathas_for_day`
    now uses the same classical post-sunrise weekday as `vrathas_for_date`
    and the API, not PyJHora's midnight-shifted weekday; Mahalaya Paksha
    also stops when the next tithi reached on the sampled day is Purnima,
    not only when the current tithi is Purnima.
48. **Brahma Muhurta pre-dawn length** - the API computes the two pre-dawn
    muhurtas from the actual preceding night (previous sunset to today's
    sunrise), rather than PyJHora's upcoming-night length (`next_sunrise -
    today_sunset`) used for the pre-dawn window.
49. **Aayu Mercury benefic/malefic tie** - when Mercury has equal benefic
    and malefic company in its sign, the engine breaks the tie using the
    closest actual graha; PyJHora's `benefics_and_malefics` includes the
    `'L'` Lagna pseudo-entry in that nearest-planet search, which can
    make Mercury malefic when Lagna is closest. The Lagna is not a graha
    for Mercury's association rule (classical correction; documented
    divergence).
50. **API rise/set/moon event day-offset suffix** - `sunrise`, `sunset`,
    `moonrise`, and `moonset` strings retain PyJHora's `drik`/`to_dms`
    ` (+N)` suffix when a lunar event falls N local calendar days after
    the queried civil date (e.g. no moonrise on the date, first rise after
    the following local midnight). The engine previously formatted clock
    time modulo 24 only, dropping the hosted suffix.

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
  and annual crates keep their fixed year model in this release. Default is
  `Sidereal365.256363004`; default `dasha_start=birth` can be switched to
  `pre_birth` for hosted/JHora starts.
- `rise_set_mode=apparent` propagates through panchanga, muhurta, lunar-month
  anchoring, tithi/karana windows, and `/api/v1/ext/panchanga/windows`.
- Night Gulika/Maandi, Shadbala dig/paksha wrap, and the other truth-side
  choices listed above explain the intentional PyJHora parity deltas (for
  night charts, use the documented divergence allowances rather than raw
  oracle equality).
- Annual/Sudarsana solar-return helpers propagate backend ephemeris errors
  instead of fabricating a guessed date; stationary fixed-Sun test stubs use
  the documented guess/sidereal-year fallback explicitly.
- Exact special-lagna rate-family clock hours use civil local hours
  (`(jd_local + 0.5) mod 1 * 24`) rather than the raw noon-based JD fraction.
- Concurrency: a single process-wide Swiss Ephemeris lock serializes C calls;
  per-request backends re-apply profile settings and FFI/WASM requests build or
  validate a matching backend, so mixed-profile concurrent requests do not
  share results. Use one ephemeris directory per process for best cache
  behavior (multiple paths are correct but reset C file caches).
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
