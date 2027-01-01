"""Generate chart-remainder parity vectors (graha arudhas, stronger rasi,
bhava spans for the ascendant-only bhava methods, bhava-shifted signs)
from the PyJHora Python oracle.

Oracle (read-only): direct jhora module calls under the Lahiri/Mean
service profile (app.service.setup_profile only configures the profile;
all data below comes from jhora.* calls, no app.service blocks):
  - charts.rasi_chart(jd, place)                    planet positions
  - arudhas.graha_arudhas_from_planet_positions(pp) graha pada signs
  - house.stronger_rasi_from_planet_positions       dual-owned pairs
  - charts._bhaava_madhya_new(jd, place, ...)       bhava spans:
        method 1 ascendant_is_middle_of_house=False  (kn_rao_start)
        method 2                                     (whole_sign)
        method 5 middle=True / False                 (nakshatra_pada_*)
        method 'V'                                   (vehlow)
  - charts.bhava_chart_houses(jd, place[, True])    shifted signs

Births (label, date/time/lat/lon/tz) are taken from
parity/panchanga_vectors.json. PYJHORA_DIR env overrides the oracle
checkout (default PyJHora-HF-Space).

Writes chart_remainder_vectors.json next to this script:
{generated_by, oracle, samples:[{label, birth, ascendant_deg,
planet_longitudes[9] (Sun..Ketu, example-harness inputs),
graha_arudha_signs[10] (Lagna first), stronger_rasi_pairs[{rasi1,rasi2,
result}], bhava_spans{method:{rasi_idx[12], triples[[s,m,e]x12 raw as
returned (may exceed 360 / equal 360.0 pre-normalisation), planets[12]
(planet ids, 9 = Lagna)}}, bhava_shifted_signs{default[10],
starts_with_ascendant[10]} (Lagna first, then Sun..Ketu)}],
oracle_notes:[...]}.
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, ORACLE_DIR)

LABELS = ["Delhi-1990", "Mumbai-2000", "Sydney-2025"]
STRONG_PAIRS = [(0, 7), (2, 5), (8, 11), (1, 6), (9, 10)]
SPAN_METHODS = [
    ("kn_rao_start", 1, False),
    ("whole_sign", 2, True),
    ("nakshatra_pada_middle_true", 5, True),
    ("nakshatra_pada_middle_false", 5, False),
    ("vehlow", "V", True),
]


def main() -> None:
    import app.service as service
    from jhora import utils
    from jhora.panchanga import drik
    from jhora.horoscope.chart import arudhas, charts, house

    here = Path(__file__).resolve().parent
    panchanga = json.loads((here / "panchanga_vectors.json").read_text(encoding="utf-8"))
    by_label = {s["label"]: s for s in panchanga["samples"]}

    samples_out = []
    with service.COMPUTE_LOCK:
        with contextlib.redirect_stdout(io.StringIO()):
            service.setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
        for label in LABELS:
            src = by_label[label]
            birth = src["birth"]
            dob = tuple(int(x) for x in birth["date"].split("/"))
            tob = tuple(int(x) for x in birth["time"].split(":"))
            place = drik.Place(birth["city"], birth["lat"], birth["lon"],
                               birth["timezone_offset_hours"])
            jd = src.get("jd_local") or utils.julian_day_number(dob, tob)

            def quiet(fn, *a, **kw):
                with contextlib.redirect_stdout(io.StringIO()):
                    return fn(*a, **kw)

            pp = quiet(charts.rasi_chart, jd, place)
            asc_sign, asc_deg = pp[0][1]
            ascendant_deg = asc_sign * 30.0 + asc_deg
            planet_longitudes = [float(h) * 30.0 + float(lon) for _p, (h, lon) in pp[1:9 + 1]]

            graha = quiet(arudhas.graha_arudhas_from_planet_positions, pp)
            graha_signs = [int(s) for s, _lon in graha]

            pairs = [
                {"rasi1": r1, "rasi2": r2,
                 "result": int(quiet(house.stronger_rasi_from_planet_positions, pp, r1, r2))}
                for r1, r2 in STRONG_PAIRS
            ]

            spans_out = {}
            for name, method, middle in SPAN_METHODS:
                rows = quiet(charts._bhaava_madhya_new, jd, place,
                             bhava_madhya_method=method,
                             ascendant_is_middle_of_house=middle)
                spans_out[name] = {
                    "rasi_idx": [int(r[0]) for r in rows],
                    "triples": [[round(float(r[1][0]), 6), round(float(r[1][1]), 6),
                                 round(float(r[1][2]), 6)] for r in rows],
                    "planets": [[9 if tok == "L" else int(tok) for tok in r[2]] for r in rows],
                }

            def shifted_signs(starts):
                bp = quiet(charts.bhava_chart_houses, jd, place,
                           bhava_starts_with_ascendant=starts)
                order = ["L"] + list(range(9))
                return [int(bp[k][0]) for k in order]

            samples_out.append({
                "label": label,
                "birth": dict(birth),
                "ascendant_deg": float(ascendant_deg),
                "planet_longitudes": planet_longitudes,
                "graha_arudha_signs": graha_signs,
                "stronger_rasi_pairs": pairs,
                "bhava_spans": spans_out,
                "bhava_shifted_signs": {
                    "default": shifted_signs(False),
                    "starts_with_ascendant": shifted_signs(True),
                },
            })
            print(f"{label}: asc={ascendant_deg:.6f} graha_signs={graha_signs}")

    payload = {
        "generated_by": "gen_chart_remainder_vectors.py",
        "oracle": "jhora.horoscope.chart arudhas/house/charts direct calls "
                  "(Lahiri/Mean profile via app.service.setup_profile)",
        "samples": samples_out,
        "oracle_notes": [
            "bhava_spans triples are recorded RAW as returned by "
            "charts._bhaava_madhya_new: _assign_planets_to_houses stores the "
            "wrap-adjusted end (may exceed 360, e.g. 385.888558 for method 1 "
            "middle=False house 1) and method 2 house-1 end can be exactly "
            "360.0; Rust BhavaPoint normalises mod 360 (service-visible). "
            "Checkers must compare circularly.",
            "Western 'A' middle=False in Python double-counts the ascendant "
            "in house 12 via float dust at the shared boundary (p_long "
            "micro-differences between h*30+long and cusp arithmetic); not "
            "recorded here (no A/E method in these vectors) and Rust assigns "
            "cleanly to house 1 only.",
            "graha_arudha_signs[0] is the Lagna sign itself (and its in-sign "
            "degree in the Python tuple), followed by Sun..Ketu padas.",
        ],
    }
    out_path = here / "chart_remainder_vectors.json"
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {out_path}")


if __name__ == "__main__":
    main()
