"""Generate durable golden vectors for the jyotish-yogas crate.

Oracle (read-only): the PyJHora engine under PYJHORA_DIR (env var,
default PyJHora-HF-Space), profile Lahiri/Mean/
WholeSign (via app.service.setup_profile / _birth_context under
COMPUTE_LOCK, exactly as parity/gen_yoga_vectors.py), then direct
jhora calls:

  * catalogue set: jhora/horoscope/chart/yoga.py:get_yoga_details
    (divisional_chart_factor=1), keys sorted.
  * PP set: fresh *_from_planet_positions calls (one per ported
    catalogue key, const.natural_benefics reset to [4, 5] before
    each call — Python's adhi_yoga mutates that global list, so
    fresh-call semantics are recorded), falling back to the
    underlying *_calculation planet_positions entry for jd-only
    numbered keys, exactly as crates/jyotish-yogas ports them.
  * raja details: raja_yoga.py:get_raja_yoga_details keys.
  * raja pairs: raja_yoga.py:get_raja_yoga_pairs_from_planet_positions
    on the D1 chart positions (direct-call semantics, true lagna).
  * positions/tithi: charts.divisional_chart(jd, place, 1) and
    drik.tithi(jd, place)[0].

Samples: Delhi-1990 / Mumbai-2000 / Sydney-2025 births taken from
the sibling parity/yoga_vectors.json.

Structured mini-charts: 12 additional births generated in-script
from random.Random(20261211) (deterministic stream; candidates are
tried in order and the first 12 with at least one RARE_KEYS hit in
their catalogue oracle set are kept, at most 120 candidates).
RARE_KEYS are the numbered / low-frequency catalogue keys closed
in the completion round (see RARE_KEYS below).

Explicit-input section: for the 8 opt-in variants the Rust crate
exposes (`*_with_maandi`, `*_with_gulika`, `*_with_inputs`), every
structured mini-chart is enumerated against fabricated Maandi /
Gulika signs (including `None` where the Rust signature takes an
`Option`), malefic sets (natural, empty, subset — Python's
truthiness fallback in kapata_204 is recorded as-is) and
skip/gender/day-night variants. Each case calls the direct Python
`_calculation` function named in `explicit_input.provenance`, and
records the exact input tuple plus the boolean result; Python
exceptions are recorded with their class name in
`EXPLICIT_ERROR_CASES` (expected: none — the variants are designed
to accept `None`).

Outputs (both deterministic, byte-identical on re-runs):
  * parity/yogas_golden_vectors.json (this directory)
  * ../crates/jyotish-yogas/tests/golden_sets.rs (embedded Rust
    expected sets; the crate has no serde dependency)

Run:  py -3.11 parity/gen_yogas_golden_vectors.py
"""

import contextlib
import io
import json
import os
import random
import sys
from pathlib import Path

PYJHORA_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, PYJHORA_DIR)

import app.service as service  # noqa: E402
from jhora import const as CONST  # noqa: E402
from jhora import utils  # noqa: E402
from jhora.horoscope.chart import charts, raja_yoga as RY, yoga as Y  # noqa: E402
from jhora.panchanga import drik  # noqa: E402

PROFILE = {
    "ayanamsa": "Lahiri",
    "node_type": "Mean",
    "house_system": "WholeSign",
    "dasha_year": "Sidereal365.256363004",
}
SEED = 20261211
MAX_CANDIDATES = 120
KEEP_STRUCTURED = 12

