"""Independent special-lagna parity check: jyotish-chart vs
special_lagnas_vectors.json (Delhi/Mumbai/Sydney).

Protocol (example `parity_special_lagnas` in crates/jyotish-chart):
  stdin : `SL <jd_ut> <tz_hours> <lat_deg> <lon_deg>`
          (inputs from the recorded JSON sample; harness uses a
          Lahiri/Mean SwissEphemeris, ephe path env JHORA_EPHE_DIR)
  stdout: `SUNRISE <jd_ut>` /
          `LAGNA <KEY> <sign> <sign_degree> <longitude_deg>` (x8) /
          `KARAKA <ids csv>` / `AK <id>` / `KARAKAMSA <sign>` / `END`

Gates:
  - signs exact for HL/GL/BL/VL/PP/SL/IL; BBL sign exempt (see below)
  - degrees: sunrise family (HL/GL/BL) <= 0.05 deg, VL/PP <= 0.1 deg
    (their rate factor 5.0 amplifies the ~1s cross-solver sunrise
    delta five-fold vs HL; measured Sydney VL/PP diff 0.058 deg at
    a 1.17s sunrise delta, hence the time-equivalent bound),
    SL/IL <= 0.01 deg (circular diff)
  - BBL: Python's drik oracle uses the TRUE node body via
    const._RAHU even under Mean profiles, while this harness runs
    a Mean instance — BBL is therefore gated against the
    mean-profile midpoint recomputed from the recorded
    moon/mean-rahu longitudes (<= 0.01 deg) and the delta vs the
    drik oracle value is printed (exempted).
  - sunrise JD diff printed (gate 0.001 d)
  - KARAKA order, AK, KARAKAMSA sign exact

Regeneration: py -3.11 parity/gen_special_lagnas_vectors.py
Exit 0 iff every gated comparison matches.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "special_lagnas_vectors.json"
SUNRISE_FAMILY = ["HL", "GL", "BL", "VL", "PP"]
KEYS = ["HL", "GL", "BL", "VL", "PP", "SL", "IL", "BBL"]


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env.setdefault("JHORA_EPHE_DIR", str(ROOT / "ephe"))
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-chart/Cargo.toml",
             "--example", "parity_special_lagnas"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, s):
        q = f"SL {s['jd_ut']!r} {s['tz_hours']!r} {s['lat_deg']!r} {s['lon_deg']!r}"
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


def mean_profile_bbl(moon_lon, mean_rahu_lon):
    moon_add = 0.0 if moon_lon > mean_rahu_lon else 360.0
    return (0.5 * (mean_rahu_lon + moon_lon + moon_add)) % 360.0


def parse_answer(lines):
    out = {"errs": [], "lagnas": {}}
    for ln in lines:
        if ln.startswith("SUNRISE "):
            out["sunrise_jd_ut"] = float(ln[8:])
        elif ln.startswith("LAGNA "):
            _, key, sign, deg, lon_deg = ln.split()
            out["lagnas"][key] = {"sign": int(sign), "sign_degree": float(deg),
                                  "longitude_deg": float(lon_deg)}
        elif ln.startswith("KARAKA "):
            out["karaka"] = [int(x) for x in ln[7:].split(",")]
        elif ln.startswith("AK "):
            out["ak"] = int(ln[3:])
        elif ln.startswith("KARAKAMSA "):
            out["karakamsa"] = int(ln[10:])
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
    try:
        for s in data["samples"]:
            label = s["label"]
            ans = parse_answer(harness.query(s))
            before = len(mismatches)
            if ans["errs"]:
                mismatches.append(f"{label}: harness errors {ans['errs']}")

            # Sunrise JD (panchanga solver vs drik.sunrise).
            sr_diff_d = None
            if "sunrise_jd_ut" in ans:
                sr_diff_d = abs(ans["sunrise_jd_ut"] - s["sunrise"]["jd_ut"])
                if sr_diff_d > 0.001:
                    mismatches.append(f"{label} SUNRISE: diff {sr_diff_d:.2e} d > 0.001 d")
            else:
                mismatches.append(f"{label} SUNRISE: missing")

            per_key = {}
            for key in KEYS:
                exp = s["special_lagnas"][key]
                got = ans["lagnas"].get(key)
                if got is None:
                    mismatches.append(f"{label} {key}: missing")
                    per_key[key] = "MISSING"
                    continue
                if key == "BBL":
                    # Exempt vs the drik (true-node) oracle; gate vs
                    # the mean-profile midpoint instead.
                    exp_mean = mean_profile_bbl(s["moon_longitude_deg"],
                                                s["mean_rahu_longitude_deg"])
                    d_oracle = circ_diff(got["longitude_deg"], exp["longitude_deg"])
                    d_mean = circ_diff(got["longitude_deg"], exp_mean)
                    exp_mean_sign = int(exp_mean // 30) % 12
                    ok = d_mean <= 0.01 and got["sign"] == exp_mean_sign
                    if not ok:
                        mismatches.append(
                            f"{label} BBL(mean-profile): sign {got['sign']} vs {exp_mean_sign}, "
                            f"lon {got['longitude_deg']} vs {exp_mean} (diff {d_mean:.2e})")
                    per_key[key] = (f"BBL exempt vs drik oracle: delta {d_oracle:.4f} deg "
                                    f"(sign {got['sign']} vs oracle {exp['sign']}); "
                                    f"vs mean-profile midpoint diff {d_mean:.2e} "
                                    f"{'ok' if ok else 'FAIL'}")
                    continue
                tol = 0.1 if key in ("VL", "PP") else (0.05 if key in SUNRISE_FAMILY else 0.01)
                d = circ_diff(got["longitude_deg"], exp["longitude_deg"])
                ok = got["sign"] == exp["sign"] and d <= tol
                if got["sign"] != exp["sign"]:
                    mismatches.append(f"{label} {key}: sign expected {exp['sign']}, got {got['sign']}")
                if d > tol:
                    mismatches.append(f"{label} {key}: lon diff {d:.2e} > {tol}")
                per_key[key] = f"diff {d:.2e} {'ok' if ok else 'FAIL'}"

            if ans.get("karaka") != s["chara_karakas"]:
                mismatches.append(f"{label} KARAKA: expected {s['chara_karakas']}, got {ans.get('karaka')}")
            if ans.get("ak") != s["atmakaraka"]:
                mismatches.append(f"{label} AK: expected {s['atmakaraka']}, got {ans.get('ak')}")
            if ans.get("karakamsa") != s["karakamsa_sign"]:
                mismatches.append(f"{label} KARAKAMSA: expected {s['karakamsa_sign']}, "
                                  f"got {ans.get('karakamsa')}")

            new = len(mismatches) - before
            sr_txt = f"{sr_diff_d*86400:.2f}s" if sr_diff_d is not None else "?"
            print(f"[{label}] {'PASS' if new == 0 else f'FAIL ({new} mismatches)'} "
                  f"sunrise_diff={sr_txt} karaka={'ok' if ans.get('karaka') == s['chara_karakas'] else 'FAIL'} "
                  f"ak={'ok' if ans.get('ak') == s['atmakaraka'] else 'FAIL'} "
                  f"karakamsa={'ok' if ans.get('karakamsa') == s['karakamsa_sign'] else 'FAIL'}")
            for key in KEYS:
                print(f"    {key}: {per_key[key]}")
    finally:
        rc = harness.close()

    print(f"\nharness exit code: {rc}")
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
