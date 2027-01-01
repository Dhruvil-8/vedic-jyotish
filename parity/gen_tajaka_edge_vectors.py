#!/usr/bin/env python3
"""Generate pravesh edge-case oracle/truth vectors.

For each edge birth x years subset, records:
  - birth inputs (dob/tob/lat/lon/tz) and birth JDs (local/UT)
  - oracle pravesh: direct tajaka.annual_chart(...) result converted
    back to a local JD (or the raised error string)
  - truth pravesh: independent swe.solcross_ut(natal_sun, seed,
    SWIEPH|SIDEREAL|TRUEPOS) crossing JD (UT and local)

The Rust side is exercised by parity/check_tajaka_edges.py via
crates/jyotish-tajaka/examples/parity_pravesh_edge.rs.

Known oracle defect reproduced by these vectors (see crate docs):
drik.__next_solar_jd's Lagrange interpolation over solar longitudes
wrapping 360deg->0deg returns pravesh instants up to ~52h from the
true crossing for births with natal Sun in roughly the first 0.8deg
after 0deg (phase-dependent). Polar latitudes raise
sweph.houses_ex errors in the oracle.

Run with:  py -3.11 parity/gen_tajaka_edge_vectors.py
Env:       PYJHORA_DIR (default PyJHora-HF-Space)
"""
import json
import os
import sys

PYJHORA_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, PYJHORA_DIR)

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_JSON = os.path.join(REPO, "parity", "tajaka_edge_vectors.json")

DELHI = ("Delhi", 28.6139, 77.209, 5.5)
# (label, (y,m,d), (h,mi,s), place(city,lat,lon,tz), years)
CASES = [
    ("mesha0413_0600", (1990, 4, 13), (6, 0, 0), DELHI, 2),
    ("mesha0414_0600", (1990, 4, 14), (6, 0, 0), DELHI, 2),
    ("mesha0414_0600", (1990, 4, 14), (6, 0, 0), DELHI, 5),
    ("mesha0414_1200", (1990, 4, 14), (12, 0, 0), DELHI, 2),
    ("mesha0414_1200", (1990, 4, 14), (12, 0, 0), DELHI, 37),
    ("mesha0414_1800", (1990, 4, 14), (18, 0, 0), DELHI, 2),
    ("mesha0414_2330", (1990, 4, 14), (23, 30, 0), DELHI, 2),
    ("mesha0415_1200", (1990, 4, 15), (12, 0, 0), DELHI, 2),
    ("mesha0415_1800", (1990, 4, 15), (18, 0, 0), DELHI, 5),
    ("dec31_2359", (2000, 12, 31), (23, 59, 0), DELHI, 2),
    ("dec31_2359", (2000, 12, 31), (23, 59, 0), DELHI, 5),
    ("feb29_1234", (2000, 2, 29), (12, 34, 0), DELHI, 2),
    ("feb29_1234", (2000, 2, 29), (12, 34, 0), DELHI, 5),
    ("feb29_mumbai", (2000, 2, 29), (23, 59, 0), ("Mumbai", 19.076, 72.8777, 5.5), 2),
    ("aphelion_0704", (1990, 7, 4), (12, 0, 0), DELHI, 2),
    ("aphelion_0704", (1990, 7, 4), (12, 0, 0), DELHI, 37),
    ("polar89", (1990, 6, 21), (12, 0, 0), ("Polar", 89.0, 0.0, 0.0), 2),
    ("polar89", (1990, 6, 21), (12, 0, 0), ("Polar", 89.0, 0.0, 0.0), 5),
]


def main():
    import swisseph as swe
    from jhora import const, utils
    from jhora.panchanga import drik
    from jhora.horoscope.transit import tajaka

    ephe_dir = os.path.join(PYJHORA_DIR, "jhora", "data", "ephe")
    if os.path.isdir(ephe_dir):
        swe.set_ephe_path(ephe_dir)
    drik.set_ayanamsa_mode("LAHIRI")
    const._use_true_nodes_for_rahu_ketu = False
    try:
        drik.set_planet_list(set_rahu_ketu_as_true_nodes=False)
    except Exception:
        pass

    out = []
    for label, dob, tob, place_tuple, years in CASES:
        city, lat, lon, tz = place_tuple
        place = drik.Place(city, lat, lon, tz)
        jd_local = utils.julian_day_number(drik.Date(*dob), tob)
        jd_ut = jd_local - tz / 24.0
        natal_sun = float(drik.sidereal_longitude(jd_ut, const._SUN)) % 360

        # Oracle annual_chart pravesh (may raise, e.g. polar).
        try:
            _pos, pravesh = tajaka.annual_chart(jd_local, place, years=years)
            (py_, pm_, pd_), ptime = pravesh
            hh, mm, ss = [float(x) for x in str(ptime).split(":")][:3]
            oracle_jd_local = utils.julian_day_number(
                drik.Date(int(py_), int(pm_), int(pd_)), (int(hh), int(mm), int(ss)))
            oracle = {
                "status": "ok",
                "pravesh_local": [int(py_), int(pm_), int(pd_)],
                "pravesh_time": str(ptime),
                "pravesh_jd_local": round(oracle_jd_local, 6),
                "pravesh_jd_ut": round(oracle_jd_local - tz / 24.0, 6),
            }
        except Exception as e:
            oracle = {"status": "error", "error": f"{type(e).__name__}: {e}"}

        # Independent truth: TRUEPOS solcross of natal Sun longitude.
        seed = jd_ut + (years - 1) * const.tropical_year - 20.0
        flags = swe.FLG_SWIEPH | swe.FLG_SIDEREAL | swe.FLG_TRUEPOS
        sc = swe.solcross_ut(natal_sun, seed, flags)
        truth_ut = sc[0] if isinstance(sc, (tuple, list)) else sc

        out.append({
            "label": label,
            "birth": {
                "date": f"{dob[2]:02d}/{dob[1]:02d}/{dob[0]}",
                "time": f"{tob[0]:02d}:{tob[1]:02d}:{tob[2]:02d}",
                "lat": lat, "lon": lon, "timezone_offset_hours": tz,
                "city": city,
            },
            "years_from_birth": years,
            "target_year": dob[0] + years - 1,
            "jd_birth_local": round(jd_local, 6),
            "jd_birth_ut": round(jd_ut, 6),
            "natal_sun_longitude_deg": round(natal_sun, 6),
            "oracle": oracle,
            "truth": {
                "pravesh_jd_ut": round(float(truth_ut), 6),
                "pravesh_jd_local": round(float(truth_ut) + tz / 24.0, 6),
            },
        })
        if oracle["status"] == "ok":
            d_h = (oracle["pravesh_jd_ut"] - float(truth_ut)) * 24.0
            print(f"{label} y={years}: oracle-truth {d_h:+.3f}h")
        else:
            print(f"{label} y={years}: oracle ERROR {oracle['error']}")

    payload = {
        "generated_by": "gen_tajaka_edge_vectors.py",
        "oracle": "PyJHora tajaka.annual_chart direct calls (Lahiri/Mean); "
                  "truth = swe.solcross_ut SWIEPH|SIDEREAL|TRUEPOS",
        "cases": out,
    }
    with open(OUT_JSON, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2)
    print("cases:", len(out), "->", OUT_JSON)


if __name__ == "__main__":
    main()
