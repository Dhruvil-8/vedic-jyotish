#!/usr/bin/env python3
"""OpenAPI / documented API contract checks for the Rust REST + MCP service.

This is a static contract gate (no server build or network needed).  It checks:

* `docs/openapi.json` is an OpenAPI 3.1 document with resolvable local `$ref`s,
  well-formed operations/responses, valid path parameters, and unique
  operationIds.
* The OpenAPI path/method inventory matches the axum router in
  `crates/jyotish-api/src/rest.rs` (test-only routes are reported and ignored).
* The REST endpoint tables in `docs/API.md` match the Rust router, and the MCP
  transport paths documented in section 5 match source/OpenAPI.
* The MCP tool inventory advertised by `crates/jyotish-api/src/mcp.rs`
  (`tool_defs`) matches the names/counts in `docs/API.md`, the tool count
  mentioned by the OpenAPI MCP operations, and the dispatch body (`call_tool`).
* Version strings in `docs/API.md`, `docs/openapi.json`, `rest.rs`, and
  `Cargo.toml` agree.

Exit code 0 iff every check passes.  No third-party dependencies.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
HTTP_METHODS = ("get", "post", "put", "delete", "patch", "head", "options", "trace")
_METHOD_SET = set(HTTP_METHODS)
_MCP_PATHS = {"/mcp", "/mcp/"}


class ContractError(Exception):
    """Fatal or structural contract parsing error."""


@dataclass
class Check:
    name: str
    ok: bool
    detail: str = ""
    errors: list[str] = field(default_factory=list)


class Report:
    def __init__(self) -> None:
        self.checks: list[Check] = []

    def add(
        self,
        name: str,
        ok: bool,
        detail: str = "",
        errors: list[str] | None = None,
    ) -> None:
        self.checks.append(
            Check(name=name, ok=ok, detail=detail, errors=list(errors or []))
        )

    @property
    def failed(self) -> int:
        return sum(1 for check in self.checks if not check.ok)


# ---------------------------------------------------------------------------
# Rust source parsing helpers (string/comment aware, no third-party parser)
# ---------------------------------------------------------------------------


def _scan_rust_string(text: str, i: int) -> int | None:
    """If text[i] starts a Rust string/raw-string/char literal, return end."""
    n = len(text)
    if i >= n:
        return None
    c = text[i]
    # Raw string: r"..." / r#"..."# / br#"..."#
    if c == "r" or (c == "b" and i + 1 < n and text[i + 1] == "r"):
        j = i + 1 if c == "r" else i + 2
        hashes = 0
        while j < n and text[j] == "#":
            hashes += 1
            j += 1
        if j < n and text[j] == '"':
            closing = '"' + "#" * hashes
            end = text.find(closing, j + 1)
            return n if end == -1 else end + len(closing)
        return None
    if c == '"':
        j = i + 1
        while j < n:
            if text[j] == "\\":
                j += 2
                continue
            if text[j] == '"':
                return j + 1
            j += 1
        return n
    if c == "'":
        # Char literal (not a lifetime): 'a', '\n', '\u{...}'.
        if i + 1 < n and text[i + 1] == "\\":
            j = i + 2
            while j < n and j - i <= 12:
                if text[j] == "'":
                    return j + 1
                j += 1
            return None
        if i + 2 < n and text[i + 2] == "'" and text[i + 1] != "'":
            return i + 3
        return None
    return None


def _strip_rust_comments(text: str) -> str:
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        if text.startswith("//", i):
            end = text.find("\n", i + 2)
            if end == -1:
                break
            out.append("\n")
            i = end + 1
            continue
        if text.startswith("/*", i):
            depth = 1
            j = i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                elif text.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    if text[j] == "\n":
                        out.append("\n")
                    j += 1
            i = j
            continue
        string_end = _scan_rust_string(text, i)
        if string_end is not None:
            out.append(text[i:string_end])
            i = string_end
            continue
        out.append(text[i])
        i += 1
    return "".join(out)


def _find_matching(text: str, open_idx: int) -> int:
    """Return index of matching close delimiter for (), {}, or []."""
    pairs = {"(": ")", "{": "}", "[": "]"}
    opener = text[open_idx]
    closer = pairs[opener]
    depth = 0
    i = open_idx
    n = len(text)
    while i < n:
        string_end = _scan_rust_string(text, i)
        if string_end is not None:
            i = string_end
            continue
        c = text[i]
        if c == opener:
            depth += 1
        elif c == closer:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ContractError(f"unbalanced {opener}{closer} near character {open_idx}")


def _extract_fn_body(cleaned: str, name: str) -> str | None:
    match = re.search(rf"\bfn\s+{re.escape(name)}\s*\(", cleaned)
    if match is None:
        return None
    paren_open = cleaned.find("(", match.start())
    paren_close = _find_matching(cleaned, paren_open)
    brace_open = cleaned.find("{", paren_close)
    if brace_open == -1:
        return None
    brace_close = _find_matching(cleaned, brace_open)
    return cleaned[brace_open : brace_close + 1]


def _parse_route_calls(text: str) -> list[tuple[str, list[str], int]]:
    routes: list[tuple[str, list[str], int]] = []
    i = 0
    n = len(text)
    while True:
        marker = text.find(".route(", i)
        if marker == -1:
            break
        open_paren = text.find("(", marker)
        close_paren = _find_matching(text, open_paren)
        call = text[open_paren + 1 : close_paren]
        path_match = re.match(r'\s*"([^"]+)"', call)
        if path_match:
            path = path_match.group(1)
            rest = call[path_match.end() :]
            methods = [
                m.group(1).lower()
                for m in re.finditer(
                    r"(?<![A-Za-z0-9_])(get|post|put|delete|patch|head|options|trace)\s*\(",
                    rest,
                )
            ]
            routes.append((path, methods, marker))
        i = close_paren + 1
    return routes


def extract_rust_routes(
    rest_rs: str,
) -> tuple[dict[str, set[str]], list[str], list[str]]:
    cleaned = _strip_rust_comments(rest_rs)
    body = _extract_fn_body(cleaned, "build_router")
    if body is None:
        raise ContractError("could not find fn build_router in rest.rs")

    cfg_test = body.find("#[cfg(test)]")
    production = body if cfg_test == -1 else body[:cfg_test]
    test_only = "" if cfg_test == -1 else body[cfg_test:]

    routes: dict[str, set[str]] = {}
    duplicates: list[str] = []
    for path, methods, _ in _parse_route_calls(production):
        if not methods:
            continue
        for method in methods:
            existing = routes.setdefault(path, set())
            if method in existing:
                duplicates.append(f"{method.upper()} {path}")
            existing.add(method)

    ignored_test_routes = sorted(
        {path for path, methods, _ in _parse_route_calls(test_only) if methods}
    )
    return routes, duplicates, ignored_test_routes


def extract_rust_mcp_tools(mcp_rs: str) -> tuple[list[str], list[str]]:
    cleaned = _strip_rust_comments(mcp_rs)
    defs_body = _extract_fn_body(cleaned, "tool_defs")
    if defs_body is None:
        raise ContractError("could not find fn tool_defs in mcp.rs")
    tools = re.findall(r'\btool\s*\(\s*"([^"]+)"', defs_body)
    call_body = _extract_fn_body(cleaned, "call_tool")
    if call_body is None:
        raise ContractError("could not find fn call_tool in mcp.rs")
    unmapped = [tool for tool in tools if f'"{tool}"' not in call_body]
    return tools, unmapped


# ---------------------------------------------------------------------------
# OpenAPI validation
# ---------------------------------------------------------------------------


def _iter_refs(obj: Any):
    if isinstance(obj, dict):
        if "$ref" in obj and isinstance(obj["$ref"], str):
            yield obj["$ref"]
        for value in obj.values():
            yield from _iter_refs(value)
    elif isinstance(obj, list):
        for value in obj:
            yield from _iter_refs(value)


def _resolve_ref(doc: dict[str, Any], ref: str) -> Any:
    if not ref.startswith("#/"):
        raise KeyError(ref)
    current: Any = doc
    for raw_part in ref[2:].split("/"):
        part = raw_part.replace("~1", "/").replace("~0", "~")
        if isinstance(current, dict) and part in current:
            current = current[part]
        else:
            raise KeyError(ref)
    return current


def _operation_items(doc: dict[str, Any]):
    for path, item in doc.get("paths", {}).items():
        if not isinstance(item, dict):
            continue
        for method, op in item.items():
            if method in _METHOD_SET:
                yield path, method, item, op


def validate_openapi_document(
    doc: Any,
) -> tuple[list[str], list[str], dict[str, set[str]], int, int]:
    structure_errors: list[str] = []

    if not isinstance(doc, dict):
        return ["openapi.json root must be a JSON object"], [], {}, 0, 0
    openapi_version = doc.get("openapi")
    if not isinstance(openapi_version, str) or not openapi_version.startswith("3.1"):
        structure_errors.append(
            f"expected OpenAPI 3.1.x, found {openapi_version!r}"
        )
    info = doc.get("info")
    if not isinstance(info, dict) or not info.get("title") or not info.get("version"):
        structure_errors.append("info.title and info.version are required")
    paths = doc.get("paths")
    if not isinstance(paths, dict) or not paths:
        structure_errors.append("paths must be a non-empty object")
        paths = {}

    refs = list(_iter_refs(doc))
    ref_errors: list[str] = []
    for ref in sorted(set(refs)):
        if not ref.startswith("#/"):
            ref_errors.append(f"non-local or invalid $ref: {ref}")
            continue
        try:
            _resolve_ref(doc, ref)
        except KeyError:
            ref_errors.append(f"unresolved $ref: {ref}")

    routes: dict[str, set[str]] = {}
    operation_count = 0
    operation_ids: dict[str, str] = {}
    for path, item in paths.items():
        if not isinstance(path, str) or not path.startswith("/"):
            structure_errors.append(f"invalid path key: {path!r}")
            continue
        if not isinstance(item, dict):
            structure_errors.append(f"path item {path} must be an object")
            continue
        methods = [method for method in item if method in _METHOD_SET]
        if not methods:
            structure_errors.append(f"path item {path} has no HTTP operations")
            continue
        routes[path] = set(methods)

        path_params = item.get("parameters", [])
        if not isinstance(path_params, list):
            structure_errors.append(f"path-level parameters on {path} must be a list")
            path_params = []
        for method in methods:
            operation_count += 1
            op = item[method]
            if not isinstance(op, dict):
                structure_errors.append(f"{method.upper()} {path} must be an object")
                continue
            responses = op.get("responses")
            if not isinstance(responses, dict) or not responses:
                structure_errors.append(
                    f"{method.upper()} {path} has no responses object"
                )
            else:
                for code, response in responses.items():
                    if not re.fullmatch(r"[1-5][0-9]{2}|default", str(code)):
                        structure_errors.append(
                            f"{method.upper()} {path} has invalid response code {code!r}"
                        )
                    if isinstance(response, dict):
                        if "$ref" not in response and "description" not in response:
                            structure_errors.append(
                                f"{method.upper()} {path} response {code} lacks description"
                            )
                    else:
                        structure_errors.append(
                            f"{method.upper()} {path} response {code} must be an object"
                        )

            operation_id = op.get("operationId")
            if operation_id is not None:
                if not isinstance(operation_id, str) or not operation_id:
                    structure_errors.append(
                        f"{method.upper()} {path} has invalid operationId"
                    )
                elif operation_id in operation_ids:
                    structure_errors.append(
                        f"duplicate operationId {operation_id!r}: "
                        f"{operation_ids[operation_id]} and {method.upper()} {path}"
                    )
                else:
                    operation_ids[operation_id] = f"{method.upper()} {path}"

            tags = op.get("tags")
            if tags is not None and (
                not isinstance(tags, list)
                or any(not isinstance(tag, str) or not tag for tag in tags)
            ):
                structure_errors.append(
                    f"{method.upper()} {path} has invalid tags"
                )

            request_body = op.get("requestBody")
            if request_body is not None:
                resolved_body = request_body
                if isinstance(request_body, dict) and "$ref" in request_body:
                    try:
                        resolved_body = _resolve_ref(doc, request_body["$ref"])
                    except KeyError:
                        resolved_body = None
                if not isinstance(resolved_body, dict) or not isinstance(
                    resolved_body.get("content"), dict
                ):
                    structure_errors.append(
                        f"{method.upper()} {path} requestBody lacks content object"
                    )

            operation_params = op.get("parameters", [])
            if not isinstance(operation_params, list):
                structure_errors.append(
                    f"{method.upper()} {path} parameters must be a list"
                )
                operation_params = []
            all_params: list[Any] = [*path_params, *operation_params]
            for template_name in re.findall(r"\{([^}]+)\}", path):
                found = False
                for raw_param in all_params:
                    param = raw_param
                    if isinstance(raw_param, dict) and "$ref" in raw_param:
                        try:
                            param = _resolve_ref(doc, raw_param["$ref"])
                        except KeyError:
                            continue
                    if (
                        isinstance(param, dict)
                        and param.get("name") == template_name
                        and param.get("in") == "path"
                        and param.get("required") is True
                    ):
                        found = True
                        break
                if not found:
                    structure_errors.append(
                        f"{method.upper()} {path} missing required path parameter "
                        f"{template_name!r}"
                    )

    return structure_errors, ref_errors, routes, len(paths), operation_count


# ---------------------------------------------------------------------------
# docs/API.md parsing
# ---------------------------------------------------------------------------


def parse_api_md_routes(text: str) -> dict[str, set[str]]:
    routes: dict[str, set[str]] = {}
    for line in text.splitlines():
        if not line.startswith("|"):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if not cells:
            continue
        if cells[0].upper() in {method.upper() for method in HTTP_METHODS}:
            if len(cells) < 2:
                continue
            method = cells[0].lower()
            for path in re.findall(r"`(/[A-Za-z0-9_\-/{}.]*)`", cells[1]):
                routes.setdefault(path, set()).add(method)
        elif cells[0].startswith("`/"):
            # Extension endpoint tables omit a Method column; all extension
            # routes are POST in the Rust router (cross-checked against source).
            for path in re.findall(r"`(/[A-Za-z0-9_\-/{}.]*)`", cells[0]):
                routes.setdefault(path, set()).add("post")
    return routes


def parse_api_md_mcp_tools(text: str) -> tuple[int, int, int, list[str], list[str]]:
    section_match = re.search(
        r"^## 5\. MCP reference\s*$(.*?)(?=^## 6\.|\Z)",
        text,
        flags=re.MULTILINE | re.DOTALL,
    )
    if section_match is None:
        raise ContractError("could not find section '## 5. MCP reference' in API.md")
    section = section_match.group(1)
    heading = re.search(r"^### Tools \((\d+)\)\s*$", section, flags=re.MULTILINE)
    if heading is None:
        raise ContractError("could not find '### Tools (N)' heading in API.md")
    claimed_total = int(heading.group(1))

    core_match = re.search(
        r"Core tools \((\d+)\):\s*(.*?)(?=Extension tools \(\d+\):)",
        section,
        flags=re.DOTALL,
    )
    ext_match = re.search(
        r"Extension tools \((\d+)\):\s*(.*?)(?=^\s*---\s*$|\Z)",
        section,
        flags=re.DOTALL | re.MULTILINE,
    )
    if core_match is None or ext_match is None:
        raise ContractError(
            "could not parse Core tools / Extension tools lists in API.md"
        )
    core_claimed = int(core_match.group(1))
    ext_claimed = int(ext_match.group(1))
    core_tools = re.findall(r"`([a-z][a-z0-9_]*)`", core_match.group(2))
    ext_tools = re.findall(r"`([a-z][a-z0-9_]*)`", ext_match.group(2))
    return (
        claimed_total,
        core_claimed,
        ext_claimed,
        core_tools,
        ext_tools,
    )


def parse_api_md_version(text: str) -> str | None:
    match = re.search(r"^Version\s+([0-9][^\s]*)", text, flags=re.MULTILINE)
    return match.group(1) if match else None


def parse_workspace_version(text: str) -> str | None:
    try:
        import tomllib  # Python 3.11+

        data = tomllib.loads(text)
        version = (
            data.get("workspace", {}).get("package", {}).get("version")
        )
        if isinstance(version, str):
            return version
    except Exception:  # noqa: BLE001 - fall back to a simple regex
        pass
    match = re.search(
        r"^\[workspace\.package\](?:.|\n)*?^version\s*=\s*\"([^\"]+)\"",
        text,
        flags=re.MULTILINE,
    )
    return match.group(1) if match else None


def _route_diff(
    expected: dict[str, set[str]],
    actual: dict[str, set[str]],
    expected_label: str,
    actual_label: str,
) -> list[str]:
    errors: list[str] = []
    for path in sorted(set(expected) - set(actual)):
        errors.append(
            f"{path} present in {expected_label} but missing from {actual_label}"
        )
    for path in sorted(set(actual) - set(expected)):
        errors.append(
            f"{path} present in {actual_label} but missing from {expected_label}"
        )
    for path in sorted(set(expected) & set(actual)):
        if expected[path] != actual[path]:
            errors.append(
                f"{path} methods differ: {expected_label}="
                f"{sorted(expected[path])} vs {actual_label}={sorted(actual[path])}"
            )
    return errors


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def run_checks(root: Path) -> Report:
    report = Report()

    openapi_path = root / "docs" / "openapi.json"
    api_md_path = root / "docs" / "API.md"
    rest_rs_path = root / "crates" / "jyotish-api" / "src" / "rest.rs"
    mcp_rs_path = root / "crates" / "jyotish-api" / "src" / "mcp.rs"
    cargo_toml_path = root / "Cargo.toml"

    missing = [
        str(path.relative_to(root))
        for path in (
            openapi_path,
            api_md_path,
            rest_rs_path,
            mcp_rs_path,
            cargo_toml_path,
        )
        if not path.is_file()
    ]
    if missing:
        report.add(
            "input files present",
            False,
            errors=[f"missing required file(s): {', '.join(missing)}"],
        )
        return report

    openapi_doc: Any = None
    try:
        openapi_doc = json.loads(openapi_path.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        report.add(
            "openapi.json parses as JSON",
            False,
            errors=[f"{openapi_path.relative_to(root)}: {exc}"],
        )
        return report

    structure_errors, ref_errors, openapi_routes, path_count, operation_count = (
        validate_openapi_document(openapi_doc)
    )

    report.add(
        "openapi.json is OpenAPI 3.1 with valid operations",
        not structure_errors,
        detail=(
            f"{path_count} paths, {operation_count} operations, "
            f"responses/path params/tags/requestBodies valid"
            if not structure_errors
            else ""
        ),
        errors=structure_errors,
    )
    report.add(
        "OpenAPI local $refs resolve",
        not ref_errors,
        detail=(
            f"{len(set(_iter_refs(openapi_doc)))} unique local $refs resolved"
            if not ref_errors
            else ""
        ),
        errors=ref_errors,
    )

    api_md = api_md_path.read_text(encoding="utf-8")
    rest_rs = rest_rs_path.read_text(encoding="utf-8")
    mcp_rs = mcp_rs_path.read_text(encoding="utf-8")
    cargo_toml = cargo_toml_path.read_text(encoding="utf-8")

    # ---- version alignment ------------------------------------------------
    version_errors: list[str] = []
    doc_version = parse_api_md_version(api_md)
    openapi_info_version = (
        openapi_doc.get("info", {}).get("version")
        if isinstance(openapi_doc, dict)
        else None
    )
    rest_version_match = re.search(
        r'pub\s+const\s+VERSION\s*:\s*&str\s*=\s*"([^"]+)"',
        _strip_rust_comments(rest_rs),
    )
    rest_version = rest_version_match.group(1) if rest_version_match else None
    cargo_version = parse_workspace_version(cargo_toml)
    versions = {
        "docs/API.md": doc_version,
        "docs/openapi.json": openapi_info_version,
        "rest.rs VERSION": rest_version,
        "Cargo.toml workspace.package.version": cargo_version,
    }
    known_versions = {value for value in versions.values() if value}
    if len(known_versions) != 1 or any(value is None for value in versions.values()):
        for label, value in versions.items():
            version_errors.append(f"{label} = {value!r}")
    report.add(
        "documented and source API versions agree",
        not version_errors,
        detail=(
            f"all {next(iter(known_versions))}"
            if not version_errors and known_versions
            else ""
        ),
        errors=version_errors,
    )

    # ---- Rust REST route inventory vs OpenAPI -----------------------------
    try:
        rust_routes, rust_duplicates, ignored_test_routes = extract_rust_routes(
            rest_rs
        )
    except ContractError as exc:
        report.add("Rust router inventory parsed", False, errors=[str(exc)])
        rust_routes, rust_duplicates, ignored_test_routes = {}, [], []

    route_errors = _route_diff(
        rust_routes, openapi_routes, "rest.rs", "docs/openapi.json"
    )
    route_errors.extend(f"duplicate Rust route: {item}" for item in rust_duplicates)
    ignored_note = (
        f"; test-only ignored: {', '.join(ignored_test_routes)}"
        if ignored_test_routes
        else ""
    )
    report.add(
        "OpenAPI routes match Rust build_router",
        not route_errors,
        detail=(
            f"{len(rust_routes)} paths / {sum(len(v) for v in rust_routes.values())} "
            f"operations match rest.rs{ignored_note}"
        ),
        errors=route_errors,
    )

    # ---- docs/API.md REST tables vs Rust and OpenAPI ----------------------
    try:
        doc_routes = parse_api_md_routes(api_md)
    except ContractError as exc:
        report.add("docs/API.md endpoint tables parsed", False, errors=[str(exc)])
        doc_routes = {}

    source_rest_routes = {
        path: methods
        for path, methods in rust_routes.items()
        if path not in _MCP_PATHS
    }
    doc_route_errors = _route_diff(
        source_rest_routes, doc_routes, "rest.rs", "docs/API.md endpoint tables"
    )
    report.add(
        "docs/API.md REST endpoint tables match Rust build_router",
        not doc_route_errors,
        detail=f"{len(source_rest_routes)} REST paths documented",
        errors=doc_route_errors,
    )

    openapi_rest_routes = {
        path: methods
        for path, methods in openapi_routes.items()
        if path not in _MCP_PATHS
    }
    doc_openapi_errors = _route_diff(
        openapi_rest_routes,
        doc_routes,
        "docs/openapi.json",
        "docs/API.md endpoint tables",
    )
    mcp_section_match = re.search(
        r"^## 5\. MCP reference\s*$(.*?)(?=^## 6\.|\Z)",
        api_md,
        flags=re.MULTILINE | re.DOTALL,
    )
    mcp_section = mcp_section_match.group(1) if mcp_section_match else ""
    for mcp_path in sorted(_MCP_PATHS):
        if mcp_path not in mcp_section:
            doc_openapi_errors.append(
                f"MCP path {mcp_path} not documented in docs/API.md section 5"
            )
        if mcp_path not in rust_routes:
            doc_openapi_errors.append(f"MCP path {mcp_path} missing from rest.rs")
        if mcp_path not in openapi_routes:
            doc_openapi_errors.append(
                f"MCP path {mcp_path} missing from docs/openapi.json"
            )
    report.add(
        "docs/API.md, docs/openapi.json, and Rust agree on REST + MCP paths",
        not doc_openapi_errors,
        detail=(
            f"{len(doc_routes)} REST paths + {len(_MCP_PATHS)} MCP paths aligned"
        ),
        errors=doc_openapi_errors,
    )

    # ---- MCP tool inventory -------------------------------------------------
    try:
        rust_tools, unmapped_tools = extract_rust_mcp_tools(mcp_rs)
    except ContractError as exc:
        report.add("Rust MCP tool inventory parsed", False, errors=[str(exc)])
        rust_tools, unmapped_tools = [], []

    tool_errors: list[str] = []
    if not rust_tools:
        tool_errors.append("no tools found in mcp.rs tool_defs()")
    if len(rust_tools) != len(set(rust_tools)):
        duplicates = sorted(
            {tool for tool in rust_tools if rust_tools.count(tool) > 1}
        )
        tool_errors.append(f"duplicate Rust tool names: {', '.join(duplicates)}")
    if unmapped_tools:
        tool_errors.append(
            "advertised tools missing from call_tool: "
            + ", ".join(sorted(unmapped_tools))
        )

    try:
        (
            claimed_total,
            core_claimed,
            ext_claimed,
            core_tools,
            ext_tools,
        ) = parse_api_md_mcp_tools(api_md)
        doc_tools = [*core_tools, *ext_tools]
        if claimed_total != len(doc_tools):
            tool_errors.append(
                f"docs/API.md heading claims {claimed_total} tools but lists "
                f"{len(doc_tools)}"
            )
        if core_claimed != len(core_tools):
            tool_errors.append(
                f"docs/API.md Core tools claims {core_claimed} but lists "
                f"{len(core_tools)}"
            )
        if ext_claimed != len(ext_tools):
            tool_errors.append(
                f"docs/API.md Extension tools claims {ext_claimed} but lists "
                f"{len(ext_tools)}"
            )
        if len(doc_tools) != len(set(doc_tools)):
            duplicates = sorted(
                {tool for tool in doc_tools if doc_tools.count(tool) > 1}
            )
            tool_errors.append(
                f"duplicate docs/API.md tool names: {', '.join(duplicates)}"
            )
        rust_tool_set = set(rust_tools)
        doc_tool_set = set(doc_tools)
        for tool in sorted(rust_tool_set - doc_tool_set):
            tool_errors.append(
                f"Rust tool {tool} missing from docs/API.md MCP tool list"
            )
        for tool in sorted(doc_tool_set - rust_tool_set):
            tool_errors.append(
                f"docs/API.md tool {tool} missing from mcp.rs tool_defs()"
            )
    except ContractError as exc:
        tool_errors.append(str(exc))
        core_claimed = ext_claimed = 0

    # OpenAPI MCP operations mention "N tools"; every mention must match.
    if isinstance(openapi_doc, dict):
        openapi_mentions: list[int] = []
        for path, method, _item, op in _operation_items(openapi_doc):
            if path not in _MCP_PATHS or not isinstance(op, dict):
                continue
            description = op.get("description", "")
            if isinstance(description, str):
                openapi_mentions.extend(
                    int(match.group(1))
                    for match in re.finditer(r"(\d+)\s+tools\b", description)
                )
        if not openapi_mentions:
            tool_errors.append(
                "OpenAPI /mcp operations do not mention the MCP tool count"
            )
        for count in sorted(set(openapi_mentions)):
            if count != len(rust_tools):
                tool_errors.append(
                    f"OpenAPI MCP description claims {count} tools; "
                    f"Rust advertises {len(rust_tools)}"
                )

    report.add(
        "MCP tool inventory matches docs/API.md, OpenAPI, and Rust dispatch",
        not tool_errors,
        detail=(
            f"{len(rust_tools)} tools ({core_claimed} core + {ext_claimed} "
            f"extension); every tool documented, counted and dispatched"
        ),
        errors=tool_errors,
    )

    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Validate docs/API.md and docs/openapi.json against the Rust REST/MCP "
            "route and tool inventories."
        )
    )
    parser.add_argument(
        "--root",
        default=str(ROOT),
        help="repository root (default: parent of parity/)",
    )
    args = parser.parse_args(argv)
    root = Path(args.root).expanduser().resolve()
    if not root.is_dir():
        print(f"ERROR: repository root not found: {root}", file=sys.stderr)
        return 2

    report = run_checks(root)
    print("OpenAPI/API contract check:")
    for check in report.checks:
        status = "PASS" if check.ok else "FAIL"
        suffix = f": {check.detail}" if check.detail else ""
        print(f"  [{status}] {check.name}{suffix}")
        for error in check.errors[:25]:
            print(f"      - {error}")
        if len(check.errors) > 25:
            print(f"      - ... and {len(check.errors) - 25} more")
    passed = len(report.checks) - report.failed
    print(f"Summary: {passed} passed, {report.failed} failed")
    return 0 if report.failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
