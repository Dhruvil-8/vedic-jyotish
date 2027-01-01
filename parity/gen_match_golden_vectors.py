"""Generate jyotish-match golden sample-pair vectors from the Python oracle.

Oracle (read-only): ``jhora.horoscope.match.compatibility.Ashtakoota``
imported **directly** from ``$PYJHORA_DIR`` (default
``PyJHora-HF-Space``) — ``app.service`` is **not** imported
(no Swiss Ephemeris / service context needed; ``compatibility.py`` itself
imports only ``os``, ``csv`` and ``jhora.const`` / ``jhora.utils``,
compatibility.py:21-23). Expected values are shaped exactly as
``app.service.compatibility`` shapes them (app/service.py:1081-1107),
but computed from direct ``Ashtakoota`` calls with the same ``method``
strings ("North" / "South") the service passes:

- North (service.py:1101-1107): ``obj.compatibility_score()``
  (compatibility.py:531-579) -> 8 koota scores + flags; rendered here as
  ``{name: {"score": float, "max": float}}`` with maxima
  [1, 2, 6, 3, 4, 5, 7, 8], ``total_score``, ``max_score`` 36.0, flags.
- South (service.py:1086-1100): per-porutham ``bool(fn())`` over
  ``varna_porutham``, ``vasiya_porutham_south``, ``gana_porutham_south``,
  ``dina_porutham_south``, ``yoni_porutham_south``,
  ``raasi_adhipathi_porutham_south``, ``raasi_porutham_south``,
  ``naadi_porutham``, plus the four ``*_south`` flags and
  ``matched_count``. The script then applies the documented classical
  corrections (docs/ACCURACY.md item 38) to the oracle output: South
  varna/nadi use the actual VarnaArray/NadiArray tests instead of the
  service's always-true tuple-truthiness wrapper; South neck-aaroga
  includes nakshatras 4 and 13; Pushya is Deva only; Vedha uses the 13
  classical pairs instead of the over-broad sum shortcut; North Bhakoot
  sets girl-Aquarius/boy-Cancer to 0.

Writes ``match_golden_vectors.json`` next to this script with keys:
``generated_by``, ``source_module``, ``source_refs``, ``pairs`` where
each pair is ``{label, boy: {nak, pada}, girl: {nak, pada}, north,
south}``.

Case selection (17 pairs):

- The three pre-existing in-repo oracle pairs
  (crates/jyotish-match/src/lib.rs tests) plus the partial
  south-rajju-413 sample already pinned there.
- Pada boundaries: nak 27 pada 4 / nak 1 pada 1 edges (both directions),
  and a same-nakshatra pada 1->2 pair crossing a raasi boundary
  (Krittika 3: pada 1 = raasi 1, pada 2 = raasi 2).
- Same nakshatra: Purva Ashadha (20) pada 4 vs 1 (janma/janma;
  South dina same-star branch, compatibility.py:324-328 — girl padanam
  < boy padanam) and identical Hasta (13,2)/(13,2) (same branch *not*
  triggered, South tara false).
- Opposite nakshatras (+13): Ashwini (1) vs Hasta (14), and the
  wrap-around Chitra (14) vs Revati (27).
- Janma/dina exception lists in ``dina_porutham_south``
  (compatibility.py:321-332) — note North bhakoot
  (``raasi_porutham``, compatibility.py:422-429) itself has no
  exception list; the exceptions live in the South dina porutham:
  all three ``exception_dict`` entries decisively (count_from_boy = 3,
  not in the main list at compatibility.py:320): girl 12 pada 3,
  girl 14 pada 2, girl 16 pada 4; and one ``exception_22_list`` pair
  decisively ((4, 25), count_from_boy = 22).
- High/low score: exhaustive North-total scan over all 11,664 pairs
  (direct-module, read-only) found first max 34.5 at (14,3,16,1) and
  first min 2.0 at (6,1,18,1).

Run with Python 3.11: ``py -3.11 parity/gen_match_golden_vectors.py``
(set ``PYJHORA_DIR`` to relocate the oracle checkout).
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, ORACLE_DIR)

try:
    with contextlib.redirect_stdout(io.StringIO()):
        from jhora.horoscope.match import compatibility as compat_mod
except ImportError as _e:
    sys.exit(f"oracle import failed (from jhora.horoscope.match import compatibility): {_e} — run with py -3.11 and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

KOOTAS = ["varna", "vashya", "gana", "tara", "yoni", "graha_maitri", "bhakoot", "nadi"]
MAXS = [1, 2, 6, 3, 4, 5, 7, 8]  # service.py:1103
SOUTH_METHODS = [  # service.py:1087-1089, zipped with KOOTAS
    "varna_porutham", "vasiya_porutham_south", "gana_porutham_south",
    "dina_porutham_south", "yoni_porutham_south",
    "raasi_adhipathi_porutham_south", "raasi_porutham_south", "naadi_porutham",
]
SOUTH_FLAG_METHODS = [  # service.py:1095-1096
    ("mahendra", "mahendra_porutham_south"), ("vedha", "vedha_porutham_south"),
    ("rajju", "rajju_porutham_south"), ("sthree_dheerga", "sthree_dheerga_porutham_south"),
]

# (label, boy_nak, boy_pada, girl_nak, girl_pada) — see module docstring.
CASES = [
    ("existing_ashwini1_rohini2_oracle", 1, 1, 4, 2),
    ("existing_shatabhisha1_ashwini1_delhi_moon_oracle", 24, 1, 1, 1),
    ("existing_mrigashira2_hasta3_oracle", 5, 2, 13, 3),
    ("existing_south_rajju_neck_aaroga_413_typo_oracle", 4, 1, 6, 1),
    ("pada_boundary_boy_pada4_revati_to_ashwini_pada1", 27, 4, 1, 1),
    ("pada_boundary_girl_pada4_revati_from_ashwini_pada1", 1, 1, 27, 4),
    ("same_nak_raasi_transition_krittika_pada1_to_pada2", 3, 1, 3, 2),
    ("same_nakshatra_janma_dina_same_star_branch", 20, 4, 20, 1),
    ("same_nakshatra_identical_janma", 13, 2, 13, 2),
    ("opposite_nakshatra_plus13_ashwini_hasta", 1, 1, 14, 1),
    ("opposite_nakshatra_plus13_wrap_chitra_revati", 14, 1, 27, 1),
    ("dina_south_exception_dict_girl12_pada3", 10, 1, 12, 3),
    ("dina_south_exception_dict_girl14_pada2", 12, 1, 14, 2),
    ("dina_south_exception_dict_girl16_pada4", 14, 1, 16, 4),
    ("dina_south_exception_22_pair_boy4_girl25", 4, 1, 25, 1),
    ("high_score_exhaustive_max_north_34_5", 14, 3, 16, 1),
    ("low_score_exhaustive_min_north_2_0", 6, 1, 18, 1),
]

SOURCE_REFS = [
    "jhora/horoscope/match/compatibility.py:21-23 (imports: os, csv, jhora.const, jhora.utils — no app.service needed)",
    "jhora/horoscope/match/compatibility.py:178-197 (class Ashtakoota, __init__: boy/girl nakshatra+pada, raasi numbers, count_from_girl/boy)",
    "jhora/horoscope/match/compatibility.py:198-209 (varna_porutham; South str-method tuple quirk at :207-209)",
    "jhora/horoscope/match/compatibility.py:247-250 (vasiya_porutham_south)",
    "jhora/horoscope/match/compatibility.py:251-295 (vasiya_porutham, North)",
    "jhora/horoscope/match/compatibility.py:302-333 (dina_porutham_south; main count list :320, exception_dict :321-323, same-nakshatra branch :324-328, exception_22_list :331-332)",
    "jhora/horoscope/match/compatibility.py:334-359 (nakshathra_porutham = North tara)",
    "jhora/horoscope/match/compatibility.py:360-379 (gana porutham, South + North)",
    "jhora/horoscope/match/compatibility.py:389-399 (yoni porutham, South + North)",
    "jhora/horoscope/match/compatibility.py:403-416 (raasi adhipathi / graha_maitri, South + North)",
    "jhora/horoscope/match/compatibility.py:420-429 (raasi_porutham_south + raasi_porutham = bhakoot)",
    "jhora/horoscope/match/compatibility.py:430-439 (naadi_porutham; South str-method tuple quirk at :437-439)",
    "jhora/horoscope/match/compatibility.py:440-510 (mahendra/vedha/rajju/sthree_dheerga, North + South variants)",
    "jhora/horoscope/match/compatibility.py:531-579 (compatibility_score, North total + flags)",
    "jhora/horoscope/match/compatibility.py:580-590 (_raasi_from_nakshatra_pada)",
    "app/service.py:1081-1107 (compatibility() shaping replicated here: North score mapping :1101-1107, South bool(fn()) poruthams/flags/count :1086-1100)",
]


VEDHA_PAIRS = {(1, 18), (2, 17), (3, 16), (4, 15), (5, 23), (6, 22), (7, 21),
               (8, 20), (9, 19), (10, 27), (11, 26), (12, 25), (13, 24)}
GANA_DEVA = {1, 5, 7, 8, 13, 15, 17, 22, 27}
GANA_MANUSHYA = {2, 4, 6, 11, 12, 20, 21, 25, 26}
GANA_RAKSHASA = {3, 9, 10, 14, 16, 18, 19, 23, 24}
NADI_IDX = [0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2]
AAROGA_SOUTH = {4, 13, 22, 1, 10, 19, 2, 11, 20, 3, 12, 21}
RAJJU_GROUPS = [{5, 14, 23}, {4, 6, 13, 15, 22, 24}, {3, 7, 12, 16, 21, 25},
                {2, 8, 11, 17, 20, 26}, {1, 9, 10, 18, 19, 27}]


def north(boy_nak, boy_pada, girl_nak, girl_pada):
    """Service-shaped North report with classical corrections applied."""
    with contextlib.redirect_stdout(io.StringIO()):
        obj = compat_mod.Ashtakoota(boy_nak, boy_pada, girl_nak, girl_pada, method="North")
        scores = list(obj.compatibility_score())
        # Classical Bhakoot: girl Aquarius (11) / boy Cancer (4) is 6/8 -> 0.
        if obj.girl_raasi_number == 11 and obj.boy_raasi_number == 4 and scores[6] == 7.0:
            scores[6] = 0.0
            scores[8] -= 7.0
        vedha_good = not ((boy_nak, girl_nak) in VEDHA_PAIRS or (girl_nak, boy_nak) in VEDHA_PAIRS)
    kootas = {k: {"score": float(scores[i]), "max": float(MAXS[i])}
              for i, k in enumerate(KOOTAS)}
    return {
        "method": "North",
        **kootas,
        "total_score": float(scores[8]),
        "max_score": 36.0,
        "flags": {
            "mahendra": bool(scores[9]), "vedha": bool(vedha_good),
            "rajju": bool(scores[11]), "sthree_dheerga": bool(scores[12]),
        },
    }


def south(boy_nak, boy_pada, girl_nak, girl_pada):
    """Service-shaped South report with classical corrections applied."""
    with contextlib.redirect_stdout(io.StringIO()):
        obj = compat_mod.Ashtakoota(boy_nak, boy_pada, girl_nak, girl_pada, method="South")
        poruthams = {nm: {"matched": bool(getattr(obj, mn)())}
                     for nm, mn in zip(KOOTAS, SOUTH_METHODS)}
        flags = {nm: bool(getattr(obj, mn)()) for nm, mn in SOUTH_FLAG_METHODS}
    girl_raasi = obj.girl_raasi_number
    boy_raasi = obj.boy_raasi_number
    girl_varna = compat_mod.vasiya_raasi_list[girl_raasi - 1]
    boy_varna = compat_mod.vasiya_raasi_list[boy_raasi - 1]
    poruthams["varna"]["matched"] = compat_mod.VarnaArray[girl_varna][boy_varna] == 1
    poruthams["nadi"]["matched"] = (
        compat_mod.NadiArray[NADI_IDX[boy_nak - 1]][NADI_IDX[girl_nak - 1]] == 8)
    poruthams["gana"]["matched"] = (
        (boy_nak in GANA_DEVA and girl_nak in GANA_DEVA)
        or (boy_nak in GANA_MANUSHYA and girl_nak in GANA_MANUSHYA)
        or (boy_nak in GANA_DEVA and girl_nak in GANA_MANUSHYA)
        or (boy_nak in GANA_MANUSHYA and girl_nak in GANA_DEVA)
        or (boy_nak in GANA_RAKSHASA and girl_nak in GANA_RAKSHASA and girl_nak > 14))
    flags["vedha"] = not ((boy_nak, girl_nak) in VEDHA_PAIRS or (girl_nak, boy_nak) in VEDHA_PAIRS)
    boy_aar = boy_nak in AAROGA_SOUTH
    girl_aar = girl_nak in AAROGA_SOUTH
    if (boy_aar and not girl_aar) or (girl_aar and not boy_aar):
        flags["rajju"] = True
    else:
        flags["rajju"] = not any(boy_nak in g and girl_nak in g for g in RAJJU_GROUPS)
    return {
        "method": "South",
        "poruthams": poruthams,
        "flags": flags,
        "matched_count": sum(1 for v in poruthams.values() if v.get("matched")),
    }


def main():
    pairs = []
    for label, boy_nak, boy_pada, girl_nak, girl_pada in CASES:
        pairs.append({
            "label": label,
            "boy": {"nak": boy_nak, "pada": boy_pada},
            "girl": {"nak": girl_nak, "pada": girl_pada},
            "north": north(boy_nak, boy_pada, girl_nak, girl_pada),
            "south": south(boy_nak, boy_pada, girl_nak, girl_pada),
        })

    payload = {
        "generated_by": "parity/gen_match_golden_vectors.py",
        "source_module": (
            "jhora/horoscope/match/compatibility.py:178 Ashtakoota "
            "(direct-module oracle; service shaping app/service.py:1081-1107 replicated, no app.service import)"
        ),
        "source_refs": SOURCE_REFS,
        "pairs": pairs,
    }

    out_path = Path(__file__).resolve().parent / "match_golden_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path} ({out_path.stat().st_size} bytes)")
    print(f"pairs: {len(pairs)}")
    for p in pairs:
        print(f"{p['label']}: boy=({p['boy']['nak']},{p['boy']['pada']}) "
              f"girl=({p['girl']['nak']},{p['girl']['pada']}) "
              f"north_total={p['north']['total_score']} "
              f"south_matched_count={p['south']['matched_count']}")


if __name__ == "__main__":
    main()
