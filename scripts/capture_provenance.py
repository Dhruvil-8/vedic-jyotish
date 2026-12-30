#!/usr/bin/env python3
"""Capture reproducibility provenance for vedic-jyotish runs.

Collects available toolchain, platform, repository, dependency, and ephemeris
provenance into a single JSON document.  Missing optional tools (rustc, Lean,
Aeneas, pyswisseph, PyJHora, ...) are recorded as unavailable rather than
causing a failure, so the script is safe to run locally and in CI.

Usage:
    python3 scripts/capture_provenance.py                 # JSON -> stdout, summary -> stderr
    python3 scripts/capture_provenance.py -o prov.json    # JSON -> prov.json, summary -> stdout

The generated JSON is diagnostic/evidence output and should not be committed.
Only the Python standard library is required (Python 3.11+).
"""

from __future__ import annotations

import argparse
import datetime as _dt
import hashlib
import importlib.metadata
import importlib.util
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

try:  # Python 3.11+
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - fallback for older Python
    tomllib = None  # type: ignore[assignment]

SCHEMA = "vedic-jyotish-provenance/1"


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _command_env() -> dict[str, str]:
    """Return an env with common user-local toolchain bin dirs prepended."""
    env = dict(os.environ)
    parts = env.get("PATH", "").split(os.pathsep) if env.get("PATH") else []
    for candidate in (Path.home() / ".elan" / "bin", Path.home() / ".cargo" / "bin"):
        if candidate.is_dir() and str(candidate) not in parts:
            parts.insert(0, str(candidate))
    env["PATH"] = os.pathsep.join(parts)
    return env


def _which(name: str) -> str | None:
    return shutil.which(name, path=_command_env().get("PATH"))


def _run(
    argv: list[str],
    *,
    cwd: Path | None = None,
    timeout: int = 20,
) -> tuple[int, str, str] | None:
    """Run a command, returning (returncode, stdout, stderr) or None."""
    exe = argv[0]
    if os.sep not in exe and (os.altsep is None or os.altsep not in exe):
        resolved = _which(exe)
        if resolved is None:
            return None
        cmd = [resolved, *argv[1:]]
    else:
        if not Path(exe).exists():
            return None
        cmd = argv
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(cwd) if cwd is not None else None,
            env=_command_env(),
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return proc.returncode, proc.stdout, proc.stderr
    except (OSError, subprocess.TimeoutExpired):
        return None


def _first_line(result: tuple[int, str, str] | None) -> str | None:
    if result is None:
        return None
    _rc, stdout, stderr = result
    text = (stdout or stderr).strip()
    if not text:
        return None
    return text.splitlines()[0].strip()


def _version_command(
    argv: list[str], *, cwd: Path | None = None
) -> tuple[str | None, int | None, str | None]:
    result = _run(argv, cwd=cwd)
    if result is None:
        return None, None, None
    rc, stdout, stderr = result
    text = (stdout or stderr).strip()
    line = text.splitlines()[0].strip() if text else None
    return line, rc, None


def _git_provenance(repo: Path) -> dict[str, Any]:
    info: dict[str, Any] = {
        "available": False,
        "path": str(repo),
        "commit": None,
        "short_commit": None,
        "branch": None,
        "describe": None,
        "commit_timestamp": None,
        "subject": None,
        "dirty": None,
        "dirty_file_count": 0,
        "dirty_files": [],
    }
    if _which("git") is None:
        return info
    inside = _run(["git", "-C", str(repo), "rev-parse", "--is-inside-work-tree"])
    if not inside or inside[0] != 0 or inside[1].strip() != "true":
        return info

    info["available"] = True
    commit = _first_line(
        _run(["git", "-C", str(repo), "rev-parse", "HEAD"])
    )
    info["commit"] = commit
    info["short_commit"] = _first_line(
        _run(["git", "-C", str(repo), "rev-parse", "--short", "HEAD"])
    )
    info["branch"] = _first_line(
        _run(["git", "-C", str(repo), "rev-parse", "--abbrev-ref", "HEAD"])
    )
    info["describe"] = _first_line(
        _run(["git", "-C", str(repo), "describe", "--always", "--dirty", "--tags"])
    )
    info["commit_timestamp"] = _first_line(
        _run(["git", "-C", str(repo), "log", "-1", "--format=%cI"])
    )
    info["subject"] = _first_line(
        _run(["git", "-C", str(repo), "log", "-1", "--format=%s"])
    )
    status = _run(["git", "-C", str(repo), "status", "--porcelain"])
    if status and status[0] == 0:
        lines = [line for line in status[1].splitlines() if line.strip()]
        info["dirty"] = bool(lines)
        info["dirty_file_count"] = len(lines)
        info["dirty_files"] = lines[:100]
        if len(lines) > 100:
            info["dirty_files_truncated"] = True
    return info


