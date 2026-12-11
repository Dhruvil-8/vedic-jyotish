# Horoscope Facade Audit (main.py / info.py) - coverage map

Audit-only document. No code changes. Plain ASCII text throughout.

## Method and headline findings

- Python sources: `jhora/horoscope/main.py` (1803 lines, class
  `Horoscope` at line 40, 86 def/class lines) and
  `jhora/horoscope/info.py` (2217 lines, class `Horoscope` at
  line 44; a superset copy adding GUI menu plumbing and extra
  dasha wrappers). Line numbers below refer to these files as
  read in-session.
- **The hosted service never calls the facade.** `app/service.py`
  contains no `Horoscope` facade usage at all (grep-verified);
  it calls `drik`, `charts`, `house`, `ashtakavarga`, dasha
  modules, etc. directly. `app/main.py` likewise. The facade is
  upstream GUI/library surface preserved in the vendored tree.
- Consequence for prioritization: a facade method is only P1 if
  the *calculation it wraps* is service-reachable through some
  other path (hosted API payloads) and that calculation is
  missing or unwired in Rust. Facade-only conveniences
  (bundles, menus, text formatting) are P2/P3 by construction.

Coverage classes used in the tables:

- (a) covered by a signed crate fn (named)
- (b) covered via jyotish-api service handler (endpoint named)
- (c) NOT covered structured (gap; owner named)
- (d) GUI-text only / excluded by decision (reason given)

## Table 1 - Non-dasha facade methods (main.py)

