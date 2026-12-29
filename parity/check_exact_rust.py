#!/usr/bin/env python3
"""Differential checks for the pure-integer Rust exact functions.

Drives `crates/jyotish-core/examples/exact_dump.rs` (via `cargo run`) and
the compiled Lean reference executable `lean/.lake/build/bin/leanSpecCli`
over the recorded parity vectors plus deterministic fuzz cases:

* all 228 varga entries from `parity/vectors.json` (Rust, Lean, oracle sign)
* all 8 panchanga samples from `parity/panchanga_vectors.json`
  (Rust, Lean, oracle tithi/yoga/karana)
* all 8 vimshottari `balance_ymd` cases from `parity/vimshottari_vectors.json`
  (Rust, Lean, oracle balance_raw)
* event seed lords (12 checks), Vimshottari exact seed/balance, and all
  54 antardhasa option/position orderings
* deterministic fuzz (fixed seed):
  - 500 random longitudes in 0..359999 x factors 2..60,81,108,144,150
  - 500 random sun/moon milli-degree pairs
  - 100 random ordered date pairs within 1900..2100

Exit code 0 iff every check passes. No third-party dependencies.
"""

from __future__ import annotations

import json
import os
import random
import subprocess
import sys
from datetime import date
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEAN_EXE = ROOT / "lean" / ".lake" / "build" / "bin" / "leanSpecCli"
VARGA_FACTORS = [*range(2, 61), 81, 108, 144, 150]
FUZZ_SEED = 20261229


def milli_deg(deg) -> int:
    """Truncate a JSON degree value to milli-degrees (int(deg * 1000))."""
    return int(Decimal(str(deg)) * 1000)


def load(name: str):
    with open(ROOT / "parity" / name, encoding="utf-8") as fh:
        return json.load(fh)


def cargo_env() -> dict[str, str]:
    env = dict(os.environ)
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.is_dir():
        parts = env.get("PATH", "").split(os.pathsep)
        if str(cargo_bin) not in parts:
            env["PATH"] = str(cargo_bin) + os.pathsep + env.get("PATH", "")
    return env


def run_lean(cmds: list[str]) -> list[str]:
    if not LEAN_EXE.exists():
        raise RuntimeError(f"missing Lean executable: {LEAN_EXE}")
    proc = subprocess.run(
        [str(LEAN_EXE)],
        input="\n".join(cmds) + "\nQ\n",
        text=True,
        capture_output=True,
        timeout=300,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Lean CLI exited {proc.returncode}: {proc.stderr.strip()}"
        )
    lines = proc.stdout.splitlines()
    if len(lines) != len(cmds):
        raise RuntimeError(
            f"Lean CLI produced {len(lines)} lines for {len(cmds)} commands "
            f"(stderr: {proc.stderr.strip()!r})"
        )
    return lines


def run_rust(cmds: list[str]) -> list[str]:
    proc = subprocess.run(
        ["cargo", "run", "-q", "-p", "jyotish-core", "--example", "exact_dump"],
        input="\n".join(cmds) + "\n",
        text=True,
        capture_output=True,
        cwd=str(ROOT),
        env=cargo_env(),
        timeout=600,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"cargo run exited {proc.returncode}: {proc.stderr.strip()}"
        )
    lines = proc.stdout.splitlines()
    if len(lines) != len(cmds):
        raise RuntimeError(
            f"Rust exact_dump produced {len(lines)} lines for {len(cmds)} commands "
            f"(stderr: {proc.stderr.strip()!r})"
        )
    return lines


