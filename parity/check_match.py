"""Exhaustive independent parity for jyotish-match vs Python oracle.

Runs the Rust dump example over all 11,664
(boy_nak, boy_pada, girl_nak, girl_pada) pairs and recomputes the same
lines from app.service.compatibility (North + South) in Python, then
compares the two dumps line-for-line (with SHA-256 of the canonical
joined text). Number formatting: Python '%g' mirrors Rust f64 Display
for the .5-step scores involved (e.g. 1.0 -> "1", 0.5 -> "0.5").

Line format (both sides):
  <bn>,<bp>,<gn>,<gp>|N:<8 koota scores>,<total>|<4 flags 0/1>|S:<8 poruthams 0/1>|<4 flags 0/1>

Exit 0 iff dumps are byte-identical.
"""
import os
import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", r"D:\Astrology\pyjhora-rust"))
ORACLE_DIR = os.environ.get("PYJHORA_DIR", r"D:\Astrology\PyJHora-HF-Space")
KOOTAS = ["varna", "vashya", "gana", "tara", "yoni", "graha_maitri", "bhakoot", "nadi"]
FLAGS = ["mahendra", "vedha", "rajju", "sthree_dheerga"]


def fmt(v):
    return "%g" % float(v)


def flags_str(flags):
    return ",".join("1" if flags[k] else "0" for k in FLAGS)


def oracle_lines():
    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as service
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default D:\\Astrology\\PyJHora-HF-Space)")

    lines = []
    for bn in range(1, 28):
        for bp in range(1, 5):
            for gn in range(1, 28):
                for gp in range(1, 5):
                    north = service.compatibility(bn, bp, gn, gp, "North")
                    south = service.compatibility(bn, bp, gn, gp, "South")
                    scores = [fmt(north["kootas"][k]["score"]) for k in KOOTAS]
                    scores.append(fmt(north["total_score"]))
                    poruthams = [
                        "1" if south["poruthams"][k]["matched"] else "0" for k in KOOTAS
                    ]
                    lines.append(
                        f"{bn},{bp},{gn},{gp}|N:{','.join(scores)}|{flags_str(north['flags'])}"
                        f"|S:{','.join(poruthams)}|{flags_str(south['flags'])}"
                    )
    return lines


def rust_lines():
    proc = subprocess.run(
        ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-match/Cargo.toml",
         "--example", "parity_match"],
        cwd=str(ROOT), capture_output=True, text=True, timeout=1200,
    )
    if proc.returncode != 0:
        print("Rust harness FAILED rc=", proc.returncode)
        print(proc.stderr[-4000:])
        raise SystemExit(2)
    return proc.stdout.splitlines()


def sha(lines):
    return hashlib.sha256(("\n".join(lines) + "\n").encode("utf-8")).hexdigest()


def main():
    print("Running Rust exhaustive dump (11,664 pairs) ...")
    rust = rust_lines()
    print(f"Rust lines: {len(rust)}")
    print("Computing Python oracle dump (23,328 service calls) ...")
    oracle = oracle_lines()
    print(f"Oracle lines: {len(oracle)}")

    rh, oh = sha(rust), sha(oracle)
    print(f"Rust   sha256: {rh}")
    print(f"Oracle sha256: {oh}")
    print(f"Hash equal: {rh == oh}")

    mismatches = []
    for i, (r, o) in enumerate(zip(rust, oracle)):
        if r != o:
            mismatches.append((i, o, r))
    if len(rust) != len(oracle):
        mismatches.append((min(len(rust), len(oracle)),
                           f"<{len(oracle)} oracle lines>", f"<{len(rust)} rust lines>"))
    print(f"Pairs compared: {min(len(rust), len(oracle))} "
          f"(expected 11664); mismatching lines: {len(mismatches)}")
    for i, o, r in mismatches[:5]:
        print(f"  line {i + 1}:\n    oracle: {o}\n    rust:   {r}")
    passed = not mismatches and rh == oh and len(rust) == 11664
    print("RESULT:", "PASS (byte-identical)" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
