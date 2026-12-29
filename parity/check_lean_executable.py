#!/usr/bin/env python3
"""Differential checks for the verified Lean reference executable.

Builds `lean/` (unless SKIP_LEAN_BUILD=1) and drives the single-file Lean
executable (`lean/.lake/build/bin/leanSpecCli`) over the recorded parity
artifacts:

* `parity/vectors.json`           -- all 228 varga entries and 12 nakshatra
                                     milli entries
* `parity/panchanga_vectors.json` -- tithi/yoga/karana, nakshatra, and JDN
                                     for all 8 birth samples
* `parity/vimshottari_vectors.json` -- `balance_ymd` (8 samples) and seed
                                     lord (8 samples)
* `parity/graha_dasha_vectors.json` -- seed lord for the 10 other formalized
                                     graha dasha families on the 3 recorded
                                     samples, plus Tithi Ashtottari/Tithi
                                     Yogini/Karana Chathuraaseethi/Yoga
                                     Vimsottari event-seed lords
* Antardhasa options 1..6 x 9 parent positions against the Rust ordering
* Optional Rust direct varga cross-check when the `parity_dump` example
  binary is already built (factors 2..144). D150 is handled by chart_ext,
  not `varga_sign`, and exact f64-vs-rational boundary cases for factor 150
  are intentionally outside that comparison.

Exit code 0 iff every check passes.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from datetime import date
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEAN_DIR = ROOT / "lean"
EXE = LEAN_DIR / ".lake" / "build" / "bin" / "leanSpecCli"
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
PLANET_ID = {name: i for i, name in enumerate(PLANETS)}

GRAHA_SYSTEM_TO_KIND = {
    "Ashtottari": 2,
    "Yogini": 1,
    "Shodasottari": 3,
    "Dwadasottari": 4,
    "Panchottari": 5,
    "Chaturaseeti": 6,
    "Shashtisama": 7,
    "Satabdika": 8,
    "Dwisaptati": 9,
    "Shattrimsa": 10,
}


def milli_deg(deg) -> int:
    """Truncate a JSON degree value to milli-degrees (int(deg * 1000))."""
    return int(Decimal(str(deg)) * 1000)


def load(name: str):
    with open(ROOT / "parity" / name, encoding="utf-8") as fh:
        return json.load(fh)


def ensure_built() -> None:
    if os.environ.get("SKIP_LEAN_BUILD") == "1" and EXE.exists():
        return
    env = dict(os.environ)
    elan_bin = Path.home() / ".elan" / "bin"
    if elan_bin.is_dir():
        env["PATH"] = str(elan_bin) + os.pathsep + env.get("PATH", "")
    subprocess.run(["lake", "build"], cwd=str(LEAN_DIR), env=env, check=True)


def cargo_env() -> dict[str, str]:
    env = dict(os.environ)
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.is_dir():
        parts = env.get("PATH", "").split(os.pathsep)
        if str(cargo_bin) not in parts:
            env["PATH"] = str(cargo_bin) + os.pathsep + env.get("PATH", "")
    return env


def run_commands(cmds: list[str]) -> list[str]:
    proc = subprocess.run(
        [str(EXE)],
        input="\n".join(cmds) + "\nQ\n",
        text=True,
        capture_output=True,
        check=True,
    )
    lines = proc.stdout.splitlines()
    if len(lines) != len(cmds):
        raise RuntimeError(f"expected {len(cmds)} output lines, got {len(lines)}")
    return lines


def main() -> int:
    ensure_built()

    cmds: list[str] = []
    # Each check: [section, label, expected_str_or_None, extra]
    checks: list[list] = []

    def add(cmd: str, exp: str | None, label: str, section: str, extra=None) -> None:
        cmds.append(cmd)
        checks.append([section, label, exp, extra])

    # ---- vectors.json: varga + nakshatra milli ----------------------------
    vectors = load("vectors.json")
    for e in vectors["varga"]:
        lon, factor = e["longitude"], int(e["factor"])
        add(f"V {factor} {milli_deg(lon)}", str(int(e["sign_index"])),
            f"varga lon={lon} factor={factor}", "varga_vectors")
    for e in vectors["nakshatra"]:
        lon = e["longitude"]
        m = e["milli"]
        exp = f"{m['pada_idx_milli']} {m['nak_idx_milli']} {m['pada_num']}"
        add(f"N {milli_deg(lon)}", exp, f"nakshatra lon={lon}", "nakshatra_vectors")

    # ---- panchanga_vectors.json ------------------------------------------
    pan = load("panchanga_vectors.json")["samples"]
    pan_by_label = {s["label"]: s for s in pan}
    for s in pan:
        sun_m = milli_deg(s["sun_lon_deg"])
        moon_m = milli_deg(s["moon_lon_deg"])
        exp = f"{s['tithi_raw'][0]} {s['yoga_raw'][0]} {s['karana_raw'][0]}"
        add(f"P {sun_m} {moon_m}", exp, f"panchanga {s['label']}", "panchanga_vectors")
        nak1, pada = s["nakshatra_raw"][0], s["nakshatra_raw"][1]
        pada_idx = (nak1 - 1) * 4 + (pada - 1)
        add(f"N {moon_m}", f"{pada_idx} {nak1 - 1} {pada}",
            f"panchanga nakshatra {s['label']}", "panchanga_nakshatra")
        d, m, y = map(int, s["birth"]["date"].split("/"))
        jdn = date(y, m, d).toordinal() + 1721425
        add(f"J {y} {m} {d}", str(jdn), f"JDN {s['label']} {y}-{m}-{d}", "julian_day")

    # ---- vimshottari_vectors.json: balance_ymd + seed lord ----------------
    vim = load("vimshottari_vectors.json")["samples"]
    for s in vim:
        d, m, y = map(int, s["birth"]["date"].split("/"))
        y2, m2, d2 = map(int, s["mahadashas"][1]["start"][:10].split("-"))
        bal = " ".join(str(x) for x in s["balance_raw"])
        add(f"B {y} {m} {d} {y2} {m2} {d2}", bal, f"balance_ymd {s['label']}", "balance_ymd")
        moon_m = milli_deg(pan_by_label[s["label"]]["moon_lon_deg"])
        lord_id = PLANET_ID[s["mahadashas"][0]["lord"]]
        add(f"D 0 {moon_m}", None, f"vimshottari seed {s['label']}", "dasha_seed",
            extra=lord_id)

    # ---- graha_dasha_vectors.json: seed lords for 10 families -------------
    graha = load("graha_dasha_vectors.json")["systems"]
    for system, kind in GRAHA_SYSTEM_TO_KIND.items():
        for label, entry in graha[system].items():
            moon_m = milli_deg(pan_by_label[label]["moon_lon_deg"])
            lord_id = PLANET_ID[entry["periods"][0]["lord"]]
            add(f"D {kind} {moon_m}", None, f"{system} seed {label}", "dasha_seed",
                extra=lord_id)

    # ---- event-seeded families: Tithi / Karana / Yoga ----------------------
    event_systems = {
        "Tithi Ashtottari": (0, "tithi"),
        "Tithi Yogini": (0, "tithi"),
        "Karana Chathuraseethi": (1, "karana"),
        "Yoga Vimsottari": (2, "yoga"),
    }
    for system, (kind, field) in event_systems.items():
        for label, entry in graha[system].items():
            idx = pan_by_label[label][f"{field}_raw"][0]
            lord_id = PLANET_ID[entry["periods"][0]["lord"]]
            add(f"E {kind} {idx}", str(lord_id), f"{system} seed {label}",
                "event_dasha_seed")

    # ---- applicability gating (house-owner strength cascade) --------------
    applicability_cases = [
        ("Delhi-1990-stub",
         [256889, 306782, 226144, 272007, 71452, 282527, 261920, 294725,
          114725, 355888], "000000000"),
        ("Chennai-demo",
         [231565, 186959, 145540, 249936, 265828, 203717, 336807, 160554,
          340554, 292446], "110000000"),
    ]
    for label, lons, bits in applicability_cases:
        add("G " + " ".join(str(x) for x in lons), bits,
            f"applicability {label}", "applicability")

    # ---- antardhasa options 1..6 x mdPos 0..8 -----------------------------
    for opt in range(1, 7):
        shift = 1 if opt in (3, 4) else (8 if opt in (5, 6) else 0)
        step = 1 if opt in (1, 3, 5) else 8
        for md in range(9):
            seq = [str((md + shift + step * i) % 9) for i in range(9)]
            add(f"A {opt} {md}", " ".join(seq), f"antardhasa opt={opt} md={md}",
                "antardhasa")

    # ---- execute and compare ---------------------------------------------
    outputs = run_commands(cmds)
    counts: dict[str, list[int]] = {}
    for got, (section, label, exp, extra) in zip(outputs, checks):
        counts.setdefault(section, [0, 0])
        if section == "dasha_seed":
            parts = got.split()
            ok = len(parts) == 2 and parts[0] == str(extra)
            if ok:
                try:
                    bal = int(parts[1])
                    ok = 0 <= bal <= 30000
                except ValueError:
                    ok = False
            expected_desc = f"lord={extra} balance<=30000"
        else:
            ok = got == exp
            expected_desc = exp
        counts[section][0 if ok else 1] += 1
        if not ok:
            print(f"FAIL [{section}] {label}: expected {expected_desc!r}, got {got!r}")

    # ---- optional direct Rust varga cross-check ---------------------------
    rust_src = ROOT / "crates" / "jyotish-core" / "examples" / "parity_dump.rs"
    if rust_src.exists():
        rust_factors = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30,
                        40, 45, 60, 81, 108, 144]
        lon_millis = [0, 1, 1000, 13333, 16889, 16890, 22828, 29999, 30000, 59999,
                      90000, 180000, 256889, 306782, 355888, 359999]
        # Select the jyotish-core example explicitly: the workspace also has a
        # panchanga example named `parity_dump`, so the bare path can be a
        # different binary depending on which crate was built last.
        proc = subprocess.Popen(
            ["cargo", "run", "-q", "-p", "jyotish-core", "--example", "parity_dump"],
            cwd=str(ROOT), env=cargo_env(),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            text=True, bufsize=1,
        )
        sub_cmds: list[str] = []
        rust_exp: list[tuple[str, str]] = []
        for lm in lon_millis:
            for f in rust_factors:
                proc.stdin.write(f"V {lm / 1000.0} {f}\n")
                proc.stdin.flush()
                ans = proc.stdout.readline().strip().split()
                rust_exp.append((f"{f} {lm}", ans[0]))
                sub_cmds.append(f"V {f} {lm}")
        proc.stdin.close()
        proc.wait(timeout=120)
        sub_out = run_commands(sub_cmds)
        ok_count = 0
        for (desc, exp), got in zip(rust_exp, sub_out):
            if got == exp:
                ok_count += 1
            else:
                print(f"FAIL [rust_varga] V {desc}: rust={exp}, lean={got}")
        counts["rust_varga"] = [ok_count, len(rust_exp) - ok_count]
    else:
        print("NOTE: Rust parity_dump source absent; skipped direct Rust varga cross-check")

    total_ok = sum(v[0] for v in counts.values())
    total_fail = sum(v[1] for v in counts.values())
    print("\nLean executable differential summary:")
    for name, (ok, fail) in counts.items():
        print(f"  {name:21s} {ok:5d} passed, {fail} failed")
    print(f"  {'TOTAL':21s} {total_ok:5d} passed, {total_fail} failed")
    return 0 if total_fail == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
