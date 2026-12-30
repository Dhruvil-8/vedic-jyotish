#!/usr/bin/env python3
"""Safe, deploy-only synchronizer for the vedic-jyotish Hugging Face Space.

The Space repository needs only the Rust workspace sources, build manifest,
Swiss Ephemeris data and licensing/overview files.  This helper copies that
strict allowlist from this repository into an *existing* Space checkout:

    crates/**, Cargo.toml, Cargo.lock, Dockerfile,
    ephe/sepl_18.se1 + ephe/semo_18.se1 (the Docker runtime subset;
    pass --full-ephe for ephe/**), LICENSE, NOTICE, llms.txt (when
    present), README.md

Everything else is deliberately excluded -- docs/, parity/, lean/,
lean-aeneas/, scripts/, .github/, validation/audit files, target/ and .lake.
Generated build artifacts under crates/ (pkg/, pkg-node/, generated/,
generated-python/, target/, .lake/) are ignored as well.

README.md is special: an existing Hugging Face Space checkout carries YAML
frontmatter at the top of its README.md (title, sdk, app_port, ...).  The
frontmatter from the target checkout is preserved verbatim while the body is
updated from this repository's README.md.  If the target has no frontmatter,
the helper warns and leaves it out rather than inventing metadata.

Safety properties:
  * Dry-run by default.  Nothing in the checkout is modified unless --apply
    is given.
  * No network access, no git invocations, and never any commit or push.
  * Refuses to target this source repository itself or an overlapping path.
  * Symlinks in the source are skipped; writes are atomic file replacements.
  * Stale files inside managed directories are reported but only removed
    when --prune --apply is explicitly requested.

Usage:
    python3 scripts/sync_hf_deploy.py --checkout ../vedic-jyotish-hf
    python3 scripts/sync_hf_deploy.py --checkout ../vedic-jyotish-hf --apply
    python3 scripts/sync_hf_deploy.py --checkout ../vedic-jyotish-hf --dry-run
    python3 scripts/sync_hf_deploy.py --checkout ../vedic-jyotish-hf --apply --prune
    python3 scripts/sync_hf_deploy.py --checkout ../vedic-jyotish-hf --apply --full-ephe

Exit status: 0 on success (including a dry-run with pending changes), 1 on
preflight/IO errors, 2 on invalid arguments.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import stat
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

# Top-level deployable allowlist.  `llms.txt` is optional; the rest must exist
# in the source repository.
REQUIRED_TOP_LEVEL_FILES = (
    "Cargo.toml",
    "Cargo.lock",
    "Dockerfile",
    "LICENSE",
    "NOTICE",
    "README.md",
)
OPTIONAL_TOP_LEVEL_FILES = ("llms.txt",)
TOP_LEVEL_DIRS = ("crates", "ephe")
# The Docker runtime copies these two century files (1800-2399). Shipping
# only this subset keeps a Space repo ~7 MB instead of ~57 MB; --full-ephe
# copies all ephe/** files when a full local data mirror is wanted.
MINIMAL_EPHE_FILES = frozenset(
    {Path("ephe/sepl_18.se1"), Path("ephe/semo_18.se1")}
)

# Never copied from source, and pruned while scanning target for stale files.
EXCLUDED_DIR_NAMES = frozenset(
    {
        ".git",
        ".github",
        ".idea",
        ".lake",
        ".pytest_cache",
        ".vscode",
        "__pycache__",
        "dist",
        "docs",
        "generated",
        "generated-python",
        "lean",
        "lean-aeneas",
        "node_modules",
        "parity",
        "pkg",
        "pkg-node",
        "scripts",
        "target",
    }
)
EXCLUDED_FILE_NAMES = frozenset(
    {
        ".DS_Store",
        "Thumbs.db",
        "desktop.ini",
        ".env",
    }
)
EXCLUDED_FILE_SUFFIXES = (
    ".bak",
    ".lc",
    ".log",
    ".olean",
    ".pyc",
    ".swp",
    ".swo",
    ".tmp",
)
# Documentation/evidence files under crates/ that are validation or audit
# artifacts rather than build inputs.  Source-code files (e.g. src/*.rs) are
# not affected even if their name happens to contain "audit".
AUDIT_VALIDATION_RE = re.compile(
    r"(?:^|[._-])(?:audit|validation)(?:[._-]|$)", re.IGNORECASE
)
AUDIT_VALIDATION_SUFFIXES = frozenset(
    {".csv", ".html", ".json", ".log", ".md", ".out", ".txt"}
)


class SyncError(RuntimeError):
    """Fatal preflight or filesystem error."""


@dataclass
class Action:
    rel: Path
    kind: str  # "add" | "update" | "keep" | "stale"
    detail: str = ""


def split_frontmatter(text: str) -> tuple[str, str]:
    """Split a leading YAML frontmatter block from Markdown text.

    Returns (frontmatter_including_delimiters_and_newline, body).  If the text
    does not start with a complete `--- ... ---` block, returns ("", text).
    """
    lines = text.splitlines(keepends=True)
    if not lines or lines[0].rstrip("\r\n") != "---":
        return "", text
    for idx in range(1, len(lines)):
        if lines[idx].rstrip("\r\n") == "---":
            return "".join(lines[: idx + 1]), "".join(lines[idx + 1 :])
    return "", text


def compose_readme(frontmatter: str, body: str) -> bytes:
    """Combine preserved frontmatter with the source README body."""
    if not frontmatter:
        return body.encode("utf-8")
    if not frontmatter.endswith(("\n", "\r")):
        newline = "\r\n" if "\r\n" in frontmatter else "\n"
        frontmatter += newline
    # Keep one blank line between the YAML block and the Markdown body.
    newline = "\r\n" if "\r\n" in frontmatter else "\n"
    if not frontmatter.endswith(newline * 2):
        frontmatter += newline
    return (frontmatter + body.lstrip("\r\n")).encode("utf-8")


def is_excluded_file(rel: Path) -> str | None:
    """Return an exclusion reason for a relative path, or None if allowed."""
    for part in rel.parts[:-1]:
        if part in EXCLUDED_DIR_NAMES:
            return f"excluded directory '{part}'"
    name = rel.name
    if name in EXCLUDED_FILE_NAMES or name.startswith(".env."):
        return "excluded local/editor file"
    lowered = name.lower()
    if lowered.endswith(EXCLUDED_FILE_SUFFIXES):
        return "excluded temporary/build artifact"
    if rel.suffix.lower() in AUDIT_VALIDATION_SUFFIXES and AUDIT_VALIDATION_RE.search(name):
        return "excluded validation/audit artifact"
    if rel.suffix.lower() in AUDIT_VALIDATION_SUFFIXES and any(
        AUDIT_VALIDATION_RE.search(part) for part in rel.parts[:-1]
    ):
        return "excluded validation/audit directory"
    return None


def collect_source(source: Path, full_ephe: bool = False) -> tuple[dict[Path, Path], list[str]]:
    """Collect deployable regular files from source, keyed by relative path."""
    warnings: list[str] = []
    files: dict[Path, Path] = {}

    for name in REQUIRED_TOP_LEVEL_FILES:
        path = source / name
        if path.is_symlink():
            raise SyncError(f"required source file is a symlink: {path}")
        if not path.is_file():
            raise SyncError(f"required source file is missing: {path}")
        files[Path(name)] = path

    for name in OPTIONAL_TOP_LEVEL_FILES:
        path = source / name
        if path.is_symlink():
            warnings.append(f"skipping symlink: {path}")
        elif path.is_file():
            files[Path(name)] = path
        elif path.exists():
            warnings.append(f"skipping non-file optional path: {path}")

    for dirname in TOP_LEVEL_DIRS:
        root = source / dirname
        if root.is_symlink() or not root.is_dir():
            raise SyncError(f"required source directory is missing: {root}")
        for path in sorted(root.rglob("*")):
            rel = path.relative_to(source)
            if path.is_symlink():
                warnings.append(f"skipping symlink: {rel.as_posix()}")
                continue
            if path.is_dir():
                continue
            if not path.is_file():
                warnings.append(f"skipping non-regular file: {rel.as_posix()}")
                continue
            reason = is_excluded_file(rel)
            if reason is not None:
                continue
            if dirname == "ephe" and not full_ephe and rel not in MINIMAL_EPHE_FILES:
                continue
            files[rel] = path

    return files, warnings


def files_equal(src: Path, dst: Path) -> bool:
    """Compare two regular files by size and content (chunked)."""
    try:
        if src.stat().st_size != dst.stat().st_size:
            return False
        with src.open("rb") as fsrc, dst.open("rb") as fdst:
            while True:
                a = fsrc.read(1024 * 1024)
                b = fdst.read(1024 * 1024)
                if a != b:
                    return False
                if not a:
                    return True
    except OSError:
        return False


def bytes_equal(data: bytes, dst: Path) -> bool:
    try:
        if dst.stat().st_size != len(data):
            return False
        return dst.read_bytes() == data
    except OSError:
        return False


def atomic_write(dst: Path, src: Path | None = None, data: bytes | None = None) -> None:
    """Atomically write bytes or copy src to dst, preserving src file mode."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{dst.name}.", dir=str(dst.parent))
    tmp = Path(tmp_name)
    try:
        if data is not None:
            with os.fdopen(fd, "wb") as fh:
                fh.write(data)
            mode = 0o644
        else:
            os.close(fd)
            assert src is not None
            shutil.copyfile(src, tmp)
            mode = stat.S_IMODE(src.stat().st_mode)
        os.chmod(tmp, mode)
        os.replace(tmp, dst)
    except Exception:
        try:
            tmp.unlink()
        except OSError:
            pass
        raise