| Python method (main.py) | Inputs | Output kind | Class | Rust owner / evidence | Gap action |
|---|---|---|---|---|---|
| `_get_planet_list` :110 | - | name lists (data) | (a) | `PLANET_NAMES` (jyotish-dashas lib.rs; jyotish-api service.rs) | none |
| `_get_raasi_list` :112 | - | name lists (data) | (a) | `SIGN_CODES` (jyotish-core signs) | none |
| `_get_calendar_resource_strings` :114 | - | i18n resource dict (text) | (d) | lang files excluded per the porting inventory | none (excluded) |
| `get_calendar_information` :120 | self (dob/tob/place state) | dict of formatted strings (text) | (d) text; (a)+(b) structured limbs | jyotish-panchanga `panchanga_at` + `panchanga_extended_at` (tithi/nak/yoga/karana/raasi/sunrise/sunset/moonrise/moonset/lunar month/samvatsara/kaala windows/abhijit/durmuhurta/shubha hora); api `/api/v1/chart/panchanga` (service.rs:1454+) | P1 wiring only for gauri/north choghadiya (see P1 list) |
| `get_horoscope_chart_counter` :231 | chart_key | int index (GUI chart registry) | (d) | trivial lookup; no structured consumer | none (excluded) |
| `get_bhava_chart_information` :236 | jd, place, varga, bhava method | (bhava chart, info dict, asc house) structured-ish | (a)+(b) | jyotish-chart `chart_ext::bhava_madhya`, `bhava_spans_*`; api `/api/v1/chart/bhava-chalit` | none |
| `get_horoscope_information_for_chart` :270 | chart idx/method/varga | (info dict, charts, asc house) text-heavy | (b) text; (a) positions | api `/api/v1/chart/full`, `/rasi`, `/varga`; jyotish-ephem longitudes + jyotish-core `varga_sign` | none |
| `get_horoscope_information_for_mixed_chart` :489 | two-varga params | mixed-chart info (text) | (d) | porting inventory decision: hosted API does not expose mixed charts; no api route | none (excluded unless API parity demands; underlying `varga_sign` exists) |
| `get_horoscope_information` :642 | self state | (info, charts, asc houses) aggregate text | (d) text; (b) aggregate | api `/api/v1/chart/full` aggregates the same limbs directly | none |
| `get_special_planets_for_chart` :462 | jd, place, varga | {upagraha label: chart} text menu | **(c) P1** | no Maandi/Gulika longitude fn exists in any owned crate (api service.rs:25-26 documents the omission); Python service emits upagrahas in chart/full (service.py:240-262) | gap G1 |
| `get_special_planets_for_mixed_chart` :475 | two-varga params | text menu | (d) | mixed-chart exclusion as above | none |
| `get_varnada_lagna_for_chart` :897 | dob/tob/place, varga | {label: [12-sign strings]} structured-ish | (a)+(b) | jyotish-chart `varnada_lagna`, `varnada_lagnas`, `varnada_lagna_longitudes` (chart_ext.rs:960+); api chart/full varnada block | none |
| `get_varnada_lagna_for_mixed_chart` :907 | two-varga params | text/structured | (d) | mixed-chart exclusion | none |
| `_get_shad_bala` :918 | dob/tob/place | per-planet bala list | (a)+(b) | jyotish-strengths `shadbala` (+ components); api `/api/v1/chart/strength` | none |
| `_get_bhava_bala` :922 | dob/tob/place | transposed bala list | (a)+(b) | jyotish-strengths `bhava_bala`; api strength | none |
| `_get_other_bala` :931 | dob/tob/place | [harsha, pancha-vargeeya, dwadhasa-vargeeya] dicts | (a)+(b) | jyotish-strengths `harsha_bala`, `pancha_vargeeya_bala`, `dwadhasa_vargeeya_bala`; api strength | none |
| `_get_vimsopaka_bala` :942 | dob/tob/place | [shadvarga, saptavarga, dasavarga, shodasavarga] text dicts | **(c) P1** | no vimsopaka fn in any crate (api service.rs:1858 notes absence); Python service includes 3 of 4 in strength payload (service.py:1357-1379) | gap G2 |
| `_get_vaiseshikamsa_bala` :961 | dob/tob/place | [shadvarga..shodasavarga] text dicts | (c) P2 | count helper exists only as `pub(crate)` in jyotish-strengths helpers.rs:866; no public API, no api limb | gap G5 |
| `_get_sphuta` :990 | dob/tob/place, varga | sphuta dict (sign + DMS strings) | (a)+(b) text | jyotish-sphuta `sphutas`, `sphutas_report`; api `/api/v1/chart/sphutas` | none |
| `_get_sphuta_mixed_chart` :980 | two-varga params | text dict | (d) | mixed-chart exclusion | none |
| `_get_arudha_padhas` :1039 | dob/tob/place, varga | arudha dict | (a)+(b) | jyotish-chart `bhava_arudhas`, `graha_arudhas`, `surya_arudhas`, `chandra_arudhas` (chart_ext.rs:546+); api chart/full jaimini arudhas | none |
| `_get_arudha_padhas_mixed_chart` :1001 | two-varga params | arudha dict | (d) | mixed-chart exclusion | none |
| `_get_arudha_padhas_menu_dict` :1024 | planet_positions | GUI menu dict (text) | (d) | text presentation of the (a) arudhas above | none |
| `get_chara_karakas_for_chart` :1571 | positions/jd/place | karaka dict | (c) P2 | no public Rust fn (private ranking exists in jyotish-dashas bespoke + jyotish-strengths); **not** service-visible: hosted service emits `chara_karakas: []` itself (service.py:291-324 `_karakas_block` cannot parse engine ids; Rust api mirrors [] at service.rs:27-28,697) | gap G6 |
| `get_chara_karakas_for_mixed_chart` :1582 | two-varga params | karaka dict | (d) | mixed-chart exclusion (calc gap same as above) | covered by G6 decision |
| module fn `get_chara_karakas` :1717 | jd, place, years... | `house.chara_karakas` dict | (c) P2 | same as above (single public wrapper would close both) | gap G6 |
| `get_special_lagnas_for_chart` :1593 | jd/place, varga | {label: [12-sign strings]} menu | **(c) P1 partial** | only HL (jyotish-longevity `hora_lagna_deg`) and VaL/varnada (jyotish-chart) exist; hosted service emits HL/GL/SL/IL/BL/VL/PP/BBL + AL/UL/Karakamsa (service.py:386-413,704) - Rust api emits HL/VaL/AL/UL only (service.rs:660-700) | gap G3 |
| `get_special_lagnas_for_mixed_chart` :1607 | two-varga params | menu dict | (d) | mixed-chart exclusion | none |
| `get_sphutas_for_chart` :1621 | jd/place, varga | sphuta menu dict (text) | (d) text; (a) limbs | jyotish-sphuta `sphutas` (tri..rahu_tithi sphutas via sphuta fns); api `/sphutas` | none (menu presentation excluded) |
| `get_sphutas_for_mixed_chart` :1633 | two-varga params | text menu | (d) | mixed-chart exclusion | none |
| `get_ava_saha_yoga_info_for_chart` :1645 | jd/place, varga | {key: formatted text} | (a)+(b) structured; (d) text | jyotish-yogas `ava_saha_yoga_info`, `yogi_longitude`, `avayogi_longitude`; api `/api/v1/chart/yogas` | none |
| `get_ava_saha_yoga_for_mixed_chart` :1674 | two-varga params | text | (d) | mixed-chart exclusion | none |
| `get_sahams` :1703 | planet_positions | (menu dict, info) text | (a) calc; (b) stub | jyotish-tajaka sahams (crate exists, signed tests); api tajaka route exists but handler is 501 NotIntegrated (service.rs:16-17, rest.rs:342) | gap G4 (api wiring) |

