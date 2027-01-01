"""Generate depth-3 annual dasha parity vectors from the PyJHora oracle.

Why not app.service.annual_dasha / sudarsana_dasha directly: the service
layer caps depth at 2 -- annual_dasha hard-codes dhasa_level_index=2
(mudda, patyayini via module default, varsha narayana via module
default, varsha vimsottari via module default) and sudarsana_dasha
calls sudharsana_chakra.get_dhasa_bhukthi at its ANTARA default.
The requested depth argument of the hosted dasha API therefore never
reaches the annual engines through the service.

The underlying engine modules all accept depth 1..=6, so this script
calls them DIRECTLY at dhasa_level_index=3, mirroring exactly the
argument conventions service.annual_dasha / sudarsana_dasha use
(app/service.py:1541ff / :1593ff in the HF checkout):

  mudda:             mudda_dhasa_bhukthi(jd_local, place, yc, 3)
  varsha_vimsottari: varsha_vimsottari_dhasa_bhukthi(jd_local, place,
                                                     years=yc, level=3)
                     (same engine as mudda; recorded separately)
  patyayini:         jd_years = drik.next_solar_date(jd_local, place,
                                                     yc, 1, 1)
                     patyayini.get_dhasa_bhukthi(jd_years, place, 3)
  varsha_narayana:   narayana.varsha_narayana_dhasa_bhukthi(
                         dob, tob, place, years=yc+1, level=3)
  sudarsana:         sudharsana_chakra.get_dhasa_bhukthi(jd_local,
                         place, dhasa_level_index=3)   # defaults else

Rows are normalised with service._normalize_rows (the same adapter
the depth-2 vectors use) into flat {lords_path, start, duration}
rows, which is exactly the shape the Rust jyotish-annual crate
returns. "duration" is the engine's raw third element, whose unit
differs per system and is recorded per system below; for patyayini
and sudarsana it is years, for mudda[varsha_vimsottari] it is DAYS,
for varsha_narayana it is varsha units (360 units = one resolved
year). engine_year_duration_days records the resolved
drik.dhasa_year_duration where the generator can observe it
(mudda/patyayini via drik.dhasa_year_duration at the same JD the
engine uses; varsha_narayana at the birth JD; sudarsana is null --
its year basis is const.tropical_year, recorded in the system note).

Samples (years_completed matching annual_vectors.json):
  Delhi-1990: 33, Mumbai-2000: 10

Writes annual_depth3_vectors.json and the classical Rule-2 correction overlay
annual_depth3_classical_corrections.json next to this script.  The raw
oracle vectors stay raw; the correction overlay records Varsha Narayana
lord-path blocks changed by the classical unique-witness / actual-dispositor
Rule 2 documented in docs/ACCURACY.md item 35.
Run: py -3.11 parity/gen_annual_depth3_vectors.py
(PYJHORA_DIR env var overrides the default oracle path.)
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

try:
    import app.service as service
    from app import serializers as S
    from jhora import const, utils
    from jhora.panchanga import drik
    from jhora.horoscope.dhasa.annual import mudda as mudda_mod
    from jhora.horoscope.dhasa.annual import patyayini as patyayini_mod
    from jhora.horoscope.dhasa.raasi import narayana as narayana_mod
    from jhora.horoscope.dhasa import sudharsana_chakra
    from jhora.horoscope.chart import house
except ImportError as e:
    sys.exit(f"oracle import failed: {e} -- run with py -3.11 (pyswisseph installed) "
             f"and set PYJHORA_DIR to the PyJHora checkout "
             f"(default PyJHora-HF-Space)")

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign",
           "dasha_year": "Sidereal365.256363004"}

SAMPLES = [
    ("Delhi-1990", {
        "date": "01/01/1990", "time": "12:34:00",
        "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
        "city": "Delhi",
    }, 33),
    ("Mumbai-2000", {
        "date": "29/02/2000", "time": "23:59:00",
        "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5,
        "city": "Mumbai",
    }, 10),
]

DEPTH = 3


def r6(x):
    return round(float(x), 6)


def flat_rows(norm):
    """service._normalize_rows output [(lords_tuple, start_tuple, dur)]
    -> JSON rows with ISO starts."""
    out = []
    for lords, start, dur in norm:
        out.append({
            "lords_path": [str(x) for x in lords],
            "start": S.tuple_to_iso_date(start),
            "duration_raw_engine": (r6(dur) if dur is not None else None),
        })
    return out


def annual_entry(birth, system, yc):
    """Mirror service.annual_dasha argument conventions at depth 3."""
    ctx_profile = service.setup_profile(PROFILE)
    dob, tob, place, jd_local, jd_utc, tz = service._birth_context(birth)
    notes = {}
    if system == "mudda":
        rows = mudda_mod.mudda_dhasa_bhukthi(
            jd_local, place, yc, dhasa_level_index=DEPTH)
        kind = "planet"
        notes["engine_year_duration_days"] = r6(
            drik.dhasa_year_duration(jd=jd_local, place=place))
        notes["duration_unit"] = "days (engine third element); divide by engine_year_duration_days for years"
    elif system == "varsha_vimsottari":
        rows = mudda_mod.varsha_vimsottari_dhasa_bhukthi(
            jd_local, place, years=yc, dhasa_level_index=DEPTH)
        kind = "planet"
        notes["engine_year_duration_days"] = r6(
            drik.dhasa_year_duration(jd=jd_local, place=place))
        notes["duration_unit"] = "days (same engine as mudda)"
    elif system == "patyayini":
        jd_years = drik.next_solar_date(jd_local, place, yc, 1, 1)
        res = patyayini_mod.get_dhasa_bhukthi(
            jd_years, place, dhasa_level_index=DEPTH)
        rows = (res[2] if isinstance(res, (list, tuple)) and len(res) >= 3
                and isinstance(res[2], list) else res)
        kind = "planet"
        notes["engine_year_duration_days"] = r6(
            drik.dhasa_year_duration(jd=jd_years, place=place))
        notes["epoch_local"] = S.tuple_to_iso_date(
            service.utils.jd_to_gregorian(jd_years))
        notes["duration_unit"] = "years"
    elif system == "varsha_narayana":
        rows = narayana_mod.varsha_narayana_dhasa_bhukthi(
            dob, tob, place, years=yc + 1, dhasa_level_index=DEPTH)
        kind = "sign"
        notes["engine_year_duration_days"] = r6(
            drik.dhasa_year_duration(jd=jd_local, place=place))
        notes["duration_unit"] = "varsha units (360 units = engine_year_duration_days); divide by 360 for years"
    else:
        raise ValueError(system)
    norm = service._normalize_rows(rows, kind, place)
    return {"rows": flat_rows(norm), **notes}


def sudarsana_entry(birth):
    service.setup_profile(PROFILE)
    dob, tob, place, jd_local, jd_utc, tz = service._birth_context(birth)
    res = sudharsana_chakra.get_dhasa_bhukthi(
        jd_local, place, dhasa_level_index=DEPTH)
    rows = []
    for path, start, dur in res:
        rows.append({
            "triples": [[int(x) for x in t] for t in path],
            "start": S.tuple_to_iso_date(start),
            "duration_raw_engine": r6(dur),
        })
    return {
        "rows": rows,
        "count": len(rows),
        "engine_year_duration_days": None,
        "duration_unit": "years (1/144 at depth 3); year basis const.tropical_year",
        "tropical_year_days": r6(const.tropical_year),
    }



# ---------------------------------------------------------------------------
# Classical Rule-2 corrections (docs/ACCURACY.md item 35)
# ---------------------------------------------------------------------------
# PyJHora's house.stronger_rasi counts [p_to_h[Mercury], p_to_h[Jupiter], lord]
# against the sign index (mixing the dispositor's planet id into sign values and
# double-counting when Mercury/Jupiter is the dispositor), and its
# house._stronger_planet_new has the same Rule-2 mix plus a dead Rule-3 branch
# (`s2 > s2`).  The corrected pass below implements the Rust engine's classical
# rules solely to derive the correction overlay written next to the raw vectors.

_ORIG_STRONGER_RASI = house.stronger_rasi
_ORIG_STRONGER_PLANET_NEW = house._stronger_planet_new


def _classical_rule2_count(house_to_planet_dict, sign, lord):
    """Unique Mercury/Jupiter/dispositor witnesses in or aspecting `sign`."""
    p_to_h = utils.get_planet_to_house_dict_from_chart(house_to_planet_dict)
    aspects = set(house.aspected_planets_of_the_raasi(house_to_planet_dict, sign))
    witnesses = []
    for w in (const.MERCURY_ID, const.JUPITER_ID, lord):
        if w not in witnesses:
            witnesses.append(w)
    n = 0
    for w in witnesses:
        if p_to_h.get(w) == sign:
            n += 1
        if w in aspects:
            n += 1
    return n


def _classical_stronger_rasi(house_to_planet_dict, rasi1, rasi2):
    p_to_h = utils.get_planet_to_house_dict_from_chart(house_to_planet_dict)
    c1 = sum(1 for k, v in p_to_h.items() if k != const._ascendant_symbol and v == rasi1)
    c2 = sum(1 for k, v in p_to_h.items() if k != const._ascendant_symbol and v == rasi2)
    if c1 > c2:
        return rasi1
    if c2 > c1:
        return rasi2
    lord1 = const.house_owners[rasi1]
    lord2 = const.house_owners[rasi2]
    n1 = _classical_rule2_count(house_to_planet_dict, rasi1, lord1)
    n2 = _classical_rule2_count(house_to_planet_dict, rasi2, lord2)
    if n1 > n2:
        return rasi1
    if n2 > n1:
        return rasi2
    e1 = sum(
        const.house_strengths_of_planets[int(p)][rasi1] == const._EXALTED_UCCHAM
        for p in p_to_h
        if p != const._ascendant_symbol and p_to_h[p] == rasi1
    )
    e2 = sum(
        const.house_strengths_of_planets[int(p)][rasi2] == const._EXALTED_UCCHAM
        for p in p_to_h
        if p != const._ascendant_symbol and p_to_h[p] == rasi2
    )
    if e1 > 0 and e2 == 0:
        return rasi1
    if e2 > 0 and e1 == 0:
        return rasi2
    o1 = (rasi1 in const.odd_signs and p_to_h[lord1] in const.even_signs) or (
        rasi1 in const.even_signs and p_to_h[lord1] in const.odd_signs
    )
    o2 = (rasi2 in const.odd_signs and p_to_h[lord2] in const.even_signs) or (
        rasi2 in const.even_signs and p_to_h[lord2] in const.odd_signs
    )
    if o1 and not o2:
        return rasi1
    if o2 and not o1:
        return rasi2

    def _mod_rank(sign_idx):
        if sign_idx in const.dual_signs:
            return 3
        if sign_idx in const.fixed_signs:
            return 2
        return 1

    m1, m2 = _mod_rank(rasi1), _mod_rank(rasi2)
    if m1 > m2:
        return rasi1
    if m2 > m1:
        return rasi2
    return None


def _classical_stronger_planet_new(house_to_planet_dict, planet1=None, planet2=None):
    if planet1 is None:
        planet1 = const.SATURN_ID
    if planet2 is None:
        planet2 = const.RAHU_ID
    if planet1 == planet2:
        return planet1
    p_to_h = utils.get_planet_to_house_dict_from_chart(house_to_planet_dict)
    rahu_or_ketu = [const.RAHU_ID, const.KETU_ID]
    h1 = p_to_h[planet1]
    h2 = p_to_h[planet2]
    if planet1 in rahu_or_ketu:
        lord_house = const.houses_of_rahu_kethu[planet1]
    elif planet2 in rahu_or_ketu:
        lord_house = const.houses_of_rahu_kethu[planet2]
    else:
        lord_house = None
    if lord_house is not None:
        if h1 == lord_house and h2 != lord_house:
            return planet2
        if h2 == lord_house and h1 != lord_house:
            return planet1
    c1 = sum(1 for v in p_to_h.values() if v == h1) - 1
    c2 = sum(1 for v in p_to_h.values() if v == h2) - 1
    if c1 > c2:
        return planet1
    if c2 > c1:
        return planet2
    n1 = _classical_rule2_count(house_to_planet_dict, h1, const.house_owners[h1])
    n2 = _classical_rule2_count(house_to_planet_dict, h2, const.house_owners[h2])
    if n1 > n2:
        return planet1
    if n2 > n1:
        return planet2
    s1 = const.house_strengths_of_planets[planet1][h1]
    s2 = const.house_strengths_of_planets[planet2][h2]
    if s1 == const._EXALTED_UCCHAM and s1 > s2:
        return planet1
    if s2 == const._EXALTED_UCCHAM and s2 > s1:
        return planet2

    def _mod_rank(sign_idx):
        if sign_idx in const.dual_signs:
            return 3
        if sign_idx in const.fixed_signs:
            return 2
        return 1

    m1, m2 = _mod_rank(h1), _mod_rank(h2)
    if m1 > m2:
        return planet1
    if m2 > m1:
        return planet2
    return None


def classical_rule2_corrections(systems_out_all):
    """Re-run Varsha Narayana with classical Rule 2 and build block overlay."""
    corrections = {}
    total_blocks = total_rows = 0
    house.stronger_rasi = _classical_stronger_rasi
    house._stronger_planet_new = _classical_stronger_planet_new
    try:
        for sample in systems_out_all:
            label = sample["label"]
            raw_rows = sample["systems"]["varsha_narayana"].get("rows", [])
            if not raw_rows:
                continue
            with service.COMPUTE_LOCK:
                with contextlib.redirect_stdout(io.StringIO()):
                    corrected = annual_entry(sample["birth"], "varsha_narayana",
                                             sample["years_completed"])
            corrected_rows = corrected.get("rows", [])
            if len(corrected_rows) != len(raw_rows):
                raise RuntimeError(
                    f"{label}/varsha_narayana corrected row count "
                    f"{len(corrected_rows)} != raw {len(raw_rows)}"
                )
            blocks = {}
            for b in range(len(raw_rows) // 12):
                raw_paths = [r["lords_path"] for r in raw_rows[b * 12:(b + 1) * 12]]
                corr_paths = [r["lords_path"] for r in corrected_rows[b * 12:(b + 1) * 12]]
                if raw_paths != corr_paths:
                    blocks[str(b)] = [",".join(p) for p in corr_paths]
            if blocks:
                corrections.setdefault(label, {})["varsha_narayana"] = blocks
                total_blocks += len(blocks)
                total_rows += len(blocks) * 12
    finally:
        house.stronger_rasi = _ORIG_STRONGER_RASI
        house._stronger_planet_new = _ORIG_STRONGER_PLANET_NEW
    return {
        "description": (
            "Classical Rule-2 corrections (docs/ACCURACY.md item 35) applied to "
            "annual_depth3_vectors.json varsha_narayana lord paths: unique "
            "Mercury/Jupiter/dispositor witnesses using their actual occupied signs. "
            "Vectors remain the raw PyJHora oracle snapshot; starts/durations are unchanged. "
            "Block k covers 12-row block [k*12, k*12+12) in row order."
        ),
        "source": (
            "gen_annual_depth3_vectors.py classical Rule-2 monkeypatch pass "
            "(raw oracle vectors retained)"
        ),
        "total_blocks": total_blocks,
        "total_rows": total_rows,
        "corrections": corrections,
    }


def main():
    systems_out_all = []
    errors = []
    with service.COMPUTE_LOCK:
        with contextlib.redirect_stdout(io.StringIO()):
            service.setup_profile(PROFILE)
        for label, birth, yc in SAMPLES:
            systems = {}
            for system in ("mudda", "patyayini", "varsha_narayana",
                           "varsha_vimsottari"):
                try:
                    with contextlib.redirect_stdout(io.StringIO()):
                        systems[system] = annual_entry(birth, system, yc)
                except Exception as e:
                    msg = f"{type(e).__name__}: {e}"
                    errors.append(f"{label}/{system}: {msg}")
                    systems[system] = {"error": msg, "rows": []}
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    sud = sudarsana_entry(birth)
            except Exception as e:
                msg = f"{type(e).__name__}: {e}"
                errors.append(f"{label}/sudarsana: {msg}")
                sud = {"error": msg, "rows": [], "count": 0}
            systems_out_all.append({
                "label": label,
                "birth": dict(birth),
                "years_completed": yc,
                "systems": systems,
                "sudarsana": sud,
            })

    payload = {
        "generated_by": "gen_annual_depth3_vectors.py",
        "oracle": ("PyJHora engine modules called DIRECTLY at depth 3 "
                   "(service.annual_dasha/sudarsana_dasha cap depth at 2); "
                   "argument conventions mirror app/service.py annual paths; "
                   "Lahiri/Mean/WholeSign"),
        "depth": DEPTH,
        "service_cap_note": ("service.annual_dasha hard-codes depth 2 and "
                             "service.sudarsana_dasha uses the engine ANTARA "
                             "default; the hosted API depth argument does not "
                             "reach these systems. Depth-3 rows here come from "
                             "the engine modules' own dhasa_level_index=3."),
        "profile": dict(PROFILE),
        "samples": systems_out_all,
    }
    out_path = Path(__file__).resolve().parent / "annual_depth3_vectors.json"
    # Compact separators: the full 15552-row Sudarsana + 3456-row
    # Varsha Narayana records are ~5 MB compact vs ~16 MB indented.
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, separators=(",", ":"))
        fh.write("\n")
    print(f"wrote: {out_path} ({len(json.dumps(payload).encode())} bytes)")
    corr_path = Path(__file__).resolve().parent / "annual_depth3_classical_corrections.json"
    corr_payload = classical_rule2_corrections(systems_out_all)
    with open(corr_path, "w", encoding="utf-8") as fh:
        json.dump(corr_payload, fh, indent=2)
        fh.write("\n")
    print(f"wrote: {corr_path} ({corr_payload['total_blocks']} blocks, "
          f"{corr_payload['total_rows']} rows corrected)")
    for s in systems_out_all:
        for name, entry in s["systems"].items():
            if "error" in entry:
                print(f"{s['label']} {name}: ERROR {entry['error']}")
            else:
                rows = entry["rows"]
                print(f"{s['label']} {name}: n={len(rows)} first={rows[0] if rows else None}")
        sud = s["sudarsana"]
        if "error" in sud:
            print(f"{s['label']} sudarsana: ERROR {sud['error']}")
        else:
            print(f"{s['label']} sudarsana: n={sud['count']} first={sud['rows'][0] if sud['rows'] else None}")
    print(f"errors total: {len(errors)}")
    for e in errors:
        print(f"  ERROR {e}")


if __name__ == "__main__":
    main()