# Keys ported as explicit-input variants only: never emitted by the
# automatic positions-only Rust detectors (no Maandi/Gulika sign or
# day/night input). Their oracle coverage lives in the
# explicit_input section below.
EXPLICIT_ONLY = {
    "garuda_yoga",
    "sarpaganda_yoga",
    "galakarna_yoga",
    "kshayaroga_yoga",
    "kapata_yoga_204",
}
# Sole key with no functional port (always absent, even in Python jd
# mode: yukthi_155's jd wrapper raises TypeError, swallowed by the
# catalogue driver).
ALWAYS_ABSENT = {"yukthi_samanwithavagmi_yoga_155"}
# Automatic PP-mode emission excludes explicit-only + always-absent.
AUTOMATIC_PP_EXCLUDED = EXPLICIT_ONLY | ALWAYS_ABSENT
# Catalogue-mode expectation additionally excludes wrappers that
# need the Mandi sign or sunrise/sunset (the crate's
# CLASSICAL_YOGAS_CATALOGUE_EXCLUDED union). Keep the union
# identical to previous runs so automatic golden sets stay
# byte-identical.
CATALOGUE_EXCLUDED_AUTOMATIC = AUTOMATIC_PP_EXCLUDED | {
    "mahabhagya_yoga",
    "vanchana_chora_bheethi_yoga",
    "jada_yoga",
    "dhurmarana_yoga",
}

_msgs = json.load(
    open(Path(PYJHORA_DIR) / "jhora/lang/yoga_msgs_en.json", encoding="utf-8")
)
PORTED_PP = [k for k in _msgs if k not in AUTOMATIC_PP_EXCLUDED]

# Explicit-input case matrix (deterministic ordering).
EXPLICIT_KEYS = [
    "sarpaganda",
    "galakarna",
    "kshayaroga",
    "kapata_204",
    "vanchana",
    "jada",
    "dhurmarana",
    "mahabhagya",
]
# Malefic sets for the malefics-parameterised keys. Python's
# kapata_204 calc falls back to const.natural_malefics for an empty
# list (truthiness), while vanchana/jada use an `is None` check and
# therefore keep an empty set empty.
MALEFIC_SETS = [[0, 2, 6, 7, 8], [], [0, 2]]
# (gender, day_time_birth) for mahabhagya variants 0..3.
MAHABHAGYA_VARIANTS = [(0, True), (1, False), (0, False), (1, True)]
# Deterministic synthetic fixtures, each designed to make one
# explicit variant positive (verified against the Python checker in
# generation; the sign sweeps then add positives/negatives around
# them). Signs/degrees are fed to the oracle verbatim.
SYNTHETIC_SAMPLES = [
    {
        "label": "fixture-kapata",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 1, 7, 9, 9, 9, 1, 1, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-sarpaganda",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 9, 9, 9, 9, 9, 9, 1, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-galakarna",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 9, 2, 9, 9, 9, 9, 9, 9],
        "planet_degs": [10.0, 10.0, 29.7, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0],
    },
    {
        "label": "fixture-kshaya",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 9, 7, 9, 9, 9, 9, 5, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-jada",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 9, 9, 9, 9, 9, 9, 9, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-dhurmarana",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [9, 5, 2, 9, 9, 9, 5, 9, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-mahabhagya-male",
        "lagna_sign": 0,
        "lagna_deg": 10.0,
        "planet_signs": [2, 4, 9, 9, 9, 9, 9, 9, 9],
        "planet_degs": [10.0] * 9,
    },
    {
        "label": "fixture-mahabhagya-female",
        "lagna_sign": 1,
        "lagna_deg": 10.0,
        "planet_signs": [3, 5, 8, 8, 8, 8, 8, 8, 8],
        "planet_degs": [10.0] * 9,
    },
]


def synthetic_pp(sample):
    """Python planet_positions for one synthetic fixture."""
    pp = [["L", (sample["lagna_sign"], sample["lagna_deg"])]]
    for i in range(9):
        pp.append([i, (sample["planet_signs"][i], sample["planet_degs"][i])])
    return pp

