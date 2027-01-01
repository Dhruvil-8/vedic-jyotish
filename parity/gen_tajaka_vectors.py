"""Generate Tajaka annual-chart parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.tajaka_annual(birth, profile, target_year)
    (app/service.py ~line 824; the function also acquires service.COMPUTE_LOCK
    internally, and this script holds COMPUTE_LOCK around its calls too).
  Profile: Lahiri / Mean.

Writes tajaka_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, target_year, birth, natal_lagna_sign, varsha_pravesh_local,
  annual_lagna, planets, sahams, yogas_detected_keys, yogas_detected,
  lord_of_the_year_raw (plus any *_error fields the oracle itself returns,
  when present).
For each birth sample, target_year runs over [birth_year, 2026], deduped.
Floats are rounded to 6 decimals in the JSON output.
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

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}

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


def json_safe(obj):
    """Recursively convert a value to JSON-safe data (pattern copied from
    gen_panchanga_vectors.py in this directory).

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


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            birth_year = int(birth["date"].split("/")[2])
            target_years = []
            for year in (birth_year, 2026):
                if year not in target_years:
                    target_years.append(year)
            for target_year in target_years:
                # Swallow any oracle stdout (PyJHora debug prints) to keep
                # logs clean; exceptions still propagate.
                with contextlib.redirect_stdout(io.StringIO()):
                    result = service.tajaka_annual(dict(birth), dict(PROFILE), target_year)
                    dd, mm, yyyy = [int(x) for x in birth["date"].split("/")]
                    hh, mi, ss = [int(x) for x in birth["time"].split(":")]
                    tz_b = float(birth["timezone_offset_hours"])
                    place_b = service.drik.Place(
                        birth.get("city") or "Custom",
                        float(birth["lat"]), float(birth["lon"]), tz_b)
                    jd_birth_local = service.utils.julian_day_number(
                        service.drik.Date(yyyy, mm, dd), (hh, mi, ss))
                    natal_lagna_sign = int(service.drik.ascendant(jd_birth_local, place_b)[0])

                yogas = result.get("yogas_detected") or {}
                yogas_detected_keys = sorted(k for k, v in yogas.items() if v)

                record = {
                    "label": label,
                    "target_year": target_year,
                    "birth": dict(birth),
                    "natal_lagna_sign": natal_lagna_sign,
                    "varsha_pravesh_local": json_safe(result.get("varsha_pravesh_local")),
                    "annual_lagna": json_safe(result.get("annual_lagna")),
                    "planets": json_safe(result.get("planets", [])),
                    "sahams": json_safe(result.get("sahams", {})),
                    "yogas_detected_keys": yogas_detected_keys,
                    "yogas_detected": json_safe(yogas),
                    "lord_of_the_year_raw": json_safe(result.get("lord_of_the_year_raw")),
                }
                # Preserve oracle error fields verbatim when present
                # (lord_of_the_year_error / sahams_error / yogas_error).
                for error_key in ("lord_of_the_year_error", "sahams_error", "yogas_error"):
                    if error_key in result:
                        record[error_key] = json_safe(result[error_key])
                samples.append(record)

    payload = {
        "generated_by": "gen_tajaka_vectors.py",
        "oracle": "PyJHora app.service.tajaka_annual (Lahiri/Mean)",
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "tajaka_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected 6)")
    for s in samples:
        print(
            f"{s['label']} target={s['target_year']} "
            f"pravesh={s['varsha_pravesh_local']} "
            f"annual_lagna={s['annual_lagna']} "
            f"planets={len(s['planets'])} sahams={len(s['sahams'])} "
            f"yogas={s['yogas_detected_keys']} "
            f"lord_of_the_year_raw={s['lord_of_the_year_raw']!r}"
        )


if __name__ == "__main__":
    main()
