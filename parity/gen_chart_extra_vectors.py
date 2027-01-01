"""Generate Sphuta/Dosha/Argala parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space/app/service.py
  - sphutas_block(birth, profile) -> {"sphutas": {...}, "note": str}
  - doshas_block(birth, profile) -> {"doshas": {...},
      "moon_nakshatra": str, "moon_pada": int, "note": str}
  - argala_block(birth, profile) -> {"houses": [...12...], "note": str}
  - chart_core(birth, profile) -> (result, ctx, longs, by_name);
    _positions_list(ctx) -> PyJHora rasi_chart positions
    [[idx, [rasi, deg]], ...] with 'L' first. jd_ut = ctx["jd_utc"];
    lagna_deg = result["ascendant"]["degree"] (full longitude).
All calls are made under service.COMPUTE_LOCK (the blocks also acquire
it internally; it is an RLock). Profile:
{"ayanamsa": "Lahiri", "node_type": "Mean", "house_system": "WholeSign",
 "dasha_year": "Sidereal365.256363004"}.

Writes chart_extra_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, jd_ut, lagna_deg, positions,
  sphutas (sph["sphutas"]), sphutas_note (sph["note"]),
  doshas (whole doshas_block return), argala (whole argala_block return).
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


def oracle_call(fn, *args):
    """Call an oracle function, swallowing its stdout diagnostics."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            service.setup_profile(PROFILE)
            result, ctx, _longs, _by_name = oracle_call(
                service.chart_core, birth, PROFILE)
            positions_raw = oracle_call(service._positions_list, ctx)
            lagna_deg = float(result["ascendant"]["degree"])
            jd_ut = float(ctx["jd_utc"])

            sph = oracle_call(service.sphutas_block, birth, PROFILE)
            dos = oracle_call(service.doshas_block, birth, PROFILE)
            arg = oracle_call(service.argala_block, birth, PROFILE)

            samples.append({
                "label": label,
                "birth": dict(birth),
                "jd_ut": r6(jd_ut),
                "lagna_deg": r6(lagna_deg),
                "positions": json_safe(positions_raw),
                "sphutas": json_safe(sph["sphutas"]),
                "sphutas_note": sph.get("note"),
                "doshas": json_safe(dos),
                "argala": json_safe(arg),
            })

    payload = {
        "generated_by": "gen_chart_extra_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/app/service.py "
                  "(sphutas_block/doshas_block/argala_block via "
                  "chart_core/_positions_list, Lahiri/Mean/WholeSign/"
                  "Sidereal365.256363004)"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "chart_extra_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        sph_n = len(s["sphutas"])
        dos_n = len(s["doshas"].get("doshas", {}))
        arg_n = len(s["argala"].get("houses", []))
        print(f"{s['label']}: jd_ut={s['jd_ut']} lagna_deg={s['lagna_deg']} "
              f"positions={len(s['positions'])} sphutas={sph_n} "
              f"doshas={dos_n} argala_houses={arg_n}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    for key in ("tri", "beeja", "prana"):
        print(f"Delhi-1990 sphuta {key}: "
              f"{json.dumps(delhi['sphutas'].get(key))}")
    print(f"Delhi-1990 doshas: {json.dumps(delhi['doshas'].get('doshas'))}")
    houses = delhi["argala"].get("houses", [])
    print(f"Delhi-1990 argala house1: "
          f"{json.dumps(houses[0] if houses else None)}")


if __name__ == "__main__":
    main()
