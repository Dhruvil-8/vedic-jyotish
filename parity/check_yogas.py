"""Independent Yogas-module parity check: jyotish-yogas vs yoga_vectors.json
(Ava-Saha) and vs live Python oracle (classical detectors).

Rust side: `cargo run -q --manifest-path crates/jyotish-yogas/Cargo.toml
--example parity_yoga`:
  Y <sun_lon> <moon_lon>  -> YOGI/AVAYOGI structured lines, SAHAYOGI, TEXT
  C <lagna_sign> + 9 lines "<planet> <sign_idx> <degree>"
                          -> YOGA <name> <planets> per detection

Ava-Saha: expected Yogi = (Moon+Sun+93.33333333333333)%360,
Avayogi = (Yogi+186.66666666666666)%360 (from vector Sun/Moon positions);
sign/nakshatra/pada/lord and the full text block (glyph-stripped oracle)
compared exactly; longitude tolerance 1e-4 deg vs formula values.

Classical: oracle = jhora.horoscope.chart.yoga *_from_planet_positions
called DIRECTLY per ported key with const.natural_benefics reset before
every call (fresh-call semantics — the Python checkers mutate that global
list). Secondary: yoga.get_yoga_details(jd_local, place, 1) once per
sample (jd_place variants + in-call mutation), ported-set intersection
reported for information. PASS gate = fresh-call equality per sample.

Exit 0 iff Ava-Saha exact (within tol) and fresh-call classical sets equal.
"""
import os
import copy
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "yoga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
SIGN_NAMES = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra",
              "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"]
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
ORACLE_PLANET = {"Kethu": "Ketu", "Raagu": "Rahu"}
PORTED = ["vesi_yoga", "vosi_yoga", "ubhayachara_yoga", "nipuna_yoga",
          "sunaphaa_yoga", "anaphaa_yoga", "duradhara_yoga", "kemadruma_yoga",
          "chandra_mangala_yoga", "adhi_yoga", "ruchaka_yoga", "bhadra_yoga",
          "sasa_yoga", "maalavya_yoga", "hamsa_yoga", "rajju_yoga", "musala_yoga",
          "nala_yoga", "srik_yoga", "maalaa_yoga", "sarpa_yoga", "gadaa_yoga",
          "sakata_yoga", "vihanga_yoga", "sringaataka_yoga", "hala_yoga",
          "vajra_yoga", "yava_yoga", "kamala_yoga", "vaapi_yoga", "yoopa_yoga",
          "sara_yoga", "ishu_yoga", "sakti_yoga", "danda_yoga", "nav_yoga",
          "naukaa_yoga", "koota_yoga", "chatra_yoga", "chaapa_yoga",
          "ardha_chandra_yoga", "chakra_yoga", "samudra_yoga", "veenaa_yoga",
          "daama_yoga", "paasa_yoga", "kedaara_yoga", "soola_yoga", "subha_yoga",
          "asubha_yoga", "guru_mangala_yoga", "amala_yoga", "parvata_yoga"]
YOGI_OFF = 93.33333333333333
AVAYOGI_OFF = 186.66666666666666


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def strip_glyphs(s):
    return "".join(ch for ch in s if ord(ch) < 128 or ch in "°’")