RARE_KEYS = set(
    [f"dhana_yoga_{n}" for n in range(118, 129)]
    + [f"dharidhra_yoga_{n}" for n in range(144, 154)]
    + [
        "yukthi_samanwithavagmi_yoga_154",
        "parihasaka_yoga",
        "raja_bhanga_yoga_298",
        "raja_bhanga_yoga_299",
        "mathibhramana_yoga_291",
        "mathibhramana_yoga_292",
        "mathibhramana_yoga_293",
        "mathibhramana_yoga_294",
        "mathibhramana_yoga_variation",
        "kushtaroga_yoga_268",
        "kushtaroga_yoga_269",
        "andha_yoga_288",
        "andha_yoga_289",
        "kaalanirdesat_puthra_yoga_227",
        "kaalanirdesat_puthra_yoga_228",
        "kaalanirdesat_puthranaasa_yoga_229",
        "kaalanirdesat_puthranaasa_yoga_230",
        "bahu_puthra_yoga_220",
        "bahu_puthra_yoga_221",
        "dattha_puthra_yoga_222",
        "dattha_puthra_yoga_223",
        "sarpasaapa_yoga_212",
        "sarpasaapa_yoga_213",
        "sarpasaapa_yoga_214",
        "sarpasaapa_yoga_215",
        "kapata_yoga_202",
        "kapata_yoga_203",
        "nishkapata_yoga_205",
        "nishkapata_yoga_206",
        "vahana_yoga_209",
        "vahana_yoga_210",
        "dehasthoulya_yoga_114",
        "dehasthoulya_yoga_115",
        "dehasthoulya_yoga_116",
        "krisanga_yoga_112",
        "krisanga_yoga_113",
        "grihanasa_yoga_191",
        "grihanasa_yoga_192",
        "ayatna_griha_prapta_yoga_189",
        "ayatna_griha_prapta_yoga_190",
        "bandhu_pujya_yoga_193",
        "bandhu_pujya_yoga_194",
        "matrudeerghayur_yoga_196",
        "matrudeerghayur_yoga_197",
        "matrunasa_yoga_198",
        "matrunasa_yoga_199",
    ]
)


def call_pp(k, pp, nav_pp, nav_chart):
    """Fresh-call *_from_planet_positions semantics for one key."""
    CONST.natural_benefics = [4, 5]
    with contextlib.redirect_stdout(io.StringIO()):
        if k == "koorma_yoga":
            return bool(Y.koorma_yoga_from_planet_positions(pp, nav_pp))
        if k == "vakchalana_yoga":
            return bool(Y.vakchalana_yoga_from_planet_positions(pp, nav_chart))
        if k == "parihasaka_yoga":
            return False  # catalogue-only in both engines
        if hasattr(Y, k + "_from_planet_positions"):
            fn = getattr(Y, k + "_from_planet_positions")
            try:
                return bool(fn(pp))
            except TypeError:
                return bool(fn(pp, nav_pp))
        if hasattr(Y, k + "_from_planet_position"):
            return bool(getattr(Y, k + "_from_planet_position")(pp))
        fn = None
        for cand in (f"_{k}_calculation", f"{k}_calculation", f"_{k}_calc"):
            if hasattr(Y, cand):
                fn = getattr(Y, cand)
                break
        if fn is None:
            return False
        import inspect

        params = inspect.signature(fn).parameters
        if "planet_positions_rasi" in params:
            return bool(fn(planet_positions_rasi=pp))
        if "planet_positions" in params:
            return bool(fn(planet_positions=pp))
        if "chart_1d" in params:
            chart = utils.get_house_planet_list_from_planet_positions(pp)
            return bool(fn(chart_1d=chart))
        return False


def pp_set(pp):
    CONST.natural_benefics = [4, 5]
    with contextlib.redirect_stdout(io.StringIO()):
        nav_pp = charts.navamsa_chart(pp)
    nav_chart = utils.get_house_planet_list_from_planet_positions(nav_pp)
    out = []
    errors = 0
    for k in PORTED_PP:
        try:
            if call_pp(k, pp, nav_pp, nav_chart):
                out.append(k)
        except Exception:
            errors += 1  # Python raises (swallowed by catalogue driver)
    return sorted(out), errors


