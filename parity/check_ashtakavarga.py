"""Independent Ashtakavarga parity check: jyotish-chart vs
ashtakavarga_vectors.json (4 samples) + PVR book Chart 7 (live Python
oracle module calls, default and PVR rasimana options).

Spawns `cargo run -q -p jyotish-chart --example parity_ashta`:
  H <tok0,tok1,...,tok11>   (empty token = `~`; sodhana pindas default option)
  P <tok0,tok1,...,tok11>   (sodhana pindas with RasimanaOption::Pvr)
    -> BAV / SAV / SOD / SODHITA / END

Comparisons (exact int equality):
  samples: BAV rows Sun..Saturn vs bav[planet][sign] (Ar..Pi),
           SAV vs sav (+sav_total), sodhana_pindas exact,
           sodhita_bav exact.
  Chart 7: Rust H/P outputs vs live oracle
           jhora.horoscope.chart.ashtakavarga.get_ashtaka_varga and
           sodhaya_pindas (default None and RASIMANA_PVR), including a
           slash-vs-concatenated token equivalence check.
  Empty house list (all `~`): all-zero grids, no errors.

Exit 0 iff every comparison matches exactly.
"""
import os
import copy
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "ashtakavarga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
SIGNS = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"]
CHART7_SLASH = ["6/1/7", "", "", "", "", "", "8/4", "L", "3/2", "0", "5", ""]
CHART7_CONCAT = ["617", "", "", "", "", "", "84", "L", "32", "0", "5", ""]


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-chart/Cargo.toml",
             "--example", "parity_ashta"],
            cwd=str(ROOT),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, mode, house_list):
        toks = ",".join(t if t != "" else "~" for t in house_list)
        q = f"{mode} {toks}"
        lines = []
        try:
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
        except (BrokenPipeError, OSError) as exc:
            lines.append(f"COMM-ERROR {exc}")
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


def parse_rows(s):
    return [[int(x) for x in row.split(",")] for row in s.split(";")]


def parse_answer(lines):
    out = {"errs": []}
    for ln in lines:
        if ln.startswith("BAV "):
            out["bav"] = parse_rows(ln[4:])
        elif ln.startswith("SAV "):
            out["sav"] = [int(x) for x in ln[4:].split(",")]
        elif ln.startswith("SOD "):
            sod = {}
            for entry in ln[4:].split(";"):
                name, vals = entry.split(":")
                sod[name] = tuple(int(x) for x in vals.split(","))
            out["sod"] = sod
        elif ln.startswith("SODHITA "):
            out["sodhita"] = parse_rows(ln[8:])
        elif ln.startswith("ERR"):
            out["errs"].append(ln)
        else:
            out["errs"].append(f"unexpected line: {ln!r}")
    return out


def collect_mismatches(mismatches, where, field, exp, got):
    n = 0
    if isinstance(exp, list) and exp and isinstance(exp[0], list):
        for i, (er, gr) in enumerate(zip(exp, got or [])):
            for j, (e, g) in enumerate(zip(er, gr)):
                if e != g:
                    mismatches.append(f"{where} {field}[{i}][{j}]: expected {e}, got {g}")
                    n += 1
    elif isinstance(exp, list):
        for i, (e, g) in enumerate(zip(exp, got or [])):
            if e != g:
                mismatches.append(f"{where} {field}[{i}]: expected {e}, got {g}")
                n += 1
        if got is None or len(exp) != len(got):
            mismatches.append(f"{where} {field}: length expected {len(exp)}, "
                              f"got {None if got is None else len(got)}")
            n += 1
    else:
        if exp != got:
            mismatches.append(f"{where} {field}: expected {exp}, got {got}")
            n += 1
    return n


