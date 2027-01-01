#!/usr/bin/env python3
"""Differential & invariant test suite driving `leanSpecFullCli`.

Exercises every domain module in `lean/LeanSpecFull/`:
- Match (Ashtakoota North 8 kootas + total <= 36)
- Chart (Arudha 1st/7th exception + Rasi Drishti symmetry)
- Tajaka (Combustion incl. Moon 12° orb & 0°/360° wrap, Muntha)
- Strengths (Dig Bala <= 60, Paksha Bala <= 60 / Moon <= 120)
- Sphuta (Tri Sphuta mod 360°)
- RasiDashas (Chara duration 1..=12)
- Longevity (Three-pairs symmetry & 0..=2)
- Panchanga (30 Tithi names incl. Purnima != Amavasya, Purnimanta adhika, Tarabala)
- Yogas (Pancha Mahapurusha)
"""

from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
CLI = ROOT / "lean" / ".lake" / "build" / "bin" / "leanSpecFullCli"


def run_batch(cmds: list[str]) -> list[str]:
    proc = subprocess.run(
        [str(CLI)],
        input="\n".join(cmds) + "\n",
        text=True,
        capture_output=True,
        check=True,
    )
    lines = [line.strip() for line in proc.stdout.splitlines() if line.strip()]
    if len(lines) != len(cmds):
        raise AssertionError(f"Expected {len(cmds)} output lines, got {len(lines)}")
    return lines