## Table 2 - Dasha wrappers (main.py:1065-1570, thin delegations to dasha modules)

All rows: inputs `(dob, tob, place[, years])`, output flat rows
`[(lords, start_tuple, duration), ...]` (structured), except the
three bundle wrappers noted. Coverage is uniformly (a) crate fn +
(b) api `/api/v1/chart/dasha` (graha/rasi) or `/annual-dasha`.

| Wrapper(s) (main.py) | Systems | Rust owner | Class / gap |
|---|---|---|---|
| `_get_graha_dhasa_bhukthi` :1065 | bundle: vimsottari+ashtottari+yogini | individual fns in jyotish-dashas | (d) bundle convenience; limbs (a)+(b) |
| `_get_rasi_dhasa_bhukthi` :1071 | bundle of rasi systems | jyotish-rasi-dashas `rasi_dasha_rows` | (d) bundle; limbs (a)+(b) |
| `_get_annual_dhasa_bhukthi` :1089, `_get_varsha_narayana_dhasa` :1094, `_get_varsha_vimsottari_dhasa` :1103, `_get_patyatini_dhasa_bhukthi` :1112 | annual family | jyotish-annual `annual_dasha_rows` (+ `annual_dasha_rows_at_place`) | (a)+(b) `/api/v1/chart/annual-dasha` |
| graha wrappers :1133-1384 (tara, karaka, naisargika, aayu, vimsottari, kaala, chakra*, sandhya_panchaka*, rasi-bhukthi vimsottari, yoga_vimsottari, ashtottari, tithi_ashtottari, buddhi_gathi, yogini, tithi_yogini, shodasottari, dwadasottari, dwisatpathi, panchottari, satabdika, chaturaaseeti_sama, karana..., shashtisama, shattrimsa, saptharishi) | 25 systems (*chakra/sandhya are rasi-crate systems) | jyotish-dashas `graha_dasha_rows` (24+1) / jyotish-rasi-dashas `chakra`,`sandhya` | (a)+(b), except: rasi-bhukthi vimsottari variation (c) P2 gap G7; ashtakavarga variants below |
| rasi wrappers :1385-1570 (narayana, kendraadhi_rasi, sudasa, drig, nirayana, shoola, kendraadhi_karaka, chara, lagnamsaka, padhanadhamsa, mandooka, sthira, tara_lagna, brahma, varnada, yogardha, navamsa, paryaaya, trikona, kalachakra) | 20 systems | jyotish-rasi-dashas `rasi_dasha_rows` registry (26 systems incl. these + lagna-kendradi/moola-rasi/chathurvidha_utthara/raashiyanka) | (a)+(b) |

