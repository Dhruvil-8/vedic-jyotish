"""Generate Vimshottari dasha parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.vimshottari_dasha(birth, profile, depth=3)
    (app/service.py:448) returns {"system", "depth", "engine_balance_raw",
    "periods", "profile"} where periods are pivoted nested dicts
    (Mahadasha -> antardashas -> pratyantardashas) with lord/start/end.
    The call itself acquires service.COMPUTE_LOCK (an RLock); this script
    also holds COMPUTE_LOCK around its calls. Profile is Lahiri/Mean.

Writes vimshottari_vectors.json next to this script with keys:
  generated_by, oracle, samples (8), delhi_depth1

Each sample: label, birth, balance_raw, mahadashas
  mahadashas[i]: lord, start, end, duration_years
    - first MD only also carries "antardashas": [{lord, start, end}, ...]
    - start/end are kept as the ISO strings returned by the oracle.
    - duration_years is p.get("duration_years") -- the pivoted oracle
      periods carry no duration_years key, so this is null.
    - end is p.get("end") -- the oracle's _pivot_periods omits "end"
      on the last sibling node (no next sibling to derive it from),
      so the last MD (and last AD of the first MD) record null here.
  delhi_depth1: the Delhi-1990 periods at depth=1, recorded identically
    (lord/start/end/duration_years; the first MD's "antardashas" list,
    which is empty at depth=1).

No tribhagi vectors are generated (tribhagi=False is the default and is
not exercised here).

Floats are rounded to 6 decimals in the JSON output (json_safe helper,
same as gen_panchanga_vectors.py: tuples->lists, floats rounded 6dp).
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
    ("NewYork-2010", {
        "date": "10/10/2010", "time": "02:30:00",
        "lat": 40.7128, "lon": -74.006, "timezone_offset_hours": -4,
        "city": "New York",
    }),
    ("London-1985", {
        "date": "21/03/1985", "time": "06:00:00",
        "lat": 51.5074, "lon": -0.1278, "timezone_offset_hours": 0,
        "city": "London",
    }),
    ("Sydney-2025", {
        "date": "31/12/2025", "time": "18:45:00",
        "lat": -33.8688, "lon": 151.2093, "timezone_offset_hours": 11,
        "city": "Sydney",
    }),
    ("Jaipur-1967", {
        "date": "08/08/1967", "time": "17:40:00",
        "lat": 26.3, "lon": 73.0667, "timezone_offset_hours": 5.5,
        "city": "Jaipur",
    }),
    ("Reykjavik-2018", {
        "date": "14/04/2018", "time": "03:33:00",
        "lat": 64.15, "lon": -21.94, "timezone_offset_hours": 0,
        "city": "Reykjavik",
    }),
    ("Tokyo-1980", {
        "date": "15/11/1980", "time": "08:20:00",
        "lat": 35.6762, "lon": 139.6503, "timezone_offset_hours": 9,
        "city": "Tokyo",
    }),
]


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


def periods_to_records(periods):
    """Convert pivoted oracle periods to vector records.

    Each period -> {lord, start, end, duration_years}; the first period
    only also gets "antardashas": [{lord, start, end}, ...].
    start/end are kept exactly as returned (ISO strings). end and
    duration_years use .get() because _pivot_periods omits "end" on the
    last sibling node and never sets "duration_years".
    """
    records = []
    for idx, p in enumerate(periods):
        rec = {
            "lord": p.get("lord"),
            "start": p.get("start"),
            "end": p.get("end"),
            "duration_years": json_safe(p.get("duration_years")),
        }
        if idx == 0:
            rec["antardashas"] = [
                {
                    "lord": ad.get("lord"),
                    "start": ad.get("start"),
                    "end": ad.get("end"),
                }
                for ad in p.get("antardashas", [])
            ]
        records.append(rec)
    return records


def call_dasha(birth, depth):
    """Call the oracle, swallowing any stdout it prints."""
    with contextlib.redirect_stdout(io.StringIO()):
        return service.vimshottari_dasha(birth, PROFILE, depth=depth)


def main():
    samples = []
    delhi_depth1 = None
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            result = call_dasha(birth, depth=3)
            samples.append({
                "label": label,
                "birth": dict(birth),
                "balance_raw": json_safe(result["engine_balance_raw"]),
                "mahadashas": periods_to_records(result["periods"]),
            })

        delhi_birth = next(b for lbl, b in SAMPLES if lbl == "Delhi-1990")
        result_d1 = call_dasha(delhi_birth, depth=1)
        delhi_depth1 = periods_to_records(result_d1["periods"])

    payload = {
        "generated_by": "gen_vimshottari_vectors.py",
        "oracle": "PyJHora vimshottari_dasha (Lahiri/Mean, depth=3; Delhi also depth=1)",
        "samples": samples,
        "delhi_depth1": delhi_depth1,
    }

    out_path = Path(__file__).resolve().parent / "vimshottari_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        ads = s["mahadashas"][0].get("antardashas", []) if s["mahadashas"] else []
        print(f"{s['label']}: MDs={len(s['mahadashas'])} "
              f"first-MD ADs={len(ads)} balance_raw={json.dumps(s['balance_raw'])}")
    print(f"delhi_depth1: MDs={len(delhi_depth1)}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    if delhi["mahadashas"]:
        print(f"Delhi-1990 first MD: {json.dumps(delhi['mahadashas'][0], indent=2)}")
        ads = delhi["mahadashas"][0].get("antardashas", [])
        if ads:
            print(f"Delhi-1990 first AD: {json.dumps(ads[0], indent=2)}")


if __name__ == "__main__":
    main()