def _os_provenance() -> dict[str, Any]:
    uname = platform.uname()
    libc_name, libc_version = platform.libc_ver()
    distro: dict[str, str | None] = {
        "pretty_name": None,
        "id": None,
        "version_id": None,
        "version_codename": None,
    }
    for candidate in (Path("/etc/os-release"), Path("/usr/lib/os-release")):
        if not candidate.is_file():
            continue
        try:
            text = candidate.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        values: dict[str, str] = {}
        for line in text.splitlines():
            if "=" not in line or line.lstrip().startswith("#"):
                continue
            key, value = line.split("=", 1)
            value = value.strip().strip('"').strip("'")
            values[key.strip()] = value
        distro = {
            "pretty_name": values.get("PRETTY_NAME"),
            "id": values.get("ID"),
            "version_id": values.get("VERSION_ID"),
            "version_codename": values.get("VERSION_CODENAME"),
        }
        break
    return {
        "system": uname.system,
        "node": uname.node,
        "release": uname.release,
        "version": uname.version,
        "machine": uname.machine,
        "processor": uname.processor or None,
        "platform": platform.platform(),
        "python_platform": sys.platform,
        "distro": distro,
        "libc": {"name": libc_name or None, "version": libc_version or None},
    }


def _distribution_version(names: tuple[str, ...]) -> str | None:
    for name in names:
        try:
            return importlib.metadata.version(name)
        except importlib.metadata.PackageNotFoundError:
            continue
    return None


def _module_path(names: tuple[str, ...]) -> str | None:
    for name in names:
        try:
            spec = importlib.util.find_spec(name)
        except (ImportError, ValueError):
            continue
        if spec is not None and spec.origin and spec.origin not in ("built-in", "frozen"):
            return spec.origin
    return None