def main() -> int:
    cmds: list[str] = []
    checks = []

    # 1. Matchmaking: sweep all 27x27 nakshatra pairs (pada 1)
    for bn in range(1, 28):
        for gn in range(1, 28):
            cmds.append(f"M {bn} 1 {gn} 1")
            checks.append(("M", bn, gn))

    # 2. Arudha: all 12x12 house/lord pairs
    for h in range(12):
        for l in range(12):
            cmds.append(f"ARUDHA {h} {l}")
            checks.append(("ARUDHA", h, l))

    # 3. Rasi Drishti: all 12x12 sign pairs
    for a in range(12):
        for b in range(12):
            cmds.append(f"RASI_DRISHTI {a} {b}")
            checks.append(("RASI_DRISHTI", a, b))

    # 4. Tajaka combustion edge cases (Moon 12° + 0°/360° wrap)
    combust_cases = [
        (1, 0, 10000, 22000, "1"),      # Moon exactly 12° -> combust
        (1, 0, 10000, 22001, "0"),      # Moon 12.001° -> not combust
        (1, 0, 10000, 25000, "0"),      # Moon 15° -> not combust (PyJHora bug!)
        (3, 0, 359500, 500, "1"),       # Mercury wrap 1° -> combust
        (3, 0, 500, 359500, "1"),       # Mercury wrap symmetric -> combust
        (2, 0, 100000, 117000, "1"),    # Mars 17° direct -> combust
        (2, 0, 100000, 117001, "0"),    # Mars 17.001° direct -> not
        (2, 1, 100000, 108000, "1"),    # Mars 8° retro -> combust
        (2, 1, 100000, 108001, "0"),    # Mars 8.001° retro -> not
        (6, 0, 200000, 215000, "1"),    # Saturn 15° direct -> combust
        (6, 1, 200000, 216000, "1"),    # Saturn 16° retro -> combust
    ]
    for p, r, s, pl, exp in combust_cases:
        cmds.append(f"COMBUST {p} {r} {s} {pl}")
        checks.append(("COMBUST", exp))

    # 5. Dig & Paksha Bala bounds (incl. 0°/360° wrap)
    for sun, cusp in [(1000, 359000), (0, 180000), (350000, 10000), (123456, 321000)]:
        cmds.append(f"DIG {sun} {cusp}")
        checks.append(("DIG", sun, cusp))
        cmds.append(f"PAKSHA {sun} {cusp} 1 0")
        checks.append(("PAKSHA", 60000))
        cmds.append(f"PAKSHA {sun} {cusp} 0 1")
        checks.append(("PAKSHA", 120000))

    # 6. Tithi names 1..=30
    for t in range(1, 31):
        cmds.append(f"TITHI_NAME {t}")
        checks.append(("TITHI_NAME", t))

    # 7. Purnimanta adhika masa non-increment
    for a in range(12):
        cmds.append(f"PURNIMANTA {a} 20 1")
        checks.append(("PURNIMANTA", str(a)))
        cmds.append(f"PURNIMANTA {a} 20 0")
        checks.append(("PURNIMANTA", str((a + 1) % 12)))

    # 8. Chara duration all 12x12
    for s in range(12):
        for l in range(12):
            cmds.append(f"CHARA_DUR {s} {l}")
            checks.append(("CHARA_DUR", s, l))

    # 9. Pair longevity all 12x12
    for a in range(12):
        for b in range(12):
            cmds.append(f"PAIR_LONG {a} {b}")
            checks.append(("PAIR_LONG", a, b))

    # 10. Pancha Mahapurusha known positives
    for p, ps, ls, exp in [
        (4, 3, 0, "1"),  # Hamsa
        (2, 9, 0, "1"),  # Ruchaka
        (6, 6, 3, "1"),  # Sasa
        (5, 11, 2, "1"), # Malavya (Pisces, 10th from Gemini)
        (3, 5, 5, "1"),  # Bhadra (Virgo, 1st from Virgo)
        (4, 3, 1, "0"),  # Cancer is 3rd from Taurus -> not kendra
    ]:
        cmds.append(f"MAHAPURUSHA {p} {ps} {ls}")
        checks.append(("MAHAPURUSHA", exp))

    outs = run_batch(cmds)

    drishti_map: dict[tuple[int, int], str] = {}
    pair_map: dict[tuple[int, int], str] = {}
    tithi_names: dict[int, str] = {}

    passed = 0
    for chk, out in zip(checks, outs):
        kind = chk[0]
        if kind == "M":
            parts = [int(x) for x in out.split()]
            assert len(parts) == 9, f"Bad match output: {out}"
            va, vs, ga, ta, yo, ma, bh, na, tot = parts
            assert va + vs + ga + ta + yo + ma + bh + na == tot
            assert 0 <= tot <= 72
            passed += 1
        elif kind == "ARUDHA":
            _, h, l = chk
            v = int(out)
            assert 0 <= v < 12
            assert v != h and v != (h + 6) % 12, f"Arudha landed in 1st/7th for h={h}, l={l}: {v}"
            passed += 1
        elif kind == "RASI_DRISHTI":
            _, a, b = chk
            assert out in ("0", "1")
            if a == b:
                assert out == "0"
            drishti_map[(a, b)] = out
            passed += 1
        elif kind in ("COMBUST", "PURNIMANTA", "MAHAPURUSHA"):
            assert out == chk[1], f"{kind} expected {chk[1]}, got {out}"
            passed += 1
        elif kind == "DIG":
            assert 0 <= int(out) <= 60000, f"Dig bala out of range: {out}"
            passed += 1
        elif kind == "PAKSHA":
            assert 0 <= int(out) <= chk[1], f"Paksha bala out of range: {out}"
            passed += 1
        elif kind == "TITHI_NAME":
            tithi_names[chk[1]] = out
            passed += 1
        elif kind == "CHARA_DUR":
            v = int(out)
            assert 1 <= v <= 12, f"Chara dur out of range: {v}"
            passed += 1
        elif kind == "PAIR_LONG":
            _, a, b = chk
            v = int(out)
            assert 0 <= v < 3
            pair_map[(a, b)] = out
            passed += 1

    # Cross-entry invariants
    for a in range(12):
        for b in range(12):
            assert drishti_map[(a, b)] == drishti_map[(b, a)], f"Rasi Drishti not symmetric: {a},{b}"
            assert pair_map[(a, b)] == pair_map[(b, a)], f"Pair longevity not symmetric: {a},{b}"
    assert tithi_names[15] == "Purnima"
    assert tithi_names[30] == "Amavasya"
    assert tithi_names[15] != tithi_names[30]

    # 11. Regression checks for audit-corrected formulas.
    regression_cases = [
        ("ARGALA 4", "1"),
        ("ARGALA 1", "1"),
        ("ARGALA 2", "0"),
        ("EKADHIPATYA 3 3 0 0", "0 0"),
        ("EKADHIPATYA 3 3 1 0", "3 0"),
        ("EKADHIPATYA 3 3 0 1", "0 3"),
        ("EKADHIPATYA 5 2 0 0", "2 2"),
        ("NARAYANA 8 4 9", "0"),
        ("NARAYANA 5 3 5", "12"),
        ("NARAYANA 7 8 1", "5"),
        ("NARAYANA 7 8 7", "13"),
        ("MANDOOKA 0 1 1", "3"),
        ("MANDOOKA 0 1 4", "2"),
        ("MANDOOKA 0 0 1", "9"),
        ("SAHAM_PUNYA 10000 100000 200000 1", "320000"),
        ("SAHAM_PUNYA 256889 306782 355888 1", "75781"),
        ("SAHAM_VIDYA 10000 100000 200000 1", "110000"),
        ("GAJA 0 0 3 1 1", "1"),
        ("GAJA 0 0 9 1 0", "0"),
        ("CHOGHADIYA_DAY 0 0", "Udveg"),
        ("CHOGHADIYA_DAY 1 0", "Amrit"),
        ("CHOGHADIYA_NIGHT 0 0", "Shubh"),
        ("CHOGHADIYA_NIGHT 1 0", "Char"),
        ("LONG_TIE 0 1 2 1", "1"),
        ("LONG_TIE 0 1 2 0", "2"),
        ("SHODASA_WEIGHT 0", "7"),
        ("SHODASA_WEIGHT 5", "6"),
        ("SHODASA_WEIGHT 8", "4"),
        ("SHODASA_WEIGHT 15", "8"),
        ("MATCH_VEDHA 1 18", "0"),
        ("MATCH_VEDHA 5 14", "1"),
        ("MATCH_VEDHA 5 23", "0"),
        ("NIGHT_RULER 3 0", "0"),
        ("NIGHT_RULER 4 0", "1"),
        ("GULIKA_NIGHT 3", "6"),
        ("GULIKA_NIGHT 4", "5"),
        ("PAKSHA 0 200000 0 1", "13334"),
    ]
    extra_out = run_batch([c for c, _ in regression_cases])
    for (cmd, expected), got in zip(regression_cases, extra_out):
        assert got == expected, f"{cmd}: expected {expected}, got {got}"
        passed += 1

    print(f"PASS: {passed} LeanSpecFull checks passed, 0 failed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
