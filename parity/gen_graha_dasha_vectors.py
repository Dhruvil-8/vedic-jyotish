"""Generate graha dasha family parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.dasha_periods(birth, profile, system, depth=1)
    (app/service.py:747) returns {"system", "depth", "periods", ...}
    where periods are pivoted nested dicts {lord, start, end, ...}
    (depth 1 = mahadasha rows). The oracle's _pivot_periods omits
    "end" on the last sibling node, so end is read with .get().
  - Each call acquires service.COMPUTE_LOCK (an RLock) internally;
    this script also holds COMPUTE_LOCK around its calls.

Writes graha_dasha_vectors.json next to this script with keys:
  generated_by, oracle, profile,
  systems: {<SystemName>: {<SampleLabel>: {"periods": [...]} or
             {"error": "<type>: <msg>"}}},
  depth2_spot: {<SystemName>: {"mahadashas": [{"lord","start","end"}, ...],
                "antardashas_flat": [{"md_lord","ad_lord","ad_start",
                "ad_end"}, ...]} or {"error": ...}}
                for Yogini + Ashtottari on Delhi-1990 at depth=2.

Floats are rounded to 6 decimals in the JSON output (json_safe helper:
tuples->lists, floats rounded 6dp).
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
           "house_system": "WholeSign",
           "dasha_year": "Sidereal365.256363004"}

SYSTEMS = ["Ashtottari", "Yogini", "Shodasottari", "Dwadasottari",
           "Panchottari", "Satabdika", "Tara", "Tithi Ashtottari",
           "Tithi Yogini", "Chaturaseeti", "Karana Chathuraseethi",
           "Dwisaptati", "Shashtisama", "Shattrimsa", "Saptharishi",
           "Rashmi", "Moola", "Kaala", "Karaka", "Aayu", "Buddhigathi",
           "Naisargika", "Yoga Vimsottari", "Panchasvara"]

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

DEPTH2_SYSTEMS = ["Yogini", "Ashtottari"]


def json_safe(obj):
    """Recursively convert a value to JSON-safe data.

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


def records(periods):
    """Pivoted oracle periods -> [{lord, start, end}] via .get()."""
    return [
        {
            "lord": json_safe(p.get("lord")),
            "start": json_safe(p.get("start")),
            "end": json_safe(p.get("end")),
        }
        for p in periods or []
    ]


def call_dasha(birth, system, depth):
    """Call the oracle, swallowing any stdout it prints."""
    with contextlib.redirect_stdout(io.StringIO()):
        return service.dasha_periods(birth, PROFILE, system, depth=depth)


def depth2_spot(birth, system):
    """Depth-2 spot vectors: MDs plus flattened MD/AD children."""
    result = call_dasha(birth, system, depth=2)
    mahadashas = records(result.get("periods"))
    flat = []
    for md in result.get("periods") or []:
        for ad in md.get("antardashas", []) or []:
            flat.append({
                "md_lord": json_safe(md.get("lord")),
                "ad_lord": json_safe(ad.get("lord")),
                "ad_start": json_safe(ad.get("start")),
                "ad_end": json_safe(ad.get("end")),
            })
    return {"mahadashas": mahadashas, "antardashas_flat": flat}


def main():
    systems_out = {}
    depth2_out = {}
    delhi_birth = next(b for lbl, b in SAMPLES if lbl == "Delhi-1990")

    with service.COMPUTE_LOCK:
        for system in SYSTEMS:
            per_sample = {}
            for label, birth in SAMPLES:
                try:
                    result = call_dasha(birth, system, depth=1)
                    per_sample[label] = {
                        "periods": records(result.get("periods")),
                    }
                except Exception as e:  # record, don't crash
                    per_sample[label] = {
                        "error": f"{type(e).__name__}: {e}",
                    }
            systems_out[system] = per_sample

        for system in DEPTH2_SYSTEMS:
            try:
                depth2_out[system] = depth2_spot(delhi_birth, system)
            except Exception as e:  # record, don't crash
                depth2_out[system] = {
                    "error": f"{type(e).__name__}: {e}",
                }

    payload = {
        "generated_by": "gen_graha_dasha_vectors.py",
        "oracle": ("PyJHora app.service.dasha_periods "
                   "(Lahiri/Mean/WholeSign/Sidereal365.256363004, "
                   "depth=1; Yogini+Ashtottari Delhi also depth=2)"),
        "profile": dict(PROFILE),
        "systems": systems_out,
        "depth2_spot": depth2_out,
    }

    out_path = Path(__file__).resolve().parent / "graha_dasha_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"systems: {len(SYSTEMS)} samples: {len(SAMPLES)}")
    errors = 0
    for system in SYSTEMS:
        parts = []
        for label, _ in SAMPLES:
            entry = systems_out[system][label]
            if "error" in entry:
                parts.append(f"{label}=ERROR {entry['error']}")
                errors += 1
            else:
                parts.append(f"{label}={len(entry['periods'])}")
        print(f"{system}: " + " ".join(parts))
    print(f"errors total: {errors}")
    print("Delhi-1990 first lord per system:")
    for system in SYSTEMS:
        entry = systems_out[system].get("Delhi-1990", {})
        if "error" in entry:
            print(f"  {system}: ERROR {entry['error']}")
        elif entry.get("periods"):
            print(f"  {system}: {entry['periods'][0].get('lord')}")
        else:
            print(f"  {system}: (no periods)")
    print("depth2_spot (Delhi-1990):")
    for system, entry in depth2_out.items():
        if "error" in entry:
            print(f"  {system}: ERROR {entry['error']}")
        else:
            print(f"  {system}: MDs={len(entry['mahadashas'])} "
                  f"ADs_flat={len(entry['antardashas_flat'])} "
                  f"first_MD={json.dumps(entry['mahadashas'][0]) if entry['mahadashas'] else None} "
                  f"first_AD={json.dumps(entry['antardashas_flat'][0]) if entry['antardashas_flat'] else None}")


if __name__ == "__main__":
    main()