def _python_provenance(root: Path) -> dict[str, Any]:
    # pyswisseph is imported as `swisseph`; the PyPI distribution is pyswisseph.
    pyswisseph_dist = _distribution_version(("pyswisseph", "swisseph"))
    pyswisseph_module_path = _module_path(("swisseph",))
    pyswisseph_module_version = None
    if pyswisseph_module_path is not None:
        try:
            import swisseph  # type: ignore[import-not-found]

            pyswisseph_module_version = getattr(
                swisseph, "version", getattr(swisseph, "__version__", None)
            )
            if pyswisseph_module_version is not None:
                pyswisseph_module_version = str(pyswisseph_module_version)
        except Exception:  # noqa: BLE001 - best-effort probe only
            pass
    pyswisseph_version = pyswisseph_dist or pyswisseph_module_version

    pyjhora_dist = _distribution_version(("PyJHora", "pyjhora", "jphora"))
    pyjhora_module_path = _module_path(("jhora",))
    pyjhora_env = os.environ.get("PYJHORA_DIR")
    pyjhora_dir = Path(pyjhora_env).expanduser() if pyjhora_env else None
    pyjhora_checkout: dict[str, Any] = {
        "path": str(pyjhora_dir) if pyjhora_dir is not None else None,
        "present": bool(pyjhora_dir is not None and pyjhora_dir.is_dir()),
        "version": None,
        "git": None,
    }
    if pyjhora_dir is not None and pyjhora_dir.is_dir():
        pyproject = pyjhora_dir / "pyproject.toml"
        if pyproject.is_file() and tomllib is not None:
            try:
                data = tomllib.loads(pyproject.read_text(encoding="utf-8"))
                pyjhora_checkout["version"] = (
                    data.get("project", {}).get("version")
                    or data.get("tool", {}).get("poetry", {}).get("version")
                )
            except Exception:  # noqa: BLE001 - optional metadata
                pass
        git = _git_provenance(pyjhora_dir)
        pyjhora_checkout["git"] = {
            "commit": git.get("commit"),
            "short_commit": git.get("short_commit"),
            "branch": git.get("branch"),
            "dirty": git.get("dirty"),
            "commit_timestamp": git.get("commit_timestamp"),
        }

    return {
        "version": platform.python_version(),
        "implementation": platform.python_implementation(),
        "executable": sys.executable,
        "packages": {
            "pyswisseph": {
                "available": bool(pyswisseph_version or pyswisseph_module_path),
                "version": pyswisseph_version,
                "distribution_version": pyswisseph_dist,
                "module_version": pyswisseph_module_version,
                "module_path": pyswisseph_module_path,
            },
            "PyJHora": {
                "available": bool(
                    pyjhora_dist
                    or pyjhora_module_path
                    or pyjhora_checkout["present"]
                ),
                "version": pyjhora_dist or pyjhora_checkout["version"],
                "distribution_version": pyjhora_dist,
                "module_path": pyjhora_module_path,
                "checkout": pyjhora_checkout,
            },
        },
        "environment": {
            "PYJHORA_DIR": pyjhora_env,
            "EPHE_DIR": os.environ.get("EPHE_DIR"),
            "JHORA_EPHE_DIR": os.environ.get("JHORA_EPHE_DIR"),
            "PYJHORA_RUST_DIR": os.environ.get("PYJHORA_RUST_DIR"),
        },
    }


def _load_toml(path: Path) -> dict[str, Any] | None:
    if tomllib is None or not path.is_file():
        return None
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except Exception:  # noqa: BLE001 - malformed or unexpected TOML
        return None


def _discover_sweph_source(name: str, version: str) -> dict[str, Any] | None:
    cargo_home = Path(
        os.environ.get("CARGO_HOME", str(Path.home() / ".cargo"))
    ).expanduser()
    registry = cargo_home / "registry" / "src"
    candidates: list[Path] = []
    if registry.is_dir():
        candidates.extend(sorted(registry.glob(f"*/{name}-{version}")))
    for candidate in candidates:
        if not candidate.is_dir():
            continue
        info: dict[str, Any] = {"path": str(candidate)}
        manifest = _load_toml(candidate / "Cargo.toml")
        if manifest:
            package = manifest.get("package", {})
            info["description"] = package.get("description")
            info["version"] = package.get("version")
        upstream = candidate / "vendor" / "UPSTREAM_COMMIT"
        if upstream.is_file():
            try:
                info["upstream_commit"] = upstream.read_text(
                    encoding="utf-8", errors="replace"
                ).strip()
            except OSError:
                pass
        return info
    return None