## Table 3 - info.py-only extras (superset copy; GUI-leaning)

| info.py addition | Lines | Class | Note |
|---|---|---|---|
| `_get_pinda/_nisarga/_amsa_aayu_dhasa_bhukthi` | 1066-1110 | (c) P2 gap G8 | explicit aayu-type entry points; Rust jyotish-dashas aayu is auto-type only. Not service-reachable (service uses auto). Owner: jyotish-dashas. |
| `_get_chathurvidha_*_utthara_dhasa` (lagna/kendra/trikona/dasha) | 1679-1724 (info numbering) | (a) | jyotish-rasi-dashas `chathurvidhautthara` system (single registry entry; Python splits by variant) |
| `_get_sudarsana/_sudharsana_chakra_dhasa` | 1966-1988 | (a)+(b) | jyotish-annual `sudarsana_rows`/`sudharsana_rows`; api annual-dasha |
| `_get_panchasvara_dhasa` | 1989 | (a)+(b) | jyotish-dashas panchasvara |
| `_get_raashiyanka_dhasa` | 2004 | (a) | jyotish-rasi-dashas `raashiyanka` |
| `_get_pachaka_dhasa` | 2017 | (c) P2 gap G9 | sandhya with `use_pachaka_variation=True`; no pachaka flag in jyotish-rasi-dashas (grep: no hits). Info-only; service calls sandhya defaults. Owner: jyotish-rasi-dashas. |
| `_get_rashmi_dhasa_bhukthi` | 2030 | (a)+(b) | jyotish-dashas rashmi |
| `_get_ashtaka_varga_{pinda,planet,sign}_dhasa*` | 2043-2077 | (c) P2 gap G10 (pinda/sign only) | Rust implements BAV_PLANET default only; PINDA_PLANET (weights via `sodhaya_pindas`, exists in jyotish-chart) and SAV_SIGN variants unported. Service adapter calls defaults, so not service-reachable. Owner: jyotish-dashas. |
| `get_menu_dict` + `*_from_positions` dict variants | 441-476, 1811 | (d) | GUI menu construction over covered structured limbs |

## Prioritized gaps

### P1 - service-reachable, missing or unwired (hosted API emits these today)

- **G1 Upagraha longitudes (Maandi/Gulika)** - no Rust calculation
  helper exists (api service.rs:25-26 documents the omission;
  Python emits them in chart/full, service.py:240-262). Owner:
  jyotish-panchanga (`drik.maandi_longitude`/`gulika_longitude`
  limbs, sunrise-fraction of day/night part). Effort: small.
- **G2 Vimsopaka bala** (shadvarga/saptavarga/dasavarga; Python
  service strength payload service.py:1357-1379) - no Rust fn.
  Owner: jyotish-strengths (`charts.vimsopaka_*` port; weights
  tables in const.py). Effort: medium (3 varga sets x weights).
- **G3 Special lagnas GL/SL/IL/BL/VL/PP/BBL + Karakamsa sign** in
  chart/full (service.py:386-413) - calc fns missing (only HL in
  jyotish-longevity and VaL/varnada in jyotish-chart exist);
  Karakamsa also depends on G6. Owner: jyotish-panchanga
  (`drik.*_lagna` limbs; most are solar-arc fractions of elapsed
  day, mirroring existing hora-lagna patterns). Effort: medium.
- **G4 Tajaka chart endpoint wiring** - `jyotish-tajaka::
  annual_chart_at_place` exists and is tested, but the api
  handler is a 501 stub (service.rs:16-17; rest.rs:342). Pure
  wiring in jyotish-api. Effort: small.
- **G5 Gauri + North Indian Choghadiya in panchanga payload** -
  Gauri calculation exists (`jyotish-panchanga::
  gauri_choghadiya_windows`) but api omits it
  (`omitted_limbs`, service.rs:1476; Python emits both,
  service.py:1253-1277); North Choghadiya calc exists nowhere in
  Rust (Python logic is service-local, service.py:1110-1149).
  Owner: jyotish-panchanga (north calc) + jyotish-api (wiring).
  Effort: small-medium.

