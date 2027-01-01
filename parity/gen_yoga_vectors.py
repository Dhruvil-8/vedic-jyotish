"""Generate Yogas parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space/app/service.py
  - yogas_block(birth, profile) -> {"yogas_engine_raw": _json_safe(info),
      "note": str}, where info = Horoscope.get_ava_saha_yoga_info_for_chart(
      julian_day, place) computed under COMPUTE_LOCK (yogas_block itself
      also acquires the lock; it is an RLock).
  - chart_core(birth, profile) -> (result, ctx, longs, by_name);
    _positions_list(ctx) -> PyJHora rasi_chart positions
    [[idx, [rasi, deg]], ...] with 'L' first ('L' idx recorded as "L").
    lagna_deg = result["ascendant"]["degree"] (full 0-360 longitude).
All calls are made under service.COMPUTE_LOCK. Profile:
{"ayanamsa": "Lahiri", "node_type": "Mean", "house_system": "WholeSign",
 "dasha_year": "Sidereal365.256363004"}.

Writes yoga_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, lagna_deg, positions,
  yogas_engine_raw (block["yogas_engine_raw"]).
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
    """Recursively convert to JSON-safe data (pattern from
    gen_panchanga_vectors.py).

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


def describe(raw):
    """Short structural summary of yogas_engine_raw for stdout."""
    if isinstance(raw, dict):
        parts = []
        for k, v in raw.items():
            if isinstance(v, (dict, list)):
                parts.append(f"{k}:{type(v).__name__}[{len(v)}]")
            else:
                parts.append(f"{k}:{type(v).__name__}")
        return "{" + ", ".join(parts) + "}"
    if isinstance(raw, list):
        first = type(raw[0]).__name__ if raw else "-"
        return f"list[{len(raw)}] of {first}"
    return type(raw).__name__


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            block = oracle_call(service.yogas_block, birth, PROFILE)
            result, ctx, _longs, _by_name = oracle_call(
                service.chart_core, birth, PROFILE)
            positions_raw = oracle_call(service._positions_list, ctx)
            lagna_deg = float(result["ascendant"]["degree"])

            samples.append({
                "label": label,
                "birth": dict(birth),
                "lagna_deg": r6(lagna_deg),
                "positions": json_safe(positions_raw),
                "yogas_engine_raw": json_safe(block["yogas_engine_raw"]),
            })

    payload = {
        "generated_by": "gen_yoga_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/app/service.py "
                  "(yogas_block via Horoscope.get_ava_saha_yoga_info_for_chart; "
                  "chart_core/_positions_list for positions/lagna_deg, "
                  "Lahiri/Mean/WholeSign/Sidereal365.256363004)"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "yoga_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        raw = s["yogas_engine_raw"]
        print(f"{s['label']}: lagna_deg={s['lagna_deg']} "
              f"positions={len(s['positions'])} "
              f"yogas_engine_raw={type(raw).__name__} {describe(raw)}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    raw = delhi["yogas_engine_raw"]
    if isinstance(raw, dict):
        print(f"Delhi-1990 yogas_engine_raw keys: {list(raw.keys())}")
    elif isinstance(raw, list):
        print(f"Delhi-1990 yogas_engine_raw list len: {len(raw)}")
        print(f"Delhi-1990 first element: {json.dumps(raw[0] if raw else None)}")
    print(f"Delhi-1990 positions: {json.dumps(delhi['positions'])}")


if __name__ == "__main__":
    main()