def main() -> int:
    # Each entry: (section, label, command, expected_or_None)
    cases: list[tuple[str, str, str, str | None]] = []

    def add(section: str, label: str, cmd: str, expected: str | None = None) -> None:
        cases.append((section, label, cmd, expected))

    # ---- parity/vectors.json: 228 varga entries ---------------------------
    vectors = load("vectors.json")
    for e in vectors["varga"]:
        lon_milli = milli_deg(e["longitude"])
        factor = int(e["factor"])
        add(
            "varga_vectors",
            f"lon={e['longitude']} factor={factor}",
            f"V {factor} {lon_milli}",
            str(int(e["sign_index"])),
        )

    # ---- panchanga_vectors.json: 8 samples --------------------------------
    pan = load("panchanga_vectors.json")["samples"]
    for s in pan:
        sun_milli = milli_deg(s["sun_lon_deg"])
        moon_milli = milli_deg(s["moon_lon_deg"])
        expected = f"{s['tithi_raw'][0]} {s['yoga_raw'][0]} {s['karana_raw'][0]}"
        add(
            "panchanga_vectors",
            s["label"],
            f"P {sun_milli} {moon_milli}",
            expected,
        )

    # ---- vimshottari_vectors.json: 8 balance_ymd cases ---------------------
    vim = load("vimshottari_vectors.json")["samples"]
    for s in vim:
        d1, m1, y1 = map(int, s["birth"]["date"].split("/"))
        y2, m2, d2 = map(int, s["mahadashas"][1]["start"][:10].split("-"))
        expected = " ".join(str(x) for x in s["balance_raw"])
        add(
            "balance_vectors",
            s["label"],
            f"B {y1} {m1} {d1} {y2} {m2} {d2}",
            expected,
        )

    # ---- deterministic fuzz: varga ----------------------------------------
    rng = random.Random(FUZZ_SEED)
    for i in range(500):
        lon_milli = rng.randrange(360_000)
        for factor in VARGA_FACTORS:
            add(
                "fuzz_varga",
                f"#{i} lon={lon_milli} factor={factor}",
                f"V {factor} {lon_milli}",
            )

    # ---- deterministic fuzz: panchanga ------------------------------------
    for i in range(500):
        sun_milli = rng.randrange(360_000)
        moon_milli = rng.randrange(360_000)
        add(
            "fuzz_panchanga",
            f"#{i} sun={sun_milli} moon={moon_milli}",
            f"P {sun_milli} {moon_milli}",
        )

    # ---- deterministic fuzz: balance_ymd ----------------------------------
    start_ord = date(1900, 1, 1).toordinal()
    end_ord = date(2100, 12, 31).toordinal()
    for i in range(100):
        a = rng.randint(start_ord, end_ord)
        b = rng.randint(start_ord, end_ord)
        if a > b:
            a, b = b, a
        d1 = date.fromordinal(a)
        d2 = date.fromordinal(b)
        add(
            "fuzz_balance",
            f"#{i} {d1.isoformat()}..{d2.isoformat()}",
            f"B {d1.year} {d1.month} {d1.day} {d2.year} {d2.month} {d2.day}",
        )

    # ---- exact dasha/event coverage ---------------------------------------
    graha = load("graha_dasha_vectors.json")["systems"]
    pan_by_label = {s["label"]: s for s in pan}
    event_systems = {
        "Tithi Ashtottari": (0, "tithi"),
        "Tithi Yogini": (0, "tithi"),
        "Karana Chathuraseethi": (1, "karana"),
        "Yoga Vimsottari": (2, "yoga"),
    }
    planet_id = {n: i for i, n in enumerate(
        ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
    )}
    for system, (kind, field) in event_systems.items():
        for label, entry in graha[system].items():
            idx = pan_by_label[label][f"{field}_raw"][0]
            expected = str(planet_id[entry["periods"][0]["lord"]])
            add("event_seed", f"{system} {label}", f"E {kind} {idx}", expected)
    for sample in pan:
        moon_milli = milli_deg(sample["moon_lon_deg"])
        add("vimshottari_exact", sample["label"], f"D 0 {moon_milli}")
    for opt in range(1, 7):
        for md in range(9):
            add("antardhasa_exact", f"opt={opt} md={md}", f"A {opt} {md}")
    for i in range(200):
        moon_milli = rng.randrange(360_000)
        add("fuzz_vimshottari", f"#{i} moon={moon_milli}", f"D 0 {moon_milli}")

    # ---- run both implementations ----------------------------------------
    cmds = [c[2] for c in cases]
    try:
        rust_out = run_rust(cmds)
        lean_out = run_lean(cmds)
    except Exception as exc:  # noqa: BLE001 - report harness failures cleanly
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2

    counts: dict[str, list[int]] = {}
    shown = 0
    max_shown = 50
    for (section, label, cmd, expected), got_rust, got_lean in zip(
        cases, rust_out, lean_out
    ):
        counts.setdefault(section, [0, 0])
        ok = got_rust == got_lean and (expected is None or got_rust == expected)
        counts[section][0 if ok else 1] += 1
        if not ok:
            if shown < max_shown:
                exp_desc = expected if expected is not None else "(rust==lean)"
                print(
                    f"FAIL [{section}] {label}: cmd={cmd!r} "
                    f"rust={got_rust!r} lean={got_lean!r} expected={exp_desc!r}"
                )
            shown += 1

    total_ok = sum(v[0] for v in counts.values())
    total_fail = sum(v[1] for v in counts.values())
    print("\nExact Rust differential summary:")
    for name, (ok, fail) in counts.items():
        print(f"  {name:20s} {ok:5d} passed, {fail} failed")
    print(f"  {'TOTAL':20s} {total_ok:5d} passed, {total_fail} failed")
    if shown > max_shown:
        print(f"  ({shown - max_shown} additional failure(s) suppressed)")
    return 0 if total_fail == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