def _rust_provenance(root: Path) -> dict[str, Any]:
    rustc_line, _, _ = _version_command(["rustc", "--version"])
    cargo_line, _, _ = _version_command(["cargo", "--version"])
    rustc_verbose: dict[str, str] = {}
    verbose_result = _run(["rustc", "-vV"])
    if verbose_result and verbose_result[0] == 0:
        for line in verbose_result[1].splitlines():
            if ":" in line:
                key, value = line.split(":", 1)
                rustc_verbose[key.strip().replace(" ", "_")] = value.strip()

    rustup_active = _first_line(
        _run(["rustup", "show", "active-toolchain"])
    )
    rustup_toolchains: list[str] = []
    toolchain_result = _run(["rustup", "toolchain", "list"])
    if toolchain_result and toolchain_result[0] == 0:
        rustup_toolchains = [
            line.strip()
            for line in toolchain_result[1].splitlines()
            if line.strip()
        ]

    lock_path = root / "Cargo.lock"
    cargo_lock: dict[str, Any] = {
        "path": "Cargo.lock",
        "present": lock_path.is_file(),
        "sha256": None,
        "size_bytes": None,
        "package_count": 0,
        "swiss_packages": [],
        "sweph_sys": None,
    }
    if lock_path.is_file():
        cargo_lock["sha256"] = _sha256_file(lock_path)
        cargo_lock["size_bytes"] = lock_path.stat().st_size
        data = _load_toml(lock_path)
        if data is not None:
            packages = data.get("package", [])
            cargo_lock["package_count"] = len(packages)
            for package in packages:
                name = str(package.get("name", ""))
                lowered = name.lower()
                if not any(
                    marker in lowered
                    for marker in ("sweph", "swisseph", "swiss-ephemeris")
                ):
                    continue
                entry = {
                    "name": name,
                    "version": package.get("version"),
                    "source": package.get("source"),
                    "checksum": package.get("checksum"),
                    "dependencies": package.get("dependencies", []),
                }
                if name == "sweph-sys":
                    source_info = _discover_sweph_source(
                        name, str(package.get("version", ""))
                    )
                    if source_info is not None:
                        entry["vendored_source"] = source_info
                    cargo_lock["sweph_sys"] = entry
                cargo_lock["swiss_packages"].append(entry)

    ephem_manifest_path = root / "crates" / "jyotish-ephem" / "Cargo.toml"
    ephem_manifest = _load_toml(ephem_manifest_path)
    declared_dependency = None
    if ephem_manifest is not None:
        declared_dependency = (
            ephem_manifest.get("dependencies", {}).get("sweph-sys")
        )

    return {
        "rustc": rustc_line,
        "cargo": cargo_line,
        "rustc_verbose": rustc_verbose,
        "rustup_active_toolchain": rustup_active,
        "rustup_toolchains": rustup_toolchains,
        "cargo_lock": cargo_lock,
        "jyotish_ephem_sweph_sys_dependency": declared_dependency,
    }


def _toolchain_munged(name: str) -> str:
    """Map an elan toolchain name to its ~/.elan/toolchains directory name."""
    return name.replace("/", "--").replace(":", "---")


def _lean_provenance(root: Path) -> dict[str, Any]:
    declarations: dict[str, str | None] = {}
    for rel in ("lean/lean-toolchain", "lean-aeneas/lean-toolchain"):
        path = root / rel
        if path.is_file():
            declarations[rel] = path.read_text(encoding="utf-8").strip()
        else:
            declarations[rel] = None

    elan_version, _, _ = _version_command(["elan", "--version"])
    lean_global, _, _ = _version_command(["lean", "--version"])
    lake_global, _, _ = _version_command(["lake", "--version"])

    project_versions: dict[str, Any] = {}
    for project, rel in (("lean", "lean/lean-toolchain"), ("lean-aeneas", "lean-aeneas/lean-toolchain")):
        proj_dir = root / project
        toolchain = declarations.get(rel)
        installed_dir = None
        installed = False
        if toolchain:
            munged = _toolchain_munged(toolchain)
            candidate = Path.home() / ".elan" / "toolchains" / munged
            installed_dir = str(candidate)
            installed = candidate.is_dir()
        entry: dict[str, Any] = {
            "path": project,
            "present": proj_dir.is_dir(),
            "declared_toolchain": toolchain,
            "toolchain_installed": installed,
            "toolchain_dir": installed_dir,
            "lean_version": None,
            "lake_version": None,
        }
        if proj_dir.is_dir() and installed:
            lean_version, _, _ = _version_command(["lean", "--version"], cwd=proj_dir)
            lake_version, _, _ = _version_command(["lake", "--version"], cwd=proj_dir)
            entry["lean_version"] = lean_version
            entry["lake_version"] = lake_version
        project_versions[project] = entry

    installed_toolchains: list[str] = []
    toolchains = _run(["elan", "toolchain", "list"])
    if toolchains and toolchains[0] == 0:
        installed_toolchains = [
            line.strip()
            for line in toolchains[1].splitlines()
            if line.strip()
        ]

    # Aeneas backend: env override wins; otherwise report the lakefile fallback.
    lakefile = root / "lean-aeneas" / "lakefile.lean"
    default_backend = None
    if lakefile.is_file():
        match = re.search(
            r'getD\s+"([^"]+)"',
            lakefile.read_text(encoding="utf-8", errors="replace"),
        )
        if match:
            default_backend = match.group(1)
    env_backend = os.environ.get("AENEAS_BACKEND_DIR")
    preferred_backend = env_backend or default_backend
    backend_present = bool(
        preferred_backend and Path(preferred_backend).expanduser().is_dir()
    )
    aeneas_exe: str | None = None
    if backend_present and preferred_backend:
        backend_path = Path(preferred_backend).expanduser()
        candidate = backend_path.parent.parent / "aeneas"
        if candidate.is_file() and os.access(candidate, os.X_OK):
            aeneas_exe = str(candidate)
    if aeneas_exe is None:
        aeneas_exe = _which("aeneas")
    aeneas_version = None
    if aeneas_exe is not None:
        result = _run([aeneas_exe, "-version"])
        if result is not None:
            text = (result[1] or result[2]).strip()
            if result[0] == 0 and text:
                aeneas_version = text.splitlines()[0].strip()

    charon_exe: str | None = None
    if backend_present and preferred_backend:
        candidate = Path(preferred_backend).expanduser().parent.parent / "charon"
        if candidate.is_file() and os.access(candidate, os.X_OK):
            charon_exe = str(candidate)
    if charon_exe is None:
        charon_exe = _which("charon")

    return {
        "elan": {"available": elan_version is not None, "version": elan_version},
        "lean_global": {
            "available": lean_global is not None,
            "version": lean_global,
        },
        "lake_global": {
            "available": lake_global is not None,
            "version": lake_global,
        },
        "toolchain_declarations": declarations,
        "installed_toolchains": installed_toolchains,
        "projects": project_versions,
        "aeneas": {
            "backend_dir_env": env_backend,
            "lakefile_default_backend_dir": default_backend,
            "backend_dir": preferred_backend,
            "backend_dir_present": backend_present,
            "executable": aeneas_exe,
            "version": aeneas_version,
            "charon_executable": charon_exe,
        },
    }


