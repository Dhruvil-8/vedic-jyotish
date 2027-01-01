"""Generate panchanga parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
    under service.COMPUTE_LOCK (see app/service.py panchanga_at).
  - app.service._birth_context(birth) -> (dob, tob, place, jd_local, jd_utc, tz)
  - jhora.panchanga.drik: sidereal_longitude, tithi, yogam, karana,
    nakshatra, sunrise, sunset
  - jhora.const: _SUN, _MOON (via app.service's already-redirected imports)

Writes panchanga_vectors.json next to this script with keys:
  generated_by, oracle, samples
Each sample: label, birth, jd_local, jd_ut, sun_lon_deg, moon_lon_deg,
  tithi_raw, yoga_raw, karana_raw, nakshatra_raw, sunrise_raw, sunset_raw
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

const = service.const
drik = service.drik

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


def r6(x):
    return round(float(x), 6)


def json_safe(obj):
    """Recursively convert a drik return value to JSON-safe data.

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


def raw_list(obj):
    """Convert a raw drik return to a JSON-safe list (wrapping scalars)."""
    safe = json_safe(obj)
    return safe if isinstance(safe, list) else [safe]


def call(fn, *args):
    """Call a drik function, swallowing any stdout it prints."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        service.setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
        for label, birth in SAMPLES:
            _dob, _tob, place, jd_local, jd_utc, _tz = service._birth_context(birth)

            sun_lon = call(drik.sidereal_longitude, jd_utc, const._SUN) % 360
            moon_lon = call(drik.sidereal_longitude, jd_utc, const._MOON) % 360

            tithi_raw = raw_list(call(drik.tithi, jd_local, place))
            yoga_raw = raw_list(call(drik.yogam, jd_local, place))
            karana_raw = raw_list(call(drik.karana, jd_local, place))
            nakshatra_raw = raw_list(call(drik.nakshatra, jd_local, place))
            sunrise_raw = raw_list(call(drik.sunrise, jd_local, place))
            sunset_raw = raw_list(call(drik.sunset, jd_local, place))

            samples.append({
                "label": label,
                "birth": dict(birth),
                "jd_local": r6(jd_local),
                "jd_ut": r6(jd_utc),
                "sun_lon_deg": r6(sun_lon),
                "moon_lon_deg": r6(moon_lon),
                "tithi_raw": tithi_raw,
                "yoga_raw": yoga_raw,
                "karana_raw": karana_raw,
                "nakshatra_raw": nakshatra_raw,
                "sunrise_raw": sunrise_raw,
                "sunset_raw": sunset_raw,
            })

    payload = {
        "generated_by": "gen_panchanga_vectors.py",
        "oracle": "PyJHora drik (Lahiri/Mean)",
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "panchanga_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    print(f"Delhi-1990: {json.dumps(delhi, indent=2)}")


if __name__ == "__main__":
    main()
