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

Writes annual_depth3_vectors.json next to this script.
Run: py -3.11 parity/gen_annual_depth3_vectors.py
(PYJHORA_DIR env var overrides the default oracle path.)
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", r"D:\Astrology\PyJHora-HF-Space"))

try:
    import app.service as service
    from app import serializers as S
    from jhora import const
    from jhora.panchanga import drik
    from jhora.horoscope.dhasa.annual import mudda as mudda_mod
    from jhora.horoscope.dhasa.annual import patyayini as patyayini_mod
    from jhora.horoscope.dhasa.raasi import narayana as narayana_mod
    from jhora.horoscope.dhasa import sudharsana_chakra
except ImportError as e:
    sys.exit(f"oracle import failed: {e} -- run with py -3.11 (pyswisseph installed) "
             f"and set PYJHORA_DIR to the PyJHora checkout "
             f"(default D:\\Astrology\\PyJHora-HF-Space)")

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