def _ephemeris_provenance(
    root: Path, ephe_override: str | None
) -> dict[str, Any]:
    source: str | None = None
    chosen: Path | None = None
    if ephe_override:
        chosen = Path(ephe_override).expanduser()
        source = "cli"
    elif (root / "ephe").is_dir():
        chosen = root / "ephe"
        source = "repo"
    else:
        for env_name in ("EPHE_DIR", "JHORA_EPHE_DIR"):
            value = os.environ.get(env_name)
            if value:
                candidate = Path(value).expanduser()
                if candidate.is_dir():
                    chosen = candidate
                    source = f"env:{env_name}"
                    break

    info: dict[str, Any] = {
        "source": source,
        "directory": None,
        "present": False,
        "se1_count": 0,
        "total_bytes": 0,
        "aggregate_sha256": None,
        "files": [],
    }
    if chosen is None or not chosen.is_dir():
        return info

    try:
        relative = chosen.resolve().relative_to(root.resolve())
        info["directory"] = str(relative)
    except ValueError:
        info["directory"] = str(chosen)
    info["present"] = True

    files: list[dict[str, Any]] = []
    for path in sorted(chosen.rglob("*.se1")):
        if not path.is_file():
            continue
        try:
            size = path.stat().st_size
            digest = _sha256_file(path)
        except OSError:
            continue
        try:
            display = str(path.resolve().relative_to(root.resolve()))
        except ValueError:
            display = str(path)
        files.append(
            {"path": display, "size_bytes": size, "sha256": digest}
        )
    files.sort(key=lambda entry: entry["path"])
    info["files"] = files
    info["se1_count"] = len(files)
    info["total_bytes"] = sum(entry["size_bytes"] for entry in files)
    digest = hashlib.sha256()
    for entry in files:
        digest.update(
            f"{entry['path']}\t{entry['size_bytes']}\t{entry['sha256']}\n".encode(
                "utf-8"
            )
        )
    info["aggregate_sha256"] = digest.hexdigest()
    return info