def validate_paths(source: Path, checkout: Path) -> None:
    source_r = source.resolve()
    checkout_r = checkout.resolve()
    if not source_r.is_dir():
        raise SyncError(f"source repository not found: {source}")
    if not checkout_r.exists():
        raise SyncError(f"checkout directory does not exist: {checkout}")
    if not checkout_r.is_dir():
        raise SyncError(f"checkout path is not a directory: {checkout}")
    if source_r == checkout_r:
        raise SyncError("refusing to sync into the source repository itself")
    if source_r in checkout_r.parents or checkout_r in source_r.parents:
        raise SyncError("source and checkout directories must not overlap")


def scan_stale(checkout: Path, expected: set[Path]) -> list[Path]:
    """Find files under managed dirs in checkout that are not in source."""
    stale: list[Path] = []
    for dirname in TOP_LEVEL_DIRS:
        root = checkout / dirname
        if not root.is_dir() or root.is_symlink():
            continue
        for current, dirnames, filenames in os.walk(root, followlinks=False):
            current_path = Path(current)
            dirnames[:] = sorted(
                d
                for d in dirnames
                if d not in EXCLUDED_DIR_NAMES
                and not (current_path / d).is_symlink()
            )
            for filename in sorted(filenames):
                path = current_path / filename
                rel = path.relative_to(checkout)
                if path.is_symlink():
                    continue
                if rel in expected:
                    continue
                if is_excluded_file(rel) is not None:
                    continue
                stale.append(rel)
    return sorted(stale)


