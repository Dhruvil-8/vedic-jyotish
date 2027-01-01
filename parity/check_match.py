"""Exhaustive independent parity for jyotish-match vs PyJHora oracle
with the documented classical corrections applied (see docs/ACCURACY.md
item 38: South varna/nadi, neck-aaroga rajju, Pushya gana, 13-pair
Vedha, and North Bhakoot girl-Aquarius/boy-Cancer).

Runs the Rust dump example over all 11,664
(boy_nak, boy_pada, girl_nak, girl_pada) pairs and computes the same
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

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
KOOTAS = ["varna", "vashya", "gana", "tara", "yoni", "graha_maitri", "bhakoot", "nadi"]
FLAGS = ["mahendra", "vedha", "rajju", "sthree_dheerga"]


def fmt(v):
    return "%g" % float(v)


def flags_str(flags):
    return ",".join("1" if flags[k] else "0" for k in FLAGS)


VEDHA_PAIRS = {
    (1, 18), (2, 17), (3, 16), (4, 15), (5, 23), (6, 22), (7, 21),
    (8, 20), (9, 19), (10, 27), (11, 26), (12, 25), (13, 24),
}
GANAS_SOUTH_DEVA = {1, 5, 7, 8, 13, 15, 17, 22, 27}
GANAS_SOUTH_MANUSHYA = {2, 4, 6, 11, 12, 20, 21, 25, 26}
GANAS_SOUTH_RAKSHASA = {3, 9, 10, 14, 16, 18, 19, 23, 24}
NADI_INDICES = [0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2]
AAROGA_SOUTH = {4, 13, 22, 1, 10, 19, 2, 11, 20, 3, 12, 21}
RAJJU_GROUPS = [
    {5, 14, 23}, {4, 6, 13, 15, 22, 24}, {3, 7, 12, 16, 21, 25},
    {2, 8, 11, 17, 20, 26}, {1, 9, 10, 18, 19, 27},
]


def raasi_from_nakpada(nak, pada):
    return ((nak - 1) * 4 + (pada - 1)) // 9 + 1


def oracle_lines():
    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as service
        from jhora.horoscope.match import compatibility as compat_mod
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py 3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    # Explicit truth-side corrections applied to the raw PyJHora output
    # (see docs/ACCURACY.md items 38): Bhakoot Aquarius-girl/Cancer-boy,
    # 13-pair Vedha, South classical varna/nadi, Pushya-only-Deva gana,
    # and [4,13,22] neck-aaroga rajju.
    def corrected_north(bn, bp, gn, gp, north):
        scores = [float(north["kootas"][k]["score"]) for k in KOOTAS]
        total = float(north["total_score"])
        girl_raasi = raasi_from_nakpada(gn, gp)
        boy_raasi = raasi_from_nakpada(bn, bp)
        if girl_raasi == 11 and boy_raasi == 4 and scores[6] == 7.0:
            scores[6] = 0.0
            total -= 7.0
        flags = dict(north["flags"])
        flags["vedha"] = not ((bn, gn) in VEDHA_PAIRS or (gn, bn) in VEDHA_PAIRS)
        return scores, total, flags

    def corrected_south(bn, gn, bp, gp, south, compat):
        por = {k: bool(south["poruthams"][k]["matched"]) for k in KOOTAS}
        girl_raasi = raasi_from_nakpada(gn, gp)
        boy_raasi = raasi_from_nakpada(bn, bp)
        boy_varna = compat.vasiya_raasi_list[boy_raasi - 1]
        girl_varna = compat.vasiya_raasi_list[girl_raasi - 1]
        por["varna"] = compat.VarnaArray[girl_varna][boy_varna] == 1
        por["nadi"] = compat.NadiArray[NADI_INDICES[bn - 1]][NADI_INDICES[gn - 1]] == 8
        por["gana"] = (
            (bn in GANAS_SOUTH_DEVA and gn in GANAS_SOUTH_DEVA)
            or (bn in GANAS_SOUTH_MANUSHYA and gn in GANAS_SOUTH_MANUSHYA)
            or (bn in GANAS_SOUTH_DEVA and gn in GANAS_SOUTH_MANUSHYA)
            or (bn in GANAS_SOUTH_MANUSHYA and gn in GANAS_SOUTH_DEVA)
            or (bn in GANAS_SOUTH_RAKSHASA and gn in GANAS_SOUTH_RAKSHASA and gn > 14)
        )
        flags = dict(south["flags"])
        boy_aar = bn in AAROGA_SOUTH
        girl_aar = gn in AAROGA_SOUTH
        if (boy_aar and not girl_aar) or (girl_aar and not boy_aar):
            flags["rajju"] = True
        else:
            same_group = any(bn in g and gn in g for g in RAJJU_GROUPS)
            flags["rajju"] = not same_group
        return por, flags

    lines = []
    for bn in range(1, 28):
        for bp in range(1, 5):
            for gn in range(1, 28):
                for gp in range(1, 5):
                    north = service.compatibility(bn, bp, gn, gp, "North")
                    south = service.compatibility(bn, bp, gn, gp, "South")
                    nscores, ntotal, nflags = corrected_north(bn, bp, gn, gp, north)
                    nparts = [fmt(v) for v in nscores] + [fmt(ntotal)]
                    spor, sflags = corrected_south(bn, gn, bp, gp, south, compat_mod)
                    poruthams = ["1" if spor[k] else "0" for k in KOOTAS]
                    lines.append(
                        f"{bn},{bp},{gn},{gp}|N:{','.join(nparts)}|{flags_str(nflags)}"
                        f"|S:{','.join(poruthams)}|{flags_str(sflags)}"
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
    print("RESULT:", "PASS (classical-corrected oracle byte-identical)" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