### P2 - inventory/facade-only (not service-reachable today)

- **G6 Public chara-karaka structured fn** - calculation exists
  privately (jyotish-dashas bespoke, jyotish-strengths internals)
  but no public API; hosted service itself emits `[]` here, so
  no parity pressure. Owner: jyotish-chart. Effort: small.
- **G7 Rasi-bhukthi variation of Vimshottari** (`_get_rasi_
  bhukthi_vimsottari_dhasa_bhukthi`, main.py:1211) - documented
  non-port in jyotish-dashas (M4a scope). Owner: jyotish-dashas.
  Effort: medium.
- **G8 Aayu explicit-type entry points** (pinda/nisarga/amsa,
  info.py only) - auto-type exists. Owner: jyotish-dashas.
  Effort: small-medium (base longevity fns exist internally).
- **G9 Pachaka variation of Sandhya** (info.py:2017) - no flag in
  jyotish-rasi-dashas. Owner: jyotish-rasi-dashas. Effort: small.
- **G10 Ashtakavarga PINDA_PLANET / SAV_SIGN variants** -
  `sodhaya_pindas` exists in jyotish-chart; dasha-side variant
  plumbing missing. Owner: jyotish-dashas. Effort: small-medium.
- **G11 Vaiseshikamsa public API** - count helper is
  `pub(crate)` in jyotish-strengths; facade output is text menus.
  Owner: jyotish-strengths. Effort: small (promote + names).
- Tamil solar month/date structured limb: internal computation
  exists in jyotish-panchanga (lib.rs:944 area); verify api
  payload exposure before scheduling. Owner: jyotish-panchanga.

### P3 - GUI-text / excluded by decision (no action)

- All `*_for_mixed_chart` variants: hosted API exposes no mixed
  charts (porting inventory facade decision); underlying `varga_sign`
  exists if ever needed.
- Menu/text presentation layer: `get_menu_dict`, sphuta/karaka/
  special-lagna menu charts, calendar-info string formatting,
  *_from_positions dict variants, i18n resource strings
  (`lang/*`), `get_horoscope_chart_counter` GUI registry index.
- Bundle wrappers (`_get_graha/_rasi/_annual_dhasa_bhukthi`):
  GUI conveniences; every limb is individually covered.

## Counts

- main.py: 86 def/class lines (class `Horoscope` main.py:40 +
  module-level `get_chara_karakas` main.py:1717): 8 resource/
  calendar/chart-info aggregators, 2 special-planet, 2 varnada,
  5 strength, 2 sphuta, 3 arudha, 51 dasha wrappers (6 bundle/
  annual + 25 graha-family + 20 rasi-family), 2 chara-karaka
  chart, 2 special-lagna, 2 sphuta-menu, 2 ava-saha, 1 sahams,
  plus constructors/helpers.
- Coverage classes (method groups, main.py): (a) crate-covered
  structured limbs: calendar limbs, bhava spans, varnada,
  strengths (3 of 5 groups), sphuta, arudha, all dasha wrappers,
  ava-saha, sahams calc; (b) api-covered: chart/full/rasi/varga/
  bhava-chalit/dasha/annual-dasha/panchanga/strength/sphutas/
  yogas endpoints (tajaka/eclipse routed but stubbed-or-stale in
  capabilities text); (c) gaps: G1-G11 above (5 P1, 6 P2
  items); (d) GUI/excluded: mixed-chart variants (9),
  resource/i18n (3), menu/text aggregators (calendar text,
  horoscope-info text, sphuta/karaka/special menu dicts,
  bundle wrappers).
- info.py extras beyond main.py: 3 aayu split wrappers,
  4 chathurvidha variants, sudarsana x2 spellings, panchasvara,
  raashiyanka, pachaka, rashmi, 3 ashtakavarga-variant wrappers,
  menu/positions-dict helpers - all mapped in Table 3.
