# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Host smoke test for the UniFFI adapter. Generate the Python
# bindings first (see ../README.md), copy the native library next to
# them, then:
#
#   python crates/jyotish-ffi/scripts/smoke.py

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GENERATED = os.path.join(HERE, "..", "generated-python")
sys.path.insert(0, GENERATED)

import jyotish_ffi  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
EPHE = os.path.join(ROOT, "ephe")

engine = jyotish_ffi.JyotishEngine(EPHE, "Lahiri", "Mean")
request = {
    "birth_data": {
        "date": "01/01/1990",
        "time": "12:34",
        "city": "Delhi",
        "lat": 28.6139,
        "lon": 77.209,
        "timezone_offset_hours": 5.5,
    },
    "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"},
}

out = json.loads(engine.chart_rasi(json.dumps(request)))
assert out["ascendant"]["degree"] == 355.888558, out["ascendant"]
assert len(out["planetary_table"]) == 9
assert len(out["houses"]) == 12

print(
    json.dumps(
        {
            "version": engine.version(),
            "endpoints": len(engine.endpoints()),
            "ascendant": out["ascendant"],
            "planets": len(out["planetary_table"]),
            "houses": len(out["houses"]),
        },
        indent=2,
    )
)
