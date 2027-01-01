"""Generate arudha / bhava-madhya / varnada parity vectors from the PyJHora oracle.

Oracle (read-only): PyJHora-HF-Space/app/service.py
  - chart_core(birth, PROFILE, varga_factors=()) -> (result, ctx, longs, by_name);
    positions = service._positions_list(ctx);
    lagna_sign = result["ascendant"]["sign"]
  - arudhas = service._arudhas_block(positions, lagna_sign)
      -> {"A1": {"sign", "lord", "source_house", "house_from_lagna"}, ..., "A12": ...}
  - bhava = service.bhava_chalit_chart(birth, PROFILE)  (full return)
      bhava["houses"] -> [{"house", "begin": {"sign", "sign_degree",
        "longitude_deg"}, "madhya": {...}, "end": {...}, "planets": [...]}, ...]
  - varnada: service.chart_full(birth, PROFILE, modules=("core",))["jaimini"]
      ["varnada_lagnas"] and ["special_lagnas"].get("VaL")
All calls are made under service.COMPUTE_LOCK after
setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean", ...}).
Profile: {"ayanamsa": "Lahiri", "node_type": "Mean", "house_system": "WholeSign",
 "dasha_year": "Sidereal365.256363004"}.

Writes chart_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, jd_local (ctx["jd_local"]), jd_ut (ctx["jd_utc"]),
  lagna_deg (result["ascendant"]["degree"]), lagna_sign, positions
  (json-safe _positions_list output), arudhas, bhava_houses (bhava["houses"]),
  varnada_lagnas, special_lagnas_varnada ({"VaL": ...}).
JSON-safe conversion: tuples -> lists, floats rounded to 6dp.
"""
import os
import contextlib
import io
import json
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

try:
    import app.service as service
except ImportError as _e:
    sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign", "dasha_year": "Sidereal365.256363004"}

SAMPLES = [
    ("Delhi-1990", {
        "date": "01/01/1990", "time": "12:34:00",
        "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
        "city": "Delhi",
    }),
    ("Mumbai-2000", {
        "date": "29/02/2000", "time": "23:59:00",
        "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5,
        "city": "Mumbai",
    }),
    ("Sydney-2025", {
        "date": "31/12/2025", "time": "18:45:00",
        "lat": -33.8688, "lon": 151.2093, "timezone_offset_hours": 11,
        "city": "Sydney",
    }),
]


def r6(x):
    return round(float(x), 6)


def json_safe(obj):
    """Recursively convert to JSON-safe data.

    Tuples/lists become lists, floats are rounded to 6dp, strings are
    kept as-is, ints/bools/None are preserved, anything else is str().
    """
    if isinstance(obj, bool):
        return obj
    if isinstance(obj, float):
        return round(obj, 6)
    if isinstance(obj, int):
        return obj
    if isinstance(obj, str) or obj is None:
        return obj
    if isinstance(obj, (list, tuple)):
        return [json_safe(x) for x in obj]
    if isinstance(obj, dict):
        return {str(k): json_safe(v) for k, v in obj.items()}
    return str(obj)


def oracle_call(fn, *args, **kwargs):
    """Call an oracle function, swallowing its stdout diagnostics."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args, **kwargs)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            service.setup_profile(PROFILE)
            result, ctx, _longs, _by_name = oracle_call(
                service.chart_core, birth, PROFILE, varga_factors=())
            positions_raw = oracle_call(service._positions_list, ctx)
            lagna_sign = result["ascendant"]["sign"]
            lagna_deg = float(result["ascendant"]["degree"])

            arudhas_raw = oracle_call(
                service._arudhas_block, positions_raw, lagna_sign)

            bhava = oracle_call(service.bhava_chalit_chart, birth, PROFILE)

            full = oracle_call(
                service.chart_full, birth, PROFILE, modules=("core",))
            jaimini = full.get("jaimini", {}) if isinstance(full, dict) else {}
            varnada_raw = jaimini.get("varnada_lagnas")
            special_raw = jaimini.get("special_lagnas", {})
            val_raw = special_raw.get("VaL") if isinstance(special_raw, dict) else None

            samples.append({
                "label": label,
                "birth": dict(birth),
                "jd_local": r6(ctx["jd_local"]),
                "jd_ut": r6(ctx["jd_utc"]),
                "lagna_deg": r6(lagna_deg),
                "lagna_sign": lagna_sign,
                "positions": json_safe(positions_raw),
                "arudhas": json_safe(arudhas_raw),
                "bhava_houses": json_safe(bhava["houses"]),
                "varnada_lagnas": json_safe(varnada_raw),
                "special_lagnas_varnada": {"VaL": json_safe(val_raw)},
            })

    payload = {
        "generated_by": "gen_chart_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/app/service.py "
                  "(chart_core/_positions_list/_arudhas_block/"
                  "bhava_chalit_chart/chart_full, Lahiri/Mean/WholeSign/"
                  "Sidereal365.256363004)"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "chart_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        ar_n = len(s["arudhas"]) if isinstance(s["arudhas"], dict) else -1
        bh_n = len(s["bhava_houses"]) if isinstance(s["bhava_houses"], list) else -1
        vd_n = (len(s["varnada_lagnas"])
                if isinstance(s["varnada_lagnas"], dict) else -1)
        print(f"{s['label']}: jd_local={s['jd_local']} jd_ut={s['jd_ut']} "
              f"lagna_deg={s['lagna_deg']} lagna_sign={s['lagna_sign']} "
              f"positions={len(s['positions'])} arudhas={ar_n} "
              f"bhava_houses={bh_n} varnada_lagnas={vd_n} "
              f"VaL={json.dumps(s['special_lagnas_varnada'].get('VaL'))}")
        vd = s["varnada_lagnas"] if isinstance(s["varnada_lagnas"], dict) else {}
        print(f"  varnada V1: {json.dumps(vd.get('V1'))}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    print(f"Delhi-1990 arudha A1: {json.dumps(delhi['arudhas'].get('A1'))}")
    print(f"Delhi-1990 arudha A12: {json.dumps(delhi['arudhas'].get('A12'))}")
    h1 = delhi["bhava_houses"][0] if delhi["bhava_houses"] else None
    print(f"Delhi-1990 bhava house1: {json.dumps(h1)}")


if __name__ == "__main__":
    main()
