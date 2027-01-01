"""Independent parity check of the Rust jyotish-core against vectors.json.

Spawns the temporary harness
  cargo run -q -p jyotish-core --example parity_dump
(cwd = workspace root) and drives it over stdin/stdout, one flushed
query at a time:

  V <lon> <factor>  -> <sign_index> <degree_in_part 6dp>
  N <lon>           -> <nakshatra_index> <pada>
  M <lon_milli>     -> <pada_idx_milli> <nak_idx_milli> <pada_num_milli>

The milli input replicates gen_vectors.py exactly: milli_lon = int(lon * 1000)
(truncation toward zero) on the nakshatra entry's longitude. vectors.json is
loaded with Decimal floats so that truncation and the 6-decimal degree
comparison are not perturbed by binary-float representation noise; for the
12 sample longitudes this yields the same milli inputs as the generator's
float computation (all fractional products are far from an integer boundary,
except exact integers, which are exact in both).

Comparisons:
  varga     sign_index exact; |degree diff| <= 1e-6 (max diff reported)
  nakshatra index exact, pada exact
  milli     pada_idx_milli, nak_idx_milli, pada_num all exact

Exit code 0 iff every check passes.
"""
import os
import json
import subprocess
import sys
from decimal import Decimal
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "vectors.json"
DEG_TOL = Decimal("0.000001")


def lon_str(lon):
    """Render a JSON longitude (Decimal or float) losslessly for the harness."""
    if isinstance(lon, Decimal):
        return format(lon, "f")
    return repr(float(lon))


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh, parse_float=Decimal)

    varga_entries = data["varga"]
    nak_entries = data["nakshatra"]

    proc = subprocess.Popen(
        ["cargo", "run", "-q", "-p", "jyotish-core", "--example", "parity_dump"],
        cwd=str(ROOT),
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        bufsize=1,
    )

    mismatches = []
    max_deg_diff = Decimal("0")
    counts = {"V": 0, "N": 0, "M": 0}

    def query(q):
        """Send one line, return the answer line (or None on EOF/error)."""
        try:
            proc.stdin.write(q + "\n")
            proc.stdin.flush()
            ans = proc.stdout.readline()
        except (BrokenPipeError, OSError) as exc:
            mismatches.append(f"harness communication failed on {q!r}: {exc}")
            return None
        if not ans:
            mismatches.append(f"harness EOF (no answer) for query {q!r}")
            return None
        return ans.strip()

    try:
        # --- Varga: 228 entries -------------------------------------------
        for e in varga_entries:
            lon, factor = e["longitude"], int(e["factor"])
            exp_sign, exp_deg = int(e["sign_index"]), e["degree_in_part"]
            ans = query(f"V {lon_str(lon)} {factor}")
            counts["V"] += 1
            if ans is None:
                continue
            tok = ans.split()
            if len(tok) != 2:
                mismatches.append(
                    f"V lon={lon_str(lon)} factor={factor}: "
                    f"expected sign={exp_sign} deg={exp_deg}, got malformed {ans!r}"
                )
                continue
            try:
                got_sign, got_deg = int(tok[0]), Decimal(tok[1])
            except Exception:
                mismatches.append(
                    f"V lon={lon_str(lon)} factor={factor}: "
                    f"expected sign={exp_sign} deg={exp_deg}, got unparseable {ans!r}"
                )
                continue
            diff = abs(got_deg - Decimal(exp_deg))
            if diff > max_deg_diff:
                max_deg_diff = diff
            if got_sign != exp_sign or diff > DEG_TOL:
                mismatches.append(
                    f"V lon={lon_str(lon)} factor={factor} "
                    f"({e.get('sign')}): expected sign={exp_sign} deg={exp_deg}, "
                    f"got sign={got_sign} deg={tok[1]} (diff={diff})"
                )

        # --- Nakshatra (float) + milli: 12 entries each -------------------
        for e in nak_entries:
            lon = e["longitude"]
            exp_nak, exp_pada = int(e["nakshatra_index"]), int(e["pada"])

            ans = query(f"N {lon_str(lon)}")
            counts["N"] += 1
            if ans is not None:
                tok = ans.split()
                if len(tok) != 2 or tok[0] != str(exp_nak) or tok[1] != str(exp_pada):
                    mismatches.append(
                        f"N lon={lon_str(lon)} ({e.get('nakshatra')}): "
                        f"expected nak={exp_nak} pada={exp_pada}, got {ans!r}"
                    )

            milli_lon = int(lon * 1000)  # gen_vectors.py: int(lon * 1000)
            exp_m = e["milli"]
            exp_str = (
                f"pada_idx={exp_m['pada_idx_milli']} "
                f"nak_idx={exp_m['nak_idx_milli']} pada_num={exp_m['pada_num']}"
            )
            ans = query(f"M {milli_lon}")
            counts["M"] += 1
            if ans is not None:
                tok = ans.split()
                # Harness order: pada_idx_milli nak_idx_milli pada_num_milli
                if (
                    len(tok) != 3
                    or tok[0] != str(int(exp_m["pada_idx_milli"]))
                    or tok[1] != str(int(exp_m["nak_idx_milli"]))
                    or tok[2] != str(int(exp_m["pada_num"]))
                ):
                    mismatches.append(
                        f"M lon={lon_str(lon)} milli_in={milli_lon}: "
                        f"expected {exp_str}, got {ans!r}"
                    )
    finally:
        try:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
        except OSError:
            pass
        try:
            rc = proc.wait(timeout=60)
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = proc.wait(timeout=10)

    total = counts["V"] + counts["N"] + counts["M"]
    passed = not mismatches and rc == 0

    print(f"checked: V={counts['V']} (expected {len(varga_entries)}), "
          f"N={counts['N']} (expected {len(nak_entries)}), "
          f"M={counts['M']} (expected {len(nak_entries)}), total={total}")
    print(f"max degree_in_part diff: {max_deg_diff} (tolerance 1e-6)")
    print(f"harness exit code: {rc}")
    print(f"mismatches: {len(mismatches)}")
    for m in mismatches[:20]:
        print("  MISMATCH:", m)
    if len(mismatches) > 20:
        print(f"  ... and {len(mismatches) - 20} more")
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
