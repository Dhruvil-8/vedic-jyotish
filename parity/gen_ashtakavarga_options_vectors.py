"""Generate Ashtakavarga OPTION-BRANCH parity vectors from the PyJHora oracle.

Oracle (read-only): jhora.horoscope.chart.ashtakavarga.get_ashtaka_varga
(PyJHora-HF-Space), called directly (no app.service needed)
with the house_lists recorded in ashtakavarga_vectors.json.

Python option kwargs (ashtakavarga.py lines 34-43; defaults resolved from
jhora/const.py when None, lines 53-71 there / const 1800-1811):
  reverse_ashtakavarga, consolidate_houses, include_lagna_as_planet,
  moon_benefic_9_from_moon (Rule A), moon_malefic_9_from_mars (Rule B),
  moon_benefic_2_from_jupiter (Rule C), moon_malefic_12_from_jupiter (Rule D),
  venus_benefic_4_from_mars (Rule E), venus_malefic_5_from_mars (Rule F).
The six PV rules default True (const.py 1806-1811); each branch below flips
exactly one to False. Reverse/consolidate/include-lagna default False.

Writes ashtakavarga_options_vectors.json next to this script:
{generated_by, oracle, python_options, samples:[{label, house_list,
options:{branch: {kwargs, bav[8][12], sav[12]}}}]}.
"""
import os
import json
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

try:
    from jhora.horoscope.chart import ashtakavarga as ash_mod
except ImportError as _e:
    sys.exit(f"oracle import failed (from jhora.horoscope.chart import ashtakavarga as ash_mod): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

BRANCHES: dict[str, dict] = {
    "default": {},
    "reverse_ashtakavarga": {"reverse_ashtakavarga": True},
    "consolidate_houses": {"consolidate_houses": True},
    "include_lagna_as_planet": {"include_lagna_as_planet": True},
    "moon_benefic_9_from_moon_false": {"moon_benefic_9_from_moon": False},
    "moon_malefic_9_from_mars_false": {"moon_malefic_9_from_mars": False},
    "moon_benefic_2_from_jupiter_false": {"moon_benefic_2_from_jupiter": False},
    "moon_malefic_12_from_jupiter_false": {"moon_malefic_12_from_jupiter": False},
    "venus_benefic_4_from_mars_false": {"venus_benefic_4_from_mars": False},
    "venus_malefic_5_from_mars_false": {"venus_malefic_5_from_mars": False},
}


def main() -> None:
    src_path = Path(__file__).resolve().parent / "ashtakavarga_vectors.json"
    src = json.loads(src_path.read_text(encoding="utf-8"))

    samples_out = []
    for sample in src["samples"]:
        house_list = sample["house_list"]
        options_out = {}
        for branch, kwargs in BRANCHES.items():
            binna, samudhaya, _prastara = ash_mod.get_ashtaka_varga(house_list, **kwargs)
            options_out[branch] = {
                "kwargs": kwargs,
                "bav": [[int(v) for v in row] for row in binna],
                "sav": [int(v) for v in samudhaya],
            }
        samples_out.append({
            "label": sample["label"],
            "house_list": list(house_list),
            "options": options_out,
        })
        print(f"{sample['label']}: {len(options_out)} branches")

    payload = {
        "generated_by": "gen_ashtakavarga_options_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/jhora/horoscope/chart/ashtakavarga.py "
                  "get_ashtaka_varga (direct call, no app.service)"),
        "python_options": {
            "signature": "get_ashtaka_varga(house_to_planet_list, reverse_ashtakavarga=None, "
                         "consolidate_houses=None, include_lagna_as_planet=None, "
                         "moon_benefic_9_from_moon=None, moon_malefic_9_from_mars=None, "
                         "moon_benefic_2_from_jupiter=None, moon_malefic_12_from_jupiter=None, "
                         "venus_benefic_4_from_mars=None, venus_malefic_5_from_mars=None)",
            "signature_lines": "ashtakavarga.py:34-43",
            "none_defaults": "ashtakavarga.py:53-71 resolve None from jhora.const",
            "const_defaults": "const.py:1800-1811 (reverse/consolidate/include_lagna=False; "
                              "all six p_v_* rules=True)",
            "branches": "each branch flips exactly one kwarg from its default",
            "bav_rows": "0..7 = Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn, Lagna",
            "return": "(binna_ashtaka_varga[8][12], samudhaya_ashtakavarga[12], prastara)",
        },
        "samples": samples_out,
    }

    out_path = Path(__file__).resolve().parent / "ashtakavarga_options_vectors.json"
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {out_path}")


if __name__ == "__main__":
    main()