def nak_pada(lon):
    """Mirror jyotish_core::nakshatra_pada float algorithm."""
    lon = lon % 360.0
    span = 360.0 / 27.0
    pada_span = span / 4.0
    raw = int(lon // span)
    within = lon - raw * span
    pada = int(within // pada_span) + 1
    return raw % 27, max(1, min(4, pada))


def parse_oracle_text(text):
    """Parse the oracle Ava-Saha text block (glyphs stripped)."""
    t = strip_glyphs(text)

    def point(kind):
        m = re.search(kind + r" Raasi:(\w+) Longitude:(\d+)°\s*(\d+)’\s*(\d+)\"", t)
        nak = re.search(kind + r" Nakshatram:(\w+)", t)
        pl = re.search(kind + r" planet:(\w+)", t)
        if not m:
            return None
        sign_idx = SIGN_NAMES.index(m.group(1))
        deg = int(m.group(2)) + int(m.group(3)) / 60 + int(m.group(4)) / 3600
        return {
            "sign_idx": sign_idx, "sign_name": m.group(1), "deg": deg,
            "lon": sign_idx * 30 + deg,
            "nak_oracle": nak.group(1) if nak else None,
            "planet": ORACLE_PLANET.get(pl.group(1), pl.group(1)) if pl else None,
        }

    sah = re.search(r"Sahayogi planet:(\w+)", t)
    return {"yogi": point("Yogi"), "avayogi": point("Avayogi"),
            "sahayogi": ORACLE_PLANET.get(sah.group(1), sah.group(1)) if sah else None,
            "stripped": t}


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-yogas/Cargo.toml",
             "--example", "parity_yoga"],
            cwd=str(ROOT),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def _read_until_end(self):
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

    def query_y(self, sun_lon, moon_lon):
        self.proc.stdin.write(f"Y {sun_lon!r} {moon_lon!r}\n")
        self.proc.stdin.flush()
        return self._read_until_end()

    def query_c(self, lagna_sign, planets9):
        self.proc.stdin.write(f"C {lagna_sign}\n")
        for pid, sign_idx, deg in planets9:
            self.proc.stdin.write(f"{pid} {sign_idx} {deg!r}\n")
        self.proc.stdin.flush()
        return self._read_until_end()

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def parse_kv(line):
    out = {}
    for tok in line.split()[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            out[k] = v
    return out


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)
    samples = data["samples"]
    profile = data.get("profile") or {"ayanamsa": "Lahiri", "node_type": "Mean"}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora import const as jconst
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora import const as jconst): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.horoscope.chart import yoga as yoga_mod
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.horoscope.chart import yoga as yoga_mod): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    harness = Harness()
    issues = []
    max_yogi_diff = 0.0
    max_avayogi_diff = 0.0
    try:
        for s in samples:
            label = s["label"]
            pos = {e[0]: e[1] for e in s["positions"]}
            sun_lon = pos[0][0] * 30 + pos[0][1]
            moon_lon = pos[1][0] * 30 + pos[1][1]
            lagna_sign = int(float(s["lagna_deg"]) // 30) % 12
            planets9 = [(int(e[0]), int(e[1][0]), float(e[1][1]))
                        for e in s["positions"] if e[0] != "L"]

            exp_yogi_lon = (moon_lon + sun_lon + YOGI_OFF) % 360.0
            exp_avayogi_lon = (exp_yogi_lon + AVAYOGI_OFF) % 360.0
            oracle_text = s["yogas_engine_raw"]["Yogi, Avayogi, Sahayogi"]
            exp = parse_oracle_text(oracle_text)

            lines = harness.query_y(sun_lon, moon_lon)
            got = {}
            text_line = None
            for ln in lines:
                if ln.startswith("YOGI "):
                    got["yogi"] = parse_kv(ln)
                elif ln.startswith("AVAYOGI "):
                    got["avayogi"] = parse_kv(ln)
                elif ln.startswith("SAHAYOGI "):
                    got["sahayogi"] = ln.split()[1]
                elif ln.startswith("TEXT "):
                    text_line = ln[5:]
                elif ln.startswith("ERR"):
                    issues.append(f"{label}: harness Y error {ln}")
            if "yogi" not in got:
                issues.append(f"{label}: no YOGI line in {lines}")
                continue

            ok = True
            for kind, exp_lon in (("yogi", exp_yogi_lon), ("avayogi", exp_avayogi_lon)):
                g = got[kind]
                lon = float(g["lon"])
                d = ang_diff(lon, exp_lon)
                if kind == "yogi":
                    max_yogi_diff = max(max_yogi_diff, d)
                else:
                    max_avayogi_diff = max(max_avayogi_diff, d)
                if d > 1e-4:
                    issues.append(f"{label} {kind} lon: expected {exp_lon:.6f}, got {lon:.6f} (diff {d:.2e})")
                    ok = False
                # sign / nak / pada / lord vs oracle text + formula
                nak_idx, pada = nak_pada(exp_lon)
                e = exp[kind]
                checks = [
                    ("sign_idx", str(e["sign_idx"]), g.get("sign")),
                    ("nak_idx", str(nak_idx), g.get("nak")),
                    ("pada", str(pada), g.get("pada")),
                    ("lord", f"{PLANETS.index(e['planet'])}:{e['planet']}", g.get("lord")),
                    ("oraclenak", e["nak_oracle"], g.get("oraclenak")),
                ]
                for field, ev, gv in checks:
                    if ev != gv:
                        issues.append(f"{label} {kind} {field}: expected {ev}, got {gv}")
                        ok = False
            sah_exp = exp["sahayogi"]
            sah_got = got.get("sahayogi", "")
            sah_exp_str = f"{PLANETS.index(sah_exp)}:{sah_exp}"
            if sah_got != sah_exp_str:
                issues.append(f"{label} sahayogi: expected {sah_exp_str}, got {sah_got}")
                ok = False
            if text_line != exp["stripped"]:
                issues.append(f"{label} TEXT mismatch:\n    exp: {exp['stripped']}\n    got: {text_line}")
                ok = False
            print(f"[{label} AvaSaha] {'PASS' if ok else 'FAIL'} "
                  f"yogi@{exp['yogi']['sign_name']} sahayogi={sah_exp} avayogi@{exp['avayogi']['sign_name']}")

            # ---- classical: Rust C mode ----
            clines = harness.query_c(lagna_sign, planets9)
            rust_set = []
            for ln in clines:
                if ln.startswith("YOGA "):
                    rust_set.append(ln.split()[1])
                elif ln.startswith("ERR"):
                    issues.append(f"{label}: harness C error {ln}")
            # PORTED is the legacy 53-yoga fresh-call subset this checker
            # compares; the current Rust detector also emits the expanded
            # classical catalogue variants (checked by check_yogas_extra.py).
            extra_rust = sorted(set(rust_set) - set(PORTED))
            rust_set_s = set(rust_set) & set(PORTED)

            # ---- classical: oracle fresh-call direct checkers ----
            positions_py = copy.deepcopy(s["positions"])
            fresh_set = set()
            exc_notes = []
            for key in PORTED:
                fn = getattr(yoga_mod, f"{key}_from_planet_positions", None)
                if fn is None:
                    exc_notes.append(f"{key}: NO _from_planet_positions fn")
                    continue
                # fresh-call semantics: reset the mutable global each call
                jconst.natural_benefics = [jconst.JUPITER_ID, jconst.VENUS_ID]
                try:
                    res = fn(copy.deepcopy(positions_py))
                    if res:
                        fresh_set.add(key)
                except Exception as e:
                    exc_notes.append(f"{key}: {type(e).__name__}: {e}")
            false_pos = sorted(rust_set_s - fresh_set)
            false_neg = sorted(fresh_set - rust_set_s)
            class_ok = not false_pos and not false_neg
            print(f"[{label} Classical(fresh)] {'PASS' if class_ok else 'FAIL'} "
                  f"rust={sorted(rust_set_s)}")
            print(f"   oracle-fresh={sorted(fresh_set)} false_pos={false_pos} false_neg={false_neg}")
            if exc_notes:
                print(f"   oracle checker exceptions (treated false): {exc_notes[:6]}")
            if not class_ok:
                issues.append(f"{label} classical fresh mismatch: false_pos={false_pos} false_neg={false_neg}")

            # ---- classical: get_yoga_details (jd_place variants, informational) ----
            with svc.COMPUTE_LOCK:
                svc.setup_profile(profile)
                _dob, _tob, place, jd_local, _ju, _tz = svc._birth_context(dict(s["birth"]))
                jconst.natural_benefics = [jconst.JUPITER_ID, jconst.VENUS_ID]
                import contextlib, io as _io
                with contextlib.redirect_stdout(_io.StringIO()):
                    details, _n, _tot = yoga_mod.get_yoga_details(jd_local, place, 1)
            sec_set = set(details.keys()) & set(PORTED)
            sec_fp = sorted(rust_set_s - sec_set)
            sec_fn = sorted(sec_set - rust_set_s)
            print(f"[{label} Classical(get_yoga_details∩ported, informational)] "
                  f"oracle={sorted(sec_set)} rust-only={sec_fp} oracle-only={sec_fn}")
    finally:
        rc = harness.close()

    print(f"\nMax yogi lon diff: {max_yogi_diff:.3e} deg; max avayogi lon diff: {max_avayogi_diff:.3e} deg (tol 1e-4)")
    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues[:25]:
        print("  ISSUE:", i)
    if len(issues) > 25:
        print(f"  ... and {len(issues) - 25} more")
    passed = not issues and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
