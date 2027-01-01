"""Independent Longevity-module parity check vs longevity_vectors.json.

Spawns `cargo run -q -p jyotish-longevity --example parity_longevity`
(real Swiss backend):
  L <jd_ut> <tz> <lat> <lon> <lagna_deg>
    -> CODE / HORA / BALA / ALP / MADH / END
(lagna_deg is passed explicitly — the Ephemeris trait has no ascendant;
values come from the vectors.)

Compares per sample: life-span code+name exact, baladrishta (6) /
alpayu (10) / madhyayu (3) check lists exact, Hora Lagna longitude vs
hora_lagna_raw (sign_idx*30+deg) with diff reported (goal <= 0.05 deg).
Also reports whether any sample triggers the Python alpayu#3 TypeError
path (Moon sign == Mars sign in vector positions).

Exit 0 iff codes/checks exact on all samples and hora diffs <= 0.05 deg.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EPHE_DIR = os.environ.get("EPHE_DIR", os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "jhora", "data", "ephe"))
VECTORS = ROOT / "parity" / "longevity_vectors.json"
NAMES = {0: "Alpayu", 1: "Madhyayu", 2: "Poornayu"}
HORA_TOL = 0.05


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-longevity/Cargo.toml",
             "--example", "parity_longevity"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def query(self, jd_ut, tz, lat, lon, lagna_deg):
        self.proc.stdin.write(f"L {jd_ut!r} {tz!r} {lat!r} {lon!r} {lagna_deg!r}\n")
        self.proc.stdin.flush()
        lines = []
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


def bits(s):
    return [x == "1" for x in s.split(",") if x != ""]


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)

    harness = Harness()
    issues = []
    max_hora = 0.0
    rows = []
    try:
        for s in data["samples"]:
            label = s["label"]
            b = s["birth"]
            lines = harness.query(float(s["jd_ut"]), float(b["timezone_offset_hours"]),
                                  float(b["lat"]), float(b["lon"]), float(s["lagna_deg"]))
            got = {}
            errs = []
            for ln in lines:
                tok = ln.split()
                if not tok:
                    continue
                if tok[0] == "CODE":
                    got["code"] = (int(tok[1]), tok[2])
                elif tok[0] == "HORA":
                    got["hora"] = float(tok[1])
                elif tok[0] == "BALA":
                    got["baladrishta"] = bits(tok[1])
                elif tok[0] == "ALP":
                    got["alpayu"] = bits(tok[1])
                elif tok[0] == "MADH":
                    got["madhyayu"] = bits(tok[1])
                elif tok[0] == "ERR":
                    errs.append(ln)
            if errs:
                issues.append(f"{label}: harness errors {errs}")

            exp_code = int(s["life_span_code"])
            exp_name = NAMES[exp_code]
            code_ok = got.get("code") == (exp_code, exp_name)
            if not code_ok:
                issues.append(f"{label} CODE: expected {(exp_code, exp_name)}, got {got.get('code')}")

            checks_ok = True
            for key in ("baladrishta", "alpayu", "madhyayu"):
                exp_list = [bool(x) for x in s["checks"][key]]
                if got.get(key) != exp_list:
                    issues.append(f"{label} {key}: expected {exp_list}, got {got.get(key)}")
                    checks_ok = False

            si, deg = s["hora_lagna_raw"]
            exp_hora = (int(si) * 30 + float(deg)) % 360.0
            hora_diff = ang_diff(got.get("hora", float("nan")), exp_hora) \
                if "hora" in got else float("nan")
            if hora_diff == hora_diff:
                max_hora = max(max_hora, hora_diff)
            hora_ok = hora_diff <= HORA_TOL
            if not hora_ok:
                issues.append(f"{label} HORA: expected {exp_hora:.6f}, got {got.get('hora')} "
                              f"(diff {hora_diff:.6f} > {HORA_TOL})")

            moon_sign = next(p["sign_idx"] for p in s["positions"] if p["planet"] == "Moon")
            mars_sign = next(p["sign_idx"] for p in s["positions"] if p["planet"] == "Mars")
            trig = moon_sign == mars_sign
            rows.append((label, code_ok, checks_ok, hora_diff, trig,
                         got.get("code"), exp_code))
            print(f"[{label}] code={'PASS' if code_ok else 'FAIL'} "
                  f"checks={'PASS' if checks_ok else 'FAIL'} "
                  f"hora_diff={hora_diff:.6f} deg alpayu3_trigger(Moon==Mars sign)={trig}")
    finally:
        rc = harness.close()

    print(f"\nMAX hora diff: {max_hora:.6f} deg (tol {HORA_TOL})")
    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues:
        print("  ISSUE:", i)
    passed = not issues and rc == 0 and max_hora <= HORA_TOL
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