def exp_pindas_tuples(sodhana):
    return {p: (int(v["rasi_pinda"]), int(v["graha_pinda"]), int(v["sodhya_pinda"]))
            for p, v in sodhana.items()}


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)

    harness = Harness()
    mismatches = []
    counts = {"BAV": 0, "SAV": 0, "SOD": 0, "SODHITA": 0}
    try:
        # ---------------- 4 vector samples ----------------
        for s in data["samples"]:
            label = s["label"]
            av = s["ashtakavarga"]
            exp_bav = [[int(av["bav"][p][sg]) for sg in SIGNS] for p in PLANETS]
            exp_sav = [int(av["sav"][sg]) for sg in SIGNS]
            exp_sod = exp_pindas_tuples(av["sodhana_pindas"])
            exp_sodhita = [[int(av["sodhita_bav"][p][sg]) for sg in SIGNS] for p in PLANETS]

            ans = parse_answer(harness.query("H", s["house_list"]))
            if ans["errs"]:
                mismatches.append(f"{label}: harness errors {ans['errs']}")
            before = len(mismatches)
            collect_mismatches(mismatches, label, "BAV", exp_bav, ans.get("bav"))
            collect_mismatches(mismatches, label, "SAV", exp_sav, ans.get("sav"))
            if ans.get("sav") is not None and av.get("sav_total") is not None:
                if sum(ans["sav"]) != int(av["sav_total"]):
                    mismatches.append(f"{label} SAV total: expected {av['sav_total']}, "
                                      f"got {sum(ans['sav'])}")
            got_sod = ans.get("sod") or {}
            for p in PLANETS:
                if got_sod.get(p) != exp_sod.get(p):
                    mismatches.append(f"{label} SOD {p}: expected {exp_sod.get(p)}, "
                                      f"got {got_sod.get(p)}")
            collect_mismatches(mismatches, label, "SODHITA", exp_sodhita, ans.get("sodhita"))
            new = len(mismatches) - before
            counts["BAV"] += 84
            counts["SAV"] += 12
            counts["SOD"] += 21
            counts["SODHITA"] += 84
            print(f"[{label}] {'PASS' if new == 0 else f'FAIL ({new} mismatches)'}")

        # ---------------- PVR book Chart 7 ----------------
        sys.path.insert(0, ORACLE_DIR)
        try:
            from jhora import const as jconst
        except ImportError as _e:
            sys.exit(f"oracle import failed (from jhora import const as jconst): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
        try:
            from jhora.horoscope.chart import ashtakavarga as avm
        except ImportError as _e:
            sys.exit(f"oracle import failed (from jhora.horoscope.chart import ashtakavarga as avm): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

        def oracle_outputs(house_list):
            bav_py, sav_py, _pav = avm.get_ashtaka_varga(list(house_list))
            # NOTE: Python sodhaya_pindas MUTATES its input rows via the
            # shallow copy in _trikona_sodhana — deepcopy per call.
            dflt = avm.sodhaya_pindas(copy.deepcopy(bav_py), list(house_list))
            pvr = avm.sodhaya_pindas(
                copy.deepcopy(bav_py), list(house_list),
                rasimana_option=jconst.RASIMANA_MULTIPLIER_OPTION.RASIMANA_PVR)
            return bav_py, sav_py, dflt, pvr

        def pindas_to_dict(triple):
            rasi, graha, sodhya = triple
            return {PLANETS[i]: (int(rasi[i]), int(graha[i]), int(sodhya[i]))
                    for i in range(7)}

        print("\n--- PVR Chart 7 (live Python oracle vs Rust harness) ---")
        ora_bav, ora_sav, ora_dflt, ora_pvr = oracle_outputs(CHART7_SLASH)
        ans_h = parse_answer(harness.query("H", CHART7_SLASH))
        ans_p = parse_answer(harness.query("P", CHART7_SLASH))
        if ans_h["errs"] or ans_p["errs"]:
            mismatches.append(f"Chart7 harness errors H={ans_h['errs']} P={ans_p['errs']}")
        c7_start = len(mismatches)
        collect_mismatches(mismatches, "Chart7", "BAV",
                           [[int(x) for x in row] for row in ora_bav[:7]], ans_h.get("bav"))
        collect_mismatches(mismatches, "Chart7", "SAV",
                           [int(x) for x in ora_sav], ans_h.get("sav"))
        for mode, ans, ora in (("H/default", ans_h, ora_dflt), ("P/PVR", ans_p, ora_pvr)):
            exp_sod = pindas_to_dict(ora)
            got_sod = ans.get("sod") or {}
            for p in PLANETS:
                if got_sod.get(p) != exp_sod.get(p):
                    mismatches.append(f"Chart7 SOD[{mode}] {p}: expected {exp_sod.get(p)}, "
                                      f"got {got_sod.get(p)}")
        # SODHITA rows: oracle has no direct public sodhita return; derive
        # via the module's private chain on a fresh BAV copy.
        try:
            bav_fresh, _sav2, _pav2 = avm.get_ashtaka_varga(list(CHART7_SLASH))
            tri = avm._trikona_sodhana(copy.deepcopy(bav_fresh))
            ek = avm._ekadhipatya_sodhana(copy.deepcopy(tri), list(CHART7_SLASH))
            collect_mismatches(mismatches, "Chart7", "SODHITA",
                               [[int(x) for x in row] for row in ek[:7]], ans_h.get("sodhita"))
        except Exception as exc:
            mismatches.append(f"Chart7 oracle sodhita derivation failed: {exc!r}")
        c7_new = len(mismatches) - c7_start
        print(f"[Chart7 slash] {'PASS' if c7_new == 0 else f'FAIL ({c7_new} mismatches)'}")
        print(f"  oracle default pindas rasi/graha/sodhya = {ora_dflt}")
        print(f"  oracle PVR     pindas rasi/graha/sodhya = {ora_pvr}")
        print(f"  rust   default SOD = {ans_h.get('sod')}")
        print(f"  rust   PVR     SOD = {ans_p.get('sod')}")

        # Slash vs concatenated equivalence (Rust and oracle).
        ora_bav_c, ora_sav_c, ora_dflt_c, _ = oracle_outputs(CHART7_CONCAT)
        ans_c = parse_answer(harness.query("H", CHART7_CONCAT))
        equiv_ok = (ans_c.get("bav") == ans_h.get("bav")
                    and ans_c.get("sav") == ans_h.get("sav")
                    and ans_c.get("sod") == ans_h.get("sod")
                    and ans_c.get("sodhita") == ans_h.get("sodhita")
                    and [list(r) for r in ora_bav_c] == [list(r) for r in ora_bav]
                    and list(ora_sav_c) == list(ora_sav))
        print(f"[Chart7 slash-vs-concatenated equivalence] "
              f"{'PASS' if equiv_ok else 'FAIL'}")
        if not equiv_ok:
            mismatches.append("Chart7 slash-vs-concatenated token forms differ")

        # ---------------- Empty house list ----------------
        ans_e = parse_answer(harness.query("H", [""] * 12))
        zero_rows = [[0] * 12 for _ in range(7)]
        empty_ok = (ans_e.get("bav") == zero_rows and ans_e.get("sav") == [0] * 12
                    and ans_e.get("sodhita") == zero_rows
                    and all(v == (0, 0, 0) for v in (ans_e.get("sod") or {}).values())
                    and not ans_e["errs"])
        print(f"[Empty house_list (all '~')] {'PASS (all zero, no errors)' if empty_ok else 'FAIL'} "
              f"bav_all_zero={ans_e.get('bav') == zero_rows} sav={ans_e.get('sav')} "
              f"sod={ans_e.get('sod')} errs={ans_e['errs']}")
        if not empty_ok:
            mismatches.append(f"empty house_list: unexpected output {ans_e}")
    finally:
        rc = harness.close()

    print(f"\nchecked ints per sample: BAV {counts['BAV']//4}/sample x4, "
          f"SAV {counts['SAV']//4}/sample, SOD {counts['SOD']//4}/sample, "
          f"SODHITA {counts['SODHITA']//4}/sample (totals BAV={counts['BAV']} "
          f"SAV={counts['SAV']} SOD={counts['SOD']} SODHITA={counts['SODHITA']})")
    print(f"harness exit code: {rc}")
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
