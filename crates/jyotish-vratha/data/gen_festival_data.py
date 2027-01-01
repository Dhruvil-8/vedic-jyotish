#!/usr/bin/env python3
"""Regenerate hindu_festivals.csv from the PyJHora source CSV.

Source (read-only): jhora/data/hindu_festivals_multilingual_unicode_bom.csv
in the PyJHora service repo (AGPL-3.0-or-later, const.py:44 _FESTIVAL_FILE).
Output: hindu_festivals.csv next to this script -- the source file copied
byte-for-byte (BOM, header, and each kept row's raw line) with only rows
whose calendar_type is 3 removed. All 15 original columns are preserved.

Usage:
    py -3.11 gen_festival_data.py [SOURCE_CSV] [OUTPUT_CSV]
Defaults: $PYJHORA_DIR/jhora/data/hindu_festivals_multilingual_unicode_bom.csv
and hindu_festivals.csv beside this script.
"""
import csv
import io
import os
import sys
from collections import Counter
from pathlib import Path

DEFAULT_SOURCE = (
    Path(os.environ.get("PYJHORA_DIR", "PyJHora-HF-Space"))
    / "jhora"
    / "data"
    / "hindu_festivals_multilingual_unicode_bom.csv"
)
EXPECTED_HEADER = [
    "Festival_name",
    "Tithi",
    "Nakshatra",
    "month",
    "day",
    "weekday",
    "adhik_maasa",
    "calendar_type",
    "icon_file",
    "Festival_en",
    "Festival_ta",
    "Festival_te",
    "Festival_ka",
    "Festival_hi",
    "Festival_ml",
]


def main() -> int:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(DEFAULT_SOURCE)
    output = (
        Path(sys.argv[2])
        if len(sys.argv) > 2
        else Path(__file__).resolve().parent / "hindu_festivals.csv"
    )
    raw = source.read_bytes()
    # Raw physical lines (terminators kept) for byte-for-byte copying.
    lines = raw.splitlines(keepends=True)
    text = raw.decode("utf-8-sig")
    rows = list(csv.reader(io.StringIO(text)))
    if not rows or rows[0] != EXPECTED_HEADER:
        print(f"error: unexpected header {rows[0] if rows else None}", file=sys.stderr)
        return 1
    if len(lines) != len(rows):
        print(
            f"error: {len(lines)} physical lines vs {len(rows)} CSV records "
            "(embedded newlines?) -- aborting to preserve byte-for-byte rows",
            file=sys.stderr,
        )
        return 1
    cal_idx = EXPECTED_HEADER.index("calendar_type")
    kept_lines = [lines[0]]
    for fields, line in zip(rows[1:], lines[1:]):
        if fields[cal_idx].strip() != "3":
            kept_lines.append(line)
    output.write_bytes(b"".join(kept_lines))
    kept = [r for r in rows[1:] if r[cal_idx].strip() != "3"]
    counts = Counter(r[cal_idx].strip() for r in kept)
    print(
        f"wrote {output} ({output.stat().st_size} bytes, {len(kept)} data rows) "
        f"from {source} ({len(raw)} bytes, {len(rows) - 1} data rows); "
        f"kept per calendar_type: {dict(sorted(counts.items()))}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