def record_for_birth(label, birth, extra=None):
    service.setup_profile(PROFILE)
    dob, tob, place, jd_local, jd_utc, tz = service._birth_context(birth)
    CONST.natural_benefics = [4, 5]
    with contextlib.redirect_stdout(io.StringIO()):
        pp = charts.divisional_chart(jd_local, place, divisional_chart_factor=1)[
            : CONST._pp_count_upto_ketu
        ]
        catalogue, found, total = Y.get_yoga_details(
            jd_local, place, divisional_chart_factor=1, language="en"
        )
        raja_res, raja_found, raja_total = RY.get_raja_yoga_details(
            jd_local, place, divisional_chart_factor=1, language="en"
        )
        pairs = RY.get_raja_yoga_pairs_from_planet_positions(pp)
        tithi = int(drik.tithi(jd_local, place)[0])
    pp_hits, pp_errors = pp_set(pp)
    lagna_longitude = pp[0][1][0] * 30 + pp[0][1][1]
    planet_longitudes = [pp[i + 1][1][0] * 30 + pp[i + 1][1][1] for i in range(9)]
    catalogue_oracle = sorted(catalogue.keys())
    rec = {
        "label": label,
        "birth": dict(birth),
        "lagna_longitude": lagna_longitude,
        "planet_longitudes": planet_longitudes,
        "tithi": tithi,
        "catalogue_oracle": catalogue_oracle,
        "catalogue_expected": sorted(
            set(catalogue_oracle) - CATALOGUE_EXCLUDED_AUTOMATIC
        ),
        "pp_oracle": pp_hits,
        "pp_errors": pp_errors,
        "raja_oracle": sorted(raja_res.keys()),
        "raja_pairs_direct": sorted([list(p) for p in pairs]),
        "rare_hits": sorted(set(catalogue_oracle) & RARE_KEYS),
    }
    if extra:
        rec.update(extra)
    return rec


def birth_pp(birth):
    """D1 positions for a birth (same call record_for_birth uses)."""
    service.setup_profile(PROFILE)
    dob, tob, place, jd_local, jd_utc, tz = service._birth_context(birth)
    CONST.natural_benefics = [4, 5]
    with contextlib.redirect_stdout(io.StringIO()):
        return charts.divisional_chart(jd_local, place, divisional_chart_factor=1)[
            : CONST._pp_count_upto_ketu
        ]


def _opt_sign(sign):
    return None if sign < 0 else int(sign)


def explicit_oracle(key, pp, sign, variant, mal_set):
    """Direct Python _calculation result for one explicit-input case.

    Returns (expected, error_class): expected is a bool or None;
    error_class is None unless the Python checker raised.
    """
    CONST.natural_benefics = [4, 5]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            if key == "sarpaganda":
                r = Y._sarpaganda_yoga_calculation(
                    planet_positions=pp, maandi_house=_opt_sign(sign)
                )
            elif key == "galakarna":
                r = Y._galakarna_yoga_calculation(
                    planet_positions=pp, maandi_house=_opt_sign(sign)
                )
            elif key == "kshayaroga":
                r = Y._kshayaroga_yoga_calculation(
                    planet_positions=pp,
                    maandi_house=_opt_sign(sign),
                    skip_other_variations=(variant == 0),
                )
            elif key == "kapata_204":
                r = Y._kapata_yoga_204_calculation(
                    planet_positions=pp,
                    maandi_house=_opt_sign(sign),
                    natural_malefics=mal_set,
                )
            elif key == "vanchana":
                r = Y._vanchana_chora_bheethi_yoga_calculation(
                    planet_positions=pp,
                    gulika_h_idx=int(sign),
                    natural_malefics=mal_set,
                )
            elif key == "jada":
                r = Y._jada_yoga_calculation(
                    planet_positions=pp,
                    natural_malefics=mal_set,
                    mandi_house=_opt_sign(sign),
                )
            elif key == "dhurmarana":
                r = Y._dhurmarana_yoga_calculation(
                    planet_positions=pp, maandi_house=_opt_sign(sign)
                )
            elif key == "mahabhagya":
                gender, day = MAHABHAGYA_VARIANTS[variant]
                r = Y._mahabhagya_yoga_calculation(
                    planet_positions=pp, gender=gender, day_time_birth=day
                )
            else:  # pragma: no cover - guarded by EXPLICIT_KEYS
                raise AssertionError(key)
        return bool(r), None
    except Exception as exc:  # noqa: BLE001 - class is recorded verbatim
        return None, type(exc).__name__


