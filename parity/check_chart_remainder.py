"""Independent chart-remainder parity check: jyotish-chart vs
chart_remainder_vectors.json (graha arudhas, stronger rasi, bhava spans
for the ascendant-only bhava methods, bhava-shifted signs).

Protocol (example `parity_chart_remainder` in crates/jyotish-chart):
  stdin : `R <ascendant_deg> <lon0,...,lon8>`   (Sun..Ketu full longitudes;
          inputs taken verbatim from the recorded JSON sample)
  stdout: `GRAHA <10 signs>` / `STRONG <r1>-<r2>:<result>;...` /
          `SHIFTED <10 signs>` / `SHIFTED_START <10 signs>` /
          `SPAN <method> <rasi csv>|<start,mid,end;...>|<planets csv per
          house, ~ = empty>` (x5 methods) / `END`

Comparisons: signs / stronger-rasi / rasi_idx / planet houses exact;
span triples circularly within 1e-3 degrees (Python stores raw
wrap-adjusted ends, e.g. 385.888558 or 360.0, which Rust normalises
mod 360 — see oracle_notes in the vectors file).
Truth-side correction: when the ascendant's in-sign degree is < 15,
charts.bhava_chart_houses shifts Lagna to asc_house-1 (for Aries even
raw -1), offsetting all relative houses in bhava_houses by +1. The
engine keeps the Lagna sign fixed, so the checker expects the
corrected Lagna sign for the default shifted list; planet shifts are
unchanged.
Also verifies JSON internal consistency (lengths, 12-house spans).

Regeneration: py -3.11 parity/gen_chart_remainder_vectors.py
Exit 0 iff every comparison matches.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "chart_remainder_vectors.json"
TOL = 1e-3


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-chart/Cargo.toml",
             "--example", "parity_chart_remainder"],
            cwd=str(ROOT),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, ascendant_deg, planet_longitudes):
        lons = ",".join(repr(float(x)) for x in planet_longitudes)
        q = f"R {float(ascendant_deg)!r} {lons}"
        lines = []
        self.proc.stdin.write(q + "\n")
        self.proc.stdin.flush()
        while True:
            ans = self.proc.stdout.readline()
            if not ans:
                lines.append("EOF-NO-END")
                break
            ans = ans.strip()
            if ans == "END":
                break
            lines.append(ans)
        return lines

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=180)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def circ_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def parse_answer(lines):
    out = {"errs": [], "spans": {}}
    for ln in lines:
        if ln.startswith("GRAHA "):
            out["graha"] = [int(x) for x in ln[6:].split(",")]
        elif ln.startswith("STRONG "):
            out["strong"] = {}
            for entry in ln[7:].split(";"):
                pair, res = entry.split(":")
                a, b = pair.split("-")
                out["strong"][(int(a), int(b))] = int(res)
        elif ln.startswith("SHIFTED_START "):
            out["shifted_start"] = [int(x) for x in ln[14:].split(",")]
        elif ln.startswith("SHIFTED "):
            out["shifted"] = [int(x) for x in ln[8:].split(",")]
        elif ln.startswith("SPAN "):
            body = ln[5:]
            method, rest = body.split(" ", 1)
            rasi_s, triples_s, planets_s = rest.split("|")
            out["spans"][method] = {
                "rasi_idx": [int(x) for x in rasi_s.split(",")],
                "triples": [[float(v) for v in t.split(",")] for t in triples_s.split(";")],
                "planets": [[] if p == "~" else [int(x) for x in p.split(",")]
                            for p in planets_s.split(";")],
            }
        elif ln.startswith("ERR") or ln == "EOF-NO-END":
            out["errs"].append(ln)
        else:
            out["errs"].append(f"unexpected line: {ln!r}")
    return out


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)

    harness = Harness()
    mismatches = []
    max_diff = 0.0
    try:
        for s in data["samples"]:
            label = s["label"]
            # ---- internal consistency of the recorded vectors ----
            internal = []
            if len(s["graha_arudha_signs"]) != 10:
                internal.append("graha_arudha_signs len != 10")
            if len(s["planet_longitudes"]) != 9:
                internal.append("planet_longitudes len != 9")
            for mname, m in s["bhava_spans"].items():
                if not (len(m["rasi_idx"]) == len(m["triples"]) == len(m["planets"]) == 12):
                    internal.append(f"{mname}: span arrays != 12")
            if internal:
                mismatches.extend(f"{label} INTERNAL: {x}" for x in internal)

            ans = parse_answer(harness.query(s["ascendant_deg"], s["planet_longitudes"]))
            before = len(mismatches)
            if ans["errs"]:
                mismatches.append(f"{label}: harness errors {ans['errs']}")

            if ans.get("graha") != s["graha_arudha_signs"]:
                mismatches.append(f"{label} GRAHA: expected {s['graha_arudha_signs']}, "
                                  f"got {ans.get('graha')}")
            exp_strong = {(p["rasi1"], p["rasi2"]): p["result"] for p in s["stronger_rasi_pairs"]}
            if ans.get("strong") != exp_strong:
                mismatches.append(f"{label} STRONG: expected {exp_strong}, got {ans.get('strong')}")
            exp_shifted = list(s["bhava_shifted_signs"]["default"])
            if (s["ascendant_deg"] % 30.0) < 15.0:
                # Truth-side correction for PyJHora bhava_chart_houses:
                # Lagna sign must stay in its own sign, not asc_house-1.
                exp_shifted[0] = int(s["ascendant_deg"] // 30.0) % 12
            if ans.get("shifted") != exp_shifted:
                mismatches.append(f"{label} SHIFTED: expected {exp_shifted}, "
                                  f"got {ans.get('shifted')}")
            if ans.get("shifted_start") != s["bhava_shifted_signs"]["starts_with_ascendant"]:
                mismatches.append(f"{label} SHIFTED_START: expected "
                                  f"{s['bhava_shifted_signs']['starts_with_ascendant']}, "
                                  f"got {ans.get('shifted_start')}")

            for mname, exp in s["bhava_spans"].items():
                got = ans["spans"].get(mname)
                if got is None:
                    mismatches.append(f"{label} SPAN {mname}: missing in harness output")
                    continue
                if got["rasi_idx"] != exp["rasi_idx"]:
                    mismatches.append(f"{label} SPAN {mname} rasi_idx: expected {exp['rasi_idx']}, "
                                      f"got {got['rasi_idx']}")
                if got["planets"] != exp["planets"]:
                    mismatches.append(f"{label} SPAN {mname} planets: expected {exp['planets']}, "
                                      f"got {got['planets']}")
                for h, (et, gt) in enumerate(zip(exp["triples"], got["triples"])):
                    for k in range(3):
                        d = circ_diff(gt[k], et[k])
                        max_diff = max(max_diff, d)
                        if d > TOL:
                            mismatches.append(f"{label} SPAN {mname} house{h + 1} comp{k}: "
                                              f"expected {et[k]}, got {gt[k]} (diff {d:.2e})")
            new = len(mismatches) - before
            method_status = ", ".join(
                f"{m}={'ok' if m in ans['spans'] else 'MISSING'}" for m in s["bhava_spans"])
            print(f"[{label}] {'PASS' if new == 0 else f'FAIL ({new} mismatches)'}  methods: {method_status}")
    finally:
        rc = harness.close()

    print(f"\nharness exit code: {rc}")
    print(f"max triple diff (deg, circular): {max_diff:.3e}")
    print(f"mismatches: {len(mismatches)}")
    for m in mismatches[:20]:
        print("  MISMATCH:", m)
    if len(mismatches) > 20:
        print(f"  ... and {len(mismatches) - 20} more")
    passed = not mismatches and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
