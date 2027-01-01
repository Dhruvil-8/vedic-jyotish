#!/usr/bin/env python3
"""Generate Tajaka endpoint parity vectors.

For each of the 6 samples in parity/tajaka_vectors.json records:
  - the hosted service block: app.service.tajaka_annual(birth,
    {Lahiri/Mean}, target_year) verbatim (annual_lagna, planets,
    lord raw/error, sahams ({} via the known service arity bug),
    yogas_detected, varsha_pravesh_local);
  - direct-oracle sahams: jhora saham.<name>_saham(exact pravesh
    jd_local, place) for all 36 names (the values the Rust wiring
    should serve; see check_tajaka_api.py). Evaluated at the
    solcross-truth instant, not the service tuple's whole-second
    rounding.
  - truth pravesh: swe.solcross_ut TRUEPOS crossing JD (UT);
  - expected classical Muntha sign: natal lagna sign + completed years
    (target_year - birth_year), modulo 12.

Output: parity/tajaka_api_vectors.json
Run with: py -3.11 parity/gen_tajaka_api_vectors.py
Env: PYJHORA_DIR (default PyJHora-HF-Space)
"""
import json
import os
import sys

PYJHORA_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, PYJHORA_DIR)

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_VECTORS = os.path.join(REPO, "parity", "tajaka_vectors.json")
OUT_JSON = os.path.join(REPO, "parity", "tajaka_api_vectors.json")

SIGN_CODES = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]


def main():
    import swisseph as swe
    from jhora import const, utils
    from jhora.panchanga import drik
    from jhora.horoscope.transit import saham as saham_mod

    ephe_dir = os.path.join(PYJHORA_DIR, "jhora", "data", "ephe")
    if os.path.isdir(ephe_dir):
        swe.set_ephe_path(ephe_dir)

    from app import service

    with open(SRC_VECTORS, encoding="utf-8") as f:
        src = json.load(f)

    out_samples = []
    for s in src["samples"]:
        birth = s["birth"]
        target_year = int(s["target_year"])
        birth_year = int(birth["date"].split("/")[2])
        years = target_year - birth_year + 1  # service-inclusive
        tz = float(birth["timezone_offset_hours"])

        block = service.tajaka_annual(
            birth, {"ayanamsa": "Lahiri", "node_type": "Mean"}, target_year)

        # Truth pravesh (TRUEPOS solcross) — computed first so the
        # direct sahams can be evaluated at the exact instant rather
        # than the service tuple's whole-second rounding (which
        # alone injects up to ~0.004 deg into coefficient-2 sahams).
        dd, mm, yyyy = [int(x) for x in birth["date"].split("/")]
        hh, mi = [int(x) for x in birth["time"].split(":")][:2]
        ss = int(birth["time"].split(":")[2]) if len(birth["time"].split(":")) > 2 else 0
        jd_birth_local = utils.julian_day_number(drik.Date(yyyy, mm, dd), (hh, mi, ss))
        jd_birth_ut = jd_birth_local - tz / 24.0
        natal_sun = float(drik.sidereal_longitude(jd_birth_ut, const._SUN)) % 360
        if years == 1:
            truth_ut = jd_birth_ut
        else:
            seed = jd_birth_ut + (years - 1) * const.tropical_year - 20.0
            flags = swe.FLG_SWIEPH | swe.FLG_SIDEREAL | swe.FLG_TRUEPOS
            sc = swe.solcross_ut(natal_sun, seed, flags)
            truth_ut = sc[0] if isinstance(sc, (tuple, list)) else sc

        # Direct-oracle sahams at the exact pravesh instant.
        jd_local = float(truth_ut) + tz / 24.0
        place = drik.Place(birth.get("city") or "Custom",
                           float(birth["lat"]), float(birth["lon"]), tz)
        drik.set_ayanamsa_mode("LAHIRI")
        direct = {}
        for name in const._saham_list:
            fn = getattr(saham_mod, f"{name}_saham", None)
            try:
                direct[name] = round(float(fn(jd_local, place)) % 360, 6)
            except Exception as e:
                direct[name] = {"error": f"{type(e).__name__}: {e}"}

        # Classical Muntha: natal lagna sign + completed years.
        natal_lagna_sign = int(drik.ascendant(jd_birth_local, place)[0])
        expected_muntha = (natal_lagna_sign + (years - 1)) % 12

        out_samples.append({
            "label": s["label"],
            "target_year": target_year,
            "birth_year": birth_year,
            "years_completed": target_year - birth_year,
            "birth": birth,
            "jd_birth_ut": round(jd_birth_ut, 6),
            "service_block": block,
            "direct_sahams": direct,
            "truth_pravesh_jd_ut": round(float(truth_ut), 6),
            "expected_muntha_sign": expected_muntha,
        })
        lord = block.get("lord_of_the_year_raw", block.get("lord_of_the_year_error"))
        print(f"{s['label']}->{target_year}: service_sahams={len(block.get('sahams', {}))} "
              f"direct_errors={sum(1 for v in direct.values() if isinstance(v, dict))} "
              f"lord={lord} yogas={sorted(block.get('yogas_detected', {}).keys())}")

    payload = {
        "generated_by": "gen_tajaka_api_vectors.py",
        "oracle_service": "app.service.tajaka_annual (Lahiri/Mean) verbatim block",
        "oracle_direct_sahams": "jhora saham.py direct calls at service pravesh JD",
        "oracle_truth": "swe.solcross_ut SWIEPH|SIDEREAL|TRUEPOS",
        "samples": out_samples,
    }
    with open(OUT_JSON, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2)
    print("samples:", len(out_samples), "->", OUT_JSON)


if __name__ == "__main__":
    main()