def build_explicit_cases(structured_pps):
    """Enumerate the explicit-input case matrix (deterministic order)."""
    cases = []
    errors = []
    for sample_idx, pp in enumerate(structured_pps):
        for key in EXPLICIT_KEYS:
            if key in ("sarpaganda", "galakarna", "dhurmarana"):
                matrix = [(sign, 0) for sign in range(-1, 12)]
            elif key == "kshayaroga":
                matrix = [(sign, variant) for sign in range(-1, 12) for variant in (0, 1)]
            elif key in ("kapata_204", "jada"):
                matrix = [
                    (sign, variant)
                    for sign in range(-1, 12)
                    for variant in range(len(MALEFIC_SETS))
                ]
            elif key == "vanchana":
                matrix = [
                    (sign, variant)
                    for sign in range(0, 12)
                    for variant in range(len(MALEFIC_SETS))
                ]
            elif key == "mahabhagya":
                matrix = [(-1, variant) for variant in range(4)]
            else:  # pragma: no cover
                raise AssertionError(key)
            for sign, variant in matrix:
                mal_set = MALEFIC_SETS[variant] if variant < len(MALEFIC_SETS) else []
                expected, error = explicit_oracle(
                    key, pp, sign, variant, mal_set
                )
                case = {
                    "key": key,
                    "sample": sample_idx,
                    "sign": sign,
                    "variant": variant,
                    "expected": expected,
                }
                if error is None:
                    cases.append(case)
                else:
                    case["error"] = error
                    errors.append(case)
    return cases, errors


def catalogue_oracle_only(birth):
    service.setup_profile(PROFILE)
    dob, tob, place, jd_local, jd_utc, tz = service._birth_context(birth)
    CONST.natural_benefics = [4, 5]
    with contextlib.redirect_stdout(io.StringIO()):
        catalogue, found, total = Y.get_yoga_details(
            jd_local, place, divisional_chart_factor=1, language="en"
        )
    return set(catalogue.keys())