def remove_stale(checkout: Path, stale: list[Path]) -> None:
    for rel in stale:
        path = checkout / rel
        try:
            path.unlink()
        except OSError as exc:
            raise SyncError(f"could not remove stale file {rel}: {exc}") from exc
        parent = path.parent
        for managed in (checkout / d for d in TOP_LEVEL_DIRS):
            stop = managed.resolve()
            cur = parent
            while True:
                try:
                    cur_r = cur.resolve()
                except OSError:
                    break
                if cur_r == stop or stop not in cur_r.parents:
                    break
                try:
                    cur.rmdir()
                except OSError:
                    break
                cur = cur.parent


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Deploy-only sync from this repository into an existing Hugging "
            "Face Space checkout. Dry-run by default; never runs git or network."
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__.split("Usage:", 1)[1].split("Exit status:", 1)[0].strip(),
    )
    parser.add_argument(
        "--checkout",
        required=True,
        type=Path,
        help="path to the existing Hugging Face Space checkout (target)",
    )
    parser.add_argument(
        "--source",
        type=Path,
        default=REPO_ROOT,
        help="source repository root (default: parent of scripts/)",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--apply",
        action="store_true",
        help="write planned file additions/updates to --checkout",
    )
    mode.add_argument(
        "--dry-run",
        action="store_true",
        help="report planned changes without writing (default)",
    )
    parser.add_argument(
        "--prune",
        action="store_true",
        help="with --apply, remove stale files under crates/ and ephe/",
    )
    parser.add_argument(
        "--full-ephe",
        action="store_true",
        help="sync all ephe/** files instead of only sepl_18.se1 + semo_18.se1",
    )
    args = parser.parse_args(argv)

    apply = bool(args.apply)
    source = args.source.expanduser()
    checkout = args.checkout.expanduser()

    try:
        validate_paths(source, checkout)
        source = source.resolve()
        checkout = checkout.resolve()

        files, warnings = collect_source(source, full_ephe=args.full_ephe)
        expected = set(files.keys())

        # README.md: preserve YAML frontmatter from the existing target.
        try:
            source_readme = files[Path("README.md")].read_bytes().decode("utf-8")
        except UnicodeDecodeError as exc:
            raise SyncError(f"source README.md is not UTF-8: {exc}") from exc
        source_fm, source_body = split_frontmatter(source_readme)
        target_readme = checkout / "README.md"
        target_fm = ""
        if target_readme.is_symlink():
            raise SyncError(f"target README.md is a symlink: {target_readme}")
        if target_readme.exists():
            if not target_readme.is_file():
                raise SyncError(f"target README.md is not a regular file: {target_readme}")
            try:
                target_text = target_readme.read_bytes().decode("utf-8")
            except UnicodeDecodeError as exc:
                raise SyncError(f"target README.md is not UTF-8: {exc}") from exc
            target_fm, _target_body = split_frontmatter(target_text)
            if not target_fm:
                warnings.append(
                    "target README.md has no YAML frontmatter; copying source README without frontmatter"
                )
        else:
            if not source_fm:
                warnings.append(
                    "target README.md does not exist; creating it from source README without HF frontmatter"
                )
        preserved_fm = target_fm or source_fm
        readme_bytes = compose_readme(preserved_fm, source_body)
        files = {k: v for k, v in files.items() if k != Path("README.md")}

        actions: list[Action] = []
        writes: list[tuple[Path, Path | None, bytes | None]] = []
        conflicts: list[str] = []

        # Plan README first.
        dest_readme = checkout / "README.md"
        if dest_readme.is_symlink():
            conflicts.append("README.md is a symlink in target")
        elif dest_readme.exists() and not dest_readme.is_file():
            conflicts.append("README.md is not a regular file in target")
        else:
            if not dest_readme.exists():
                actions.append(
                    Action(
                        Path("README.md"),
                        "add",
                        "preserved HF frontmatter" if preserved_fm else "no frontmatter found",
                    )
                )
                writes.append((dest_readme, None, readme_bytes))
            elif bytes_equal(readme_bytes, dest_readme):
                actions.append(
                    Action(
                        Path("README.md"),
                        "keep",
                        "preserved HF frontmatter" if target_fm else "no frontmatter found",
                    )
                )
            else:
                actions.append(
                    Action(
                        Path("README.md"),
                        "update",
                        "body updated; preserved HF frontmatter"
                        if target_fm
                        else "body updated; no frontmatter found",
                    )
                )
                writes.append((dest_readme, None, readme_bytes))

        for rel in sorted(files):
            src = files[rel]
            dst = checkout / rel
            if dst.is_symlink():
                conflicts.append(f"{rel.as_posix()} is a symlink in target")
                continue
            if dst.exists() and not dst.is_file():
                conflicts.append(f"{rel.as_posix()} is not a regular file in target")
                continue
            if not dst.exists():
                actions.append(Action(rel, "add"))
                writes.append((dst, src, None))
            elif files_equal(src, dst):
                actions.append(Action(rel, "keep"))
            else:
                actions.append(Action(rel, "update"))
                writes.append((dst, src, None))

        stale = scan_stale(checkout, expected)
        for rel in stale:
            actions.append(Action(rel, "stale"))

        if conflicts:
            for conflict in conflicts:
                print(f"ERROR: {conflict}", file=sys.stderr)
            raise SyncError(
                f"{len(conflicts)} target path conflict(s); no files were written"
            )

        mode_label = "apply" if apply else "dry-run"
        print(f"HF deploy sync ({mode_label})")
        print(f"  source:   {source}")
        print(f"  checkout: {checkout}")
        print()

        for warning in warnings:
            print(f"WARN: {warning}", file=sys.stderr)

        for action in sorted(actions, key=lambda a: a.rel.as_posix()):
            detail = f" ({action.detail})" if action.detail else ""
            print(f"{action.kind.upper():6} {action.rel.as_posix()}{detail}")

        adds = sum(a.kind == "add" for a in actions)
        updates = sum(a.kind == "update" for a in actions)
        keeps = sum(a.kind == "keep" for a in actions)

        written = 0
        pruned = 0
        if apply:
            for dst, src, data in writes:
                atomic_write(dst, src=src, data=data)
                written += 1
            if args.prune and stale:
                remove_stale(checkout, stale)
                pruned = len(stale)
        elif args.prune and stale:
            print(
                f"\nDry-run: --prune would remove {len(stale)} stale file(s) "
                "(rerun with --apply --prune)."
            )

        print()
        print(
            f"Summary: {adds} to add, {updates} to update, {keeps} unchanged, "
            f"{len(stale)} stale"
        )
        if apply:
            print(
                f"Applied: {written} file(s) written, {pruned} stale file(s) pruned."
            )
        else:
            print("Dry-run: no files were written (use --apply to write).")
        print("Git: no commit, push, checkout, or network operation was performed.")
        return 0
    except SyncError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    except OSError as exc:
        print(f"ERROR: filesystem operation failed: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