def _repository_provenance(root: Path) -> dict[str, Any]:
    cargo_manifest = _load_toml(root / "Cargo.toml")
    workspace_version = None
    if cargo_manifest is not None:
        workspace_version = (
            cargo_manifest.get("workspace", {})
            .get("package", {})
            .get("version")
        )

    api_version = None
    rest_rs = root / "crates" / "jyotish-api" / "src" / "rest.rs"
    if rest_rs.is_file():
        match = re.search(
            r'pub\s+const\s+VERSION\s*:\s*&str\s*=\s*"([^"]+)"',
            rest_rs.read_text(encoding="utf-8", errors="replace"),
        )
        if match:
            api_version = match.group(1)

    openapi_summary: dict[str, Any] = {
        "present": False,
        "info_version": None,
        "path_count": 0,
        "operation_count": 0,
    }
    openapi_path = root / "docs" / "openapi.json"
    if openapi_path.is_file():
        openapi_summary["present"] = True
        try:
            openapi = json.loads(openapi_path.read_text(encoding="utf-8"))
            paths = openapi.get("paths", {})
            if isinstance(paths, dict):
                openapi_summary["path_count"] = len(paths)
                methods = {
                    "get",
                    "post",
                    "put",
                    "delete",
                    "patch",
                    "head",
                    "options",
                    "trace",
                }
                openapi_summary["operation_count"] = sum(
                    1
                    for item in paths.values()
                    if isinstance(item, dict)
                    for method in item
                    if method in methods
                )
            openapi_summary["info_version"] = openapi.get("info", {}).get(
                "version"
            )
        except Exception:  # noqa: BLE001 - provenance is best effort
            pass

    artifact_paths = (
        "Cargo.toml",
        "Cargo.lock",
        "docs/API.md",
        "docs/openapi.json",
        "lean/LeanSpec.lean",
        "lean-aeneas/JyotishCore.lean",
    )
    artifacts: dict[str, dict[str, Any]] = {}
    for rel in artifact_paths:
        path = root / rel
        if path.is_file():
            artifacts[rel] = {
                "present": True,
                "size_bytes": path.stat().st_size,
                "sha256": _sha256_file(path),
            }
        else:
            artifacts[rel] = {"present": False, "size_bytes": None, "sha256": None}

    return {
        "workspace_version": workspace_version,
        "api_version": api_version,
        "openapi": openapi_summary,
        "artifacts": artifacts,
    }


def capture(root: Path, *, ephe_dir: str | None = None) -> dict[str, Any]:
    return {
        "schema": SCHEMA,
        "captured_at_utc": _dt.datetime.now(_dt.timezone.utc)
        .isoformat(timespec="seconds")
        .replace("+00:00", "Z"),
        "root": str(root),
        "git": _git_provenance(root),
        "repository": _repository_provenance(root),
        "os": _os_provenance(),
        "python": _python_provenance(root),
        "rust": _rust_provenance(root),
        "lean": _lean_provenance(root),
        "ephemeris": _ephemeris_provenance(root, ephe_dir),
    }