def main():
    here = Path(__file__).resolve().parent
    vectors = json.load(open(here / "yoga_vectors.json", encoding="utf-8"))
    samples_in = {s["label"]: s["birth"] for s in vectors["samples"]}

    records = []
    with service.COMPUTE_LOCK:
        for label in ("Delhi-1990", "Mumbai-2000", "Sydney-2025"):
            records.append(record_for_birth(label, samples_in[label]))

        # Structured mini-charts: seeded candidate births, keep the
        # first KEEP_STRUCTURED with >=1 rare catalogue hit.
        rng = random.Random(SEED)
        kept = 0
        tried = 0
        seen = set()
        tzs = [-8.0, -5.0, 0.0, 1.0, 5.5, 8.0, 9.5, 10.5]
        while kept < KEEP_STRUCTURED and tried < MAX_CANDIDATES:
            cand_idx = tried
            tried += 1
            birth = {
                "date": "%02d/%02d/%d"
                % (rng.randint(1, 28), rng.randint(1, 12), rng.randint(1950, 2025)),
                "time": "%02d:%02d:00" % (rng.randint(0, 23), rng.randint(0, 59)),
                "lat": round(rng.uniform(-45, 60), 4),
                "lon": round(rng.uniform(-170, 170), 4),
                "timezone_offset_hours": rng.choice(tzs),
                "city": "Golden",
            }
            key = tuple(sorted(birth.items()))
            if key in seen:
                continue
            seen.add(key)
            hits = catalogue_oracle_only(birth)
            if not (hits & RARE_KEYS):
                continue
            label = "structured-%02d" % kept
            records.append(
                record_for_birth(label, birth, extra={"candidate_index": cand_idx})
            )
            kept += 1

    rare_distribution = {
        r["label"]: r["rare_hits"] for r in records if r["label"].startswith("structured")
    }

    # Explicit-input cases over the 12 structured mini-charts plus the
    # 8 synthetic fixtures (one intended positive per variant).
    structured_records = [r for r in records if r["label"].startswith("structured")]
    with service.COMPUTE_LOCK:
        structured_pps = [birth_pp(r["birth"]) for r in structured_records]
    explicit_pps = list(structured_pps) + [
        synthetic_pp(s) for s in SYNTHETIC_SAMPLES
    ]
    explicit_cases, explicit_errors = build_explicit_cases(explicit_pps)
    explicit_samples = []
    for rec, pp in zip(structured_records, structured_pps):
        explicit_samples.append(
            {
                "label": rec["label"],
                "lagna_sign": int(pp[0][1][0]),
                "lagna_deg": float(pp[0][1][1]),
                "planet_signs": [int(pp[i + 1][1][0]) for i in range(9)],
                "planet_degs": [float(pp[i + 1][1][1]) for i in range(9)],
            }
        )
    explicit_samples.extend(dict(s) for s in SYNTHETIC_SAMPLES)
    explicit_key_counts = {}
    for case in explicit_cases + explicit_errors:
        explicit_key_counts[case["key"]] = explicit_key_counts.get(case["key"], 0) + 1

    payload = {
        "generated_by": "gen_yogas_golden_vectors.py",
        "pyjhora_dir": PYJHORA_DIR,
        "provenance": {
            "profile": PROFILE,
            "catalogue_oracle": "jhora/horoscope/chart/yoga.py:get_yoga_details(jd, place, divisional_chart_factor=1)",
            "pp_oracle": "fresh jhora/horoscope/chart/yoga.py *_from_planet_positions calls (const.natural_benefics reset to [4,5] before each; jd-only keys via their *_calculation planet_positions entry)",
            "raja_oracle": "jhora/horoscope/chart/raja_yoga.py:get_raja_yoga_details(jd, place, divisional_chart_factor=1)",
            "raja_pairs_direct": "raja_yoga.py:get_raja_yoga_pairs_from_planet_positions(D1 positions)",
            "positions": "charts.divisional_chart(jd, place, 1); longitudes are absolute sidereal degrees (sign*30+degree)",
            "tithi": "drik.tithi(jd, place)[0]",
            "structured_seed": SEED,
            "structured_selection": "first %d seeded candidates (max %d) with >=1 RARE_KEYS catalogue hit"
            % (KEEP_STRUCTURED, MAX_CANDIDATES),
            "rare_keys": sorted(RARE_KEYS),
            "candidates_tried": tried,
            "rare_hit_distribution_structured": rare_distribution,
        },
        "explicit_input": {
            "provenance": {
                "calls": {
                    "sarpaganda": "yoga.py:_sarpaganda_yoga_calculation(planet_positions, maandi_house)",
                    "galakarna": "yoga.py:_galakarna_yoga_calculation(planet_positions, maandi_house)",
                    "kshayaroga": "yoga.py:_kshayaroga_yoga_calculation(planet_positions, maandi_house, skip_other_variations)",
                    "kapata_204": "yoga.py:_kapata_yoga_204_calculation(planet_positions, maandi_house, natural_malefics)",
                    "vanchana": "yoga.py:_vanchana_chora_bheethi_yoga_calculation(planet_positions, gulika_h_idx, natural_malefics)",
                    "jada": "yoga.py:_jada_yoga_calculation(planet_positions, natural_malefics, mandi_house)",
                    "dhurmarana": "yoga.py:_dhurmarana_yoga_calculation(planet_positions, maandi_house)",
                    "mahabhagya": "yoga.py:_mahabhagya_yoga_calculation(planet_positions, gender, day_time_birth)",
                },
                "sign_encoding": "-1 = None; 0..11 = sign index",
                "variant_encoding": {
                    "kshayaroga": "0 = skip_other_variations=True, 1 = False",
                    "kapata_204": "index into malefic_sets",
                    "vanchana": "index into malefic_sets",
                    "jada": "index into malefic_sets",
                    "mahabhagya": "0=(male,day),1=(female,night),2=(male,night),3=(female,day)",
                },
                "malefic_sets": MALEFIC_SETS,
                "synthetic_fixtures": [s["label"] for s in SYNTHETIC_SAMPLES],
                "python_quirk_notes": [
                    "sarpaganda: maandi_house 0 is falsy in the calc guard",
                    "galakarna: maandi_house None returns absent",
                    "kshayaroga: maandi None and skip_other_variations False returns absent",
                    "kapata_204: empty malefic list falls back to const.natural_malefics (truthiness)",
                    "vanchana/jada: natural_malefics None-check, so an empty list stays empty",
                    "dhurmarana: operator precedence makes the Maandi term conditional on maandi not None",
                ],
                "error_cases": len(explicit_errors),
            },
            "samples": explicit_samples,
            "cases": explicit_cases,
            "error_cases": explicit_errors,
            "key_counts": explicit_key_counts,
        },
        "samples": records,
    }

    out_json = here / "yogas_golden_vectors.json"
    with open(out_json, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, indent=2, sort_keys=True)
        fh.write("\n")

    # Embedded Rust test data (no serde in the crate).
    def fnum(x):
        return repr(float(x))

    def name_list(names):
        return "&[" + ", ".join('"%s"' % n for n in names) + "]"

    lines = []
    lines.append("// SPDX-License-Identifier: AGPL-3.0-or-later")
    lines.append("//! Golden expected sets generated by")
    lines.append("//! `parity/gen_yogas_golden_vectors.py` from the live PyJHora")
    lines.append("//! oracle. DO NOT EDIT BY HAND — regenerate instead.")
    lines.append("//!")
    lines.append("//! `pp_expected` is the fresh `*_from_planet_positions` set;")
    lines.append("//! `catalogue_expected` is the `get_yoga_details` set minus the")
    lines.append("//! never-emitted / catalogue-excluded keys documented in")
    lines.append("//! `yogas_golden_vectors.json` provenance.")
    lines.append("")
    lines.append("pub struct GoldenSample {")
    lines.append("    pub label: &'static str,")
    lines.append("    pub lagna_longitude: f64,")
    lines.append("    pub planet_longitudes: [f64; 9],")
    lines.append("    pub tithi: usize,")
    lines.append("    pub pp_expected: &'static [&'static str],")
    lines.append("    pub catalogue_expected: &'static [&'static str],")
    lines.append("    pub raja_names_expected: &'static [&'static str],")
    lines.append("    pub raja_pairs_expected: &'static [(u8, u8)],")
    lines.append("}")
    lines.append("")
    lines.append("#[rustfmt::skip]")
    lines.append("pub static GOLDEN_SAMPLES: &[GoldenSample] = &[")
    for r in records:
        lines.append("    GoldenSample {")
        lines.append('        label: "%s",' % r["label"])
        lines.append("        lagna_longitude: %s," % fnum(r["lagna_longitude"]))
        lines.append(
            "        planet_longitudes: [%s],"
            % ", ".join(fnum(x) for x in r["planet_longitudes"])
        )
        lines.append("        tithi: %d," % r["tithi"])
        lines.append("        pp_expected: %s," % name_list(r["pp_oracle"]))
        lines.append(
            "        catalogue_expected: %s," % name_list(r["catalogue_expected"])
        )
        lines.append(
            "        raja_names_expected: %s," % name_list(r["raja_oracle"])
        )
        pairs = ", ".join("(%d, %d)" % (a, b) for a, b in r["raja_pairs_direct"])
        lines.append("        raja_pairs_expected: &[%s]," % pairs)
        lines.append("    },")
    lines.append("];")
    lines.append("")

    # Explicit-input oracle cases (opt-in variants).
    lines.append("/// One structured mini-chart used by the explicit-input cases,")
    lines.append("/// with the oracle's exact sign/degree pairs.")
    lines.append("pub struct ExplicitSample {")
    lines.append("    pub label: &'static str,")
    lines.append("    pub lagna_sign: u8,")
    lines.append("    pub lagna_deg: f64,")
    lines.append("    pub planet_signs: [u8; 9],")
    lines.append("    pub planet_degs: [f64; 9],")
    lines.append("}")
    lines.append("")
    lines.append("/// One explicit-input case. `sign`: -1 = None, 0..11 = sign.")
    lines.append("/// `variant` semantics are per key (see")
    lines.append("/// `yogas_golden_vectors.json` explicit_input provenance).")
    lines.append("pub struct ExplicitCase {")
    lines.append("    pub key: &'static str,")
    lines.append("    pub sample: usize,")
    lines.append("    pub sign: i8,")
    lines.append("    pub variant: u8,")
    lines.append("    pub expected: bool,")
    lines.append("}")
    lines.append("")
    lines.append("/// Python exceptions recorded during generation (expected none;")
    lines.append("/// the explicit variants are designed to accept `None`).")
    lines.append("pub struct ExplicitErrorCase {")
    lines.append("    pub key: &'static str,")
    lines.append("    pub sample: usize,")
    lines.append("    pub sign: i8,")
    lines.append("    pub variant: u8,")
    lines.append("    pub error: &'static str,")
    lines.append("}")
    lines.append("")
    lines.append("#[rustfmt::skip]")
    lines.append("pub static EXPLICIT_SAMPLES: &[ExplicitSample] = &[")
    for s in explicit_samples:
        lines.append("    ExplicitSample {")
        lines.append('        label: "%s",' % s["label"])
        lines.append("        lagna_sign: %d," % s["lagna_sign"])
        lines.append("        lagna_deg: %s," % fnum(s["lagna_deg"]))
        lines.append(
            "        planet_signs: [%s],"
            % ", ".join(str(x) for x in s["planet_signs"])
        )
        lines.append(
            "        planet_degs: [%s],"
            % ", ".join(fnum(x) for x in s["planet_degs"])
        )
        lines.append("    },")
    lines.append("];")
    lines.append("")
    lines.append("/// Malefic sets referenced by case `variant` indices.")
    lines.append("pub static EXPLICIT_MALEFIC_SETS: &[&[u8]] = &[")
    for ms in MALEFIC_SETS:
        lines.append("    &[%s]," % ", ".join(str(x) for x in ms))
    lines.append("];")
    lines.append("")
    lines.append("#[rustfmt::skip]")
    lines.append("pub static EXPLICIT_CASES: &[ExplicitCase] = &[")
    for case in explicit_cases:
        lines.append(
            '    ExplicitCase { key: "%s", sample: %d, sign: %d, variant: %d, expected: %s },'
            % (
                case["key"],
                case["sample"],
                case["sign"],
                case["variant"],
                "true" if case["expected"] else "false",
            )
        )
    lines.append("];")
    lines.append("")
    lines.append("#[rustfmt::skip]")
    lines.append("pub static EXPLICIT_ERROR_CASES: &[ExplicitErrorCase] = &[")
    for case in explicit_errors:
        lines.append(
            '    ExplicitErrorCase { key: "%s", sample: %d, sign: %d, variant: %d, error: "%s" },'
            % (
                case["key"],
                case["sample"],
                case["sign"],
                case["variant"],
                case["error"],
            )
        )
    lines.append("];")
    lines.append("")

    out_rs = (
        here.parent / "crates" / "jyotish-yogas" / "tests" / "golden_sets.rs"
    )
    out_rs.parent.mkdir(parents=True, exist_ok=True)
    with open(out_rs, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines))

    print("wrote:", out_json)
    print("wrote:", out_rs)
    print("samples:", len(records), "structured kept:", len(rare_distribution))
    for r in records:
        print(
            r["label"],
            "pp=%d catalogue=%d/%d raja=%d pairs=%d rare=%d"
            % (
                len(r["pp_oracle"]),
                len(r["catalogue_expected"]),
                len(r["catalogue_oracle"]),
                len(r["raja_oracle"]),
                len(r["raja_pairs_direct"]),
                len(r["rare_hits"]),
            ),
        )
    print("candidates_tried:", tried)
    print(
        "explicit cases:",
        len(explicit_cases),
        "errors:",
        len(explicit_errors),
        "per-key:",
        dict(sorted(explicit_key_counts.items())),
    )


if __name__ == "__main__":
    main()
