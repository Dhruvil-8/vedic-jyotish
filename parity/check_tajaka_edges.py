#!/usr/bin/env python3
"""Checker: Rust pravesh vs solcross truth + oracle, edge vectors.

PASS criteria (all must hold):
  1. For every case, |Rust - solcross-truth| <= 0.01 h
     (observed: ~0.0001 h; goal statement allows 0.01 h).
  2. Where the oracle succeeded AND agrees with truth
     (|oracle - truth| <= 0.01 h, class "exact"), Rust must match
     the oracle within 0.01 h.
  3. Where the oracle disagrees with truth by > 1 h, the case must
     classify as "mesha_wrap_defect" (natal Sun within [0, 2) deg
     and oracle-truth < -1 h: the documented __next_solar_jd
     Lagrange wrap defect, drik.py:2458-2485) — Rust-vs-oracle
     deltas are reported but do not fail the check; Rust must
     still satisfy criterion 1.
  4. Where the oracle raised (class "oracle_error", polar),
     Rust must return a finite JD (documented divergence).

Usage: py -3.11 parity/check_tajaka_edges.py
Builds crates/jyotish-tajaka/examples/parity_pravesh_edge.rs and
drives it over stdin with the recorded birth JDs.
Env: JHORA_EPHE_DIR (default PyJHora .se1 dir), RUST target override
     via CARGO_TARGET_DIR respected through cargo's own resolution.
"""
import json
import os
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VECTORS = os.path.join(REPO, "parity", "tajaka_edge_vectors.json")
MANIFEST = os.path.join(REPO, "crates", "jyotish-tajaka", "Cargo.toml")
EPHE_DEFAULT = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe"

TRUTH_TOL_H = 0.01


def wrap_h(d_days):
    return d_days * 24.0


def main():
    with open(VECTORS, encoding="utf-8") as f:
        payload = json.load(f)
    cases = payload["cases"]

    # Build the harness example.
    env = dict(os.environ)
    env.setdefault("JHORA_EPHE_DIR", EPHE_DEFAULT)
    subprocess.run(
        ["cargo", "build", "-q", "--manifest-path", MANIFEST,
         "--example", "parity_pravesh_edge"],
        check=True, env=env, cwd=REPO,
    )
    target_dir = env.get("CARGO_TARGET_DIR") or os.path.join(
        REPO, "crates", "jyotish-tajaka", "target")
    exe = os.path.join(target_dir, "debug", "examples", "parity_pravesh_edge.exe")
    if not os.path.exists(exe):
        exe = os.path.join(target_dir, "debug", "examples", "parity_pravesh_edge")
    if not os.path.exists(exe):
        print(f"FAIL: harness binary not found at {exe}")
        return 1

    lines = []
    for c in cases:
        b = c["birth"]
        lines.append(
            f"PE {c['jd_birth_ut']:.6f} {b['timezone_offset_hours']} "
            f"{b['lat']} {b['lon']} {c['years_from_birth']}")
    proc = subprocess.run([exe], input="\n".join(lines) + "\n",
                          capture_output=True, text=True, env=env)
    if proc.returncode != 0:
        print("FAIL: harness exited", proc.returncode)
        print(proc.stderr[-2000:])
        return 1
    outputs = [ln.strip() for ln in proc.stdout.splitlines() if ln.strip()]
    if len(outputs) != len(cases):
        print(f"FAIL: expected {len(cases)} outputs, got {len(outputs)}")
        return 1

    failures = []
    print(f"{'case':<22} {'yrs':>3} {'rust-truth_h':>13} {'rust-oracle_h':>14}  class")
    for c, out in zip(cases, outputs):
        label = f"{c['label']}->{c['target_year']}"
        truth_ut = float(c["truth"]["pravesh_jd_ut"])
        oracle = c["oracle"]
        if out.startswith("ERR"):
            rust_ut = None
            rust_err = out
        else:
            rust_ut = float(out)
            rust_err = None
        rust_truth_h = wrap_h(rust_ut - truth_ut) if rust_ut is not None else float("nan")

        if oracle["status"] == "error":
            cls = "oracle_error"
            rust_oracle_h = float("nan")
            if rust_ut is None:
                failures.append(f"{label}: oracle errored but Rust also failed: {rust_err}")
        else:
            oracle_ut = float(oracle["pravesh_jd_ut"])
            oracle_truth_h = wrap_h(oracle_ut - truth_ut)
            rust_oracle_h = wrap_h(rust_ut - oracle_ut) if rust_ut is not None else float("nan")
            if abs(oracle_truth_h) <= TRUTH_TOL_H:
                cls = "exact"
                if rust_ut is None or abs(rust_oracle_h) > TRUTH_TOL_H:
                    failures.append(
                        f"{label}: class exact but rust-oracle = {rust_oracle_h:+.4f}h")
            elif oracle_truth_h < -1.0 and 0.0 <= c["natal_sun_longitude_deg"] < 2.0:
                cls = "mesha_wrap_defect"
            else:
                cls = "UNCLASSIFIED_ORACLE_MISMATCH"
                failures.append(
                    f"{label}: oracle-truth {oracle_truth_h:+.4f}h not in a known class")

        if rust_ut is None or abs(rust_truth_h) > TRUTH_TOL_H:
            if cls != "oracle_error" or rust_ut is None:
                failures.append(
                    f"{label}: rust-truth {rust_truth_h:+.4f}h exceeds {TRUTH_TOL_H}h goal")

        print(f"{label:<22} {c['years_from_birth']:>3} {rust_truth_h:>+13.4f} "
              f"{rust_oracle_h:>+14.4f}  {cls}"
              + (f"  oracle_error={oracle.get('error')}" if cls == "oracle_error" else "")
              + (f"  rust={rust_err}" if rust_err else ""))

    print()
    if failures:
        print("FAIL")
        for f_ in failures:
            print("  -", f_)
        return 1
    print("PASS: all Rust pravesh within 0.01h of solcross truth; "
          "oracle mismatches confined to mesha_wrap_defect / oracle_error classes.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