def build_summary(data: dict[str, Any]) -> list[str]:
    lines: list[str] = []
    lines.append(f"Provenance captured at {data['captured_at_utc']}")

    git = data["git"]
    if git.get("available") and git.get("commit"):
        short = git.get("short_commit") or str(git["commit"])[:12]
        branch = git.get("branch") or "detached"
        dirty = "yes" if git.get("dirty") else "no"
        lines.append(f"  git: {short} ({branch}, dirty={dirty})")
    else:
        lines.append("  git: not a git worktree")

    os_info = data["os"]
    distro = os_info.get("distro", {}).get("pretty_name")
    os_bits = [os_info.get("system"), os_info.get("release"), os_info.get("machine")]
    os_text = " ".join(str(bit) for bit in os_bits if bit)
    if distro:
        os_text += f" ({distro})"
    lines.append(f"  OS: {os_text}")

    python = data["python"]
    pysw = python["packages"]["pyswisseph"]
    pyjh = python["packages"]["PyJHora"]
    pysw_text = pysw.get("version") if pysw.get("available") else "absent"
    pyjh_text = pyjh.get("version") if pyjh.get("available") else "absent"
    lines.append(
        f"  Python: {python['version']} (pyswisseph={pysw_text or 'present'}, "
        f"PyJHora={pyjh_text or 'present'})"
    )

    rust = data["rust"]
    lock = rust["cargo_lock"]
    swiss_bits = [
        f"{pkg['name']} {pkg['version']}"
        for pkg in lock.get("swiss_packages", [])
        if pkg.get("name") and pkg.get("version")
    ]
    swiss_text = ", ".join(swiss_bits) if swiss_bits else "not found"
    lines.append(
        f"  Rust: rustc={rust.get('rustc') or 'not found'}; "
        f"cargo={rust.get('cargo') or 'not found'}; Cargo.lock swiss={swiss_text}"
    )
    sweph = lock.get("sweph_sys")
    if isinstance(sweph, dict):
        source = sweph.get("vendored_source") or {}
        upstream = source.get("upstream_commit")
        description = source.get("description")
        extra = []
        if description:
            extra.append(str(description))
        if upstream:
            extra.append(f"upstream={str(upstream)[:12]}")
        if extra:
            lines.append(f"  sweph-sys: {'; '.join(extra)}")

    lean = data["lean"]
    declarations = lean.get("toolchain_declarations", {})
    declared_lean = declarations.get("lean/lean-toolchain")
    declared_aeneas = declarations.get("lean-aeneas/lean-toolchain")
    project_lean = lean.get("projects", {}).get("lean", {})
    active_lean = project_lean.get("lean_version") or lean.get("lean_global", {}).get("version")
    elan_version = lean.get("elan", {}).get("version")
    lines.append(
        f"  Lean: elan={elan_version or 'not found'}; declared={declared_lean or 'unset'}; "
        f"active={active_lean or 'not found'}; lean-aeneas={declared_aeneas or 'unset'}"
    )

    aeneas = lean.get("aeneas", {})
    backend_state = "present" if aeneas.get("backend_dir_present") else "absent"
    lines.append(
        f"  Aeneas: {aeneas.get('version') or 'not found'} "
        f"(backend={backend_state}: {aeneas.get('backend_dir') or 'unset'})"
    )

    eph = data["ephemeris"]
    if eph.get("present"):
        mib = eph["total_bytes"] / (1024 * 1024)
        lines.append(
            f"  Ephemeris: {eph['se1_count']} .se1 files, {mib:.1f} MiB at "
            f"{eph['directory']} (aggregate sha256={eph['aggregate_sha256'][:16]}...)"
        )
    else:
        lines.append("  Ephemeris: no .se1 directory found")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Capture toolchain, dependency, repository and ephemeris provenance "
            "as JSON."
        )
    )
    parser.add_argument(
        "--root",
        default=str(Path(__file__).resolve().parent.parent),
        help="repository root to inspect (default: parent of scripts/)",
    )
    parser.add_argument(
        "-o",
        "--output",
        default=None,
        help="write JSON to PATH instead of stdout (summary still printed)",
    )
    parser.add_argument(
        "--ephe-dir",
        default=None,
        help=(
            "ephemeris directory override (default: <root>/ephe, then "
            "EPHE_DIR, then JHORA_EPHE_DIR)"
        ),
    )
    parser.add_argument(
        "--no-summary",
        action="store_true",
        help="suppress the concise human-readable summary",
    )
    args = parser.parse_args(argv)

    root = Path(args.root).expanduser().resolve()
    if not root.is_dir():
        print(f"ERROR: root directory not found: {root}", file=sys.stderr)
        return 2

    data = capture(root, ephe_dir=args.ephe_dir)
    payload = json.dumps(data, indent=2, ensure_ascii=False) + "\n"

    if args.output:
        output_path = Path(args.output).expanduser()
        try:
            output_path.parent.mkdir(parents=True, exist_ok=True)
            output_path.write_text(payload, encoding="utf-8")
        except OSError as exc:
            print(f"ERROR: could not write {output_path}: {exc}", file=sys.stderr)
            return 2
        summary_stream = sys.stdout
    else:
        sys.stdout.write(payload)
        summary_stream = sys.stderr

    if not args.no_summary:
        for line in build_summary(data):
            print(line, file=summary_stream)
    return 0


if __name__ == "__main__":
    sys.exit(main())
