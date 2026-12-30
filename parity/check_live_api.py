#!/usr/bin/env python3
"""Live REST + MCP and profile-isolation gate for jyotish-api.

Starts the real `jyotish-api serve` binary on a free local port with the
bundled Swiss ephemeris directory and checks:

* /healthz, /readyz, /api/v1/capabilities and a missing-EPHE_PATH /readyz 503
* chart/full determinism and validation errors (422)
* polar panchanga and /api/v1/ext/panchanga/windows partial-report responses
* profile isolation: Lahiri/Mean vs TrueChitra/True vs Raman/Mean baselines
  and concurrent mixed-profile requests matching their serial baselines
* live MCP HTTP: / mcp/ info, initialize, tools/list (49 tools), tools/call
  get_panchanga matching REST, notifications, unknown method, malformed JSON
* MCP stdio: initialize, tools/list (49 tools), ping, tools/call

Stdlib only. Exit 0 iff every check passes.

Usage:
    cargo build --locked -p jyotish-api --bin jyotish-api
    python3 parity/check_live_api.py --binary target/debug/jyotish-api
"""
from __future__ import annotations

import argparse
import concurrent.futures
import http.client
import json
import os
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SAMPLES = ROOT / "crates" / "jyotish-api" / "samples"
EXPECTED_MCP_TOOLS = 49

DELHI = {
    "date": "01/01/1990",
    "time": "12:34",
    "city": "Delhi",
    "lat": 28.6139,
    "lon": 77.209,
    "timezone_offset_hours": 5.5,
}
POLAR_CASES = [
    ("21/06/2024", 2.0, "summer"),
    ("21/12/2024", 1.0, "winter"),
]


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def http_call(
    port: int,
    method: str,
    path: str,
    body=None,
    raw: bytes | None = None,
    timeout: float = 120.0,
):
    data = raw
    if data is None and body is not None:
        data = json.dumps(body, separators=(",", ":")).encode()
    headers = {"Content-Type": "application/json"} if data is not None else {}
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    try:
        conn.request(method, path, body=data, headers=headers)
        resp = conn.getresponse()
        payload = resp.read()
    finally:
        conn.close()
    parsed = None
    if payload:
        try:
            parsed = json.loads(payload)
        except Exception:
            parsed = None
    return resp.status, parsed, payload


def get_200(port: int, path: str, timeout: float = 1.0) -> bool:
    try:
        st, _, _ = http_call(port, "GET", path, timeout=timeout)
        return st == 200
    except OSError:
        return False


def start_server(binary: Path, ephe: Path, *, wait_path: str = "/healthz"):
    port = free_port()
    env = os.environ.copy()
    env.update(
        {
            "PORT": str(port),
            "EPHE_PATH": str(ephe),
            "RATE_LIMIT_TIERS": "false",
            "RATE_LIMIT_PER_MIN": "1000000",
            "LOG_REQUESTS": "false",
            "RUST_LOG": "error",
        }
    )
    proc = subprocess.Popen(
        [str(binary), "serve"],
        cwd=str(ROOT),
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    deadline = time.perf_counter() + 30.0
    while time.perf_counter() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"server exited early with {proc.returncode}")
        if get_200(port, wait_path):
            return proc, port
        time.sleep(0.01)
    stop_server(proc)
    raise RuntimeError(f"server did not answer 200 on {wait_path} within 30s")


def stop_server(proc: subprocess.Popen) -> None:
    if proc.poll() is not None:
        return
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except OSError:
        proc.terminate()
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except OSError:
            proc.kill()
        proc.wait(timeout=5)


def extract_mcp_panchanga_tithi(result: dict | None) -> int | None:
    if not isinstance(result, dict):
        return None
    sc = result.get("structuredContent")
    if isinstance(sc, dict):
        t = sc.get("tithi")
        if isinstance(t, dict) and isinstance(t.get("index"), int):
            return t["index"]
    content = result.get("content")
    if isinstance(content, list):
        for item in content:
            if isinstance(item, dict) and isinstance(item.get("text"), str):
                try:
                    parsed = json.loads(item["text"])
                except Exception:
                    continue
                if isinstance(parsed, dict):
                    t = parsed.get("tithi")
                    if isinstance(t, dict) and isinstance(t.get("index"), int):
                        return t["index"]
    return None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", type=Path, default=ROOT / "target" / "debug" / "jyotish-api")
    ap.add_argument("--ephe", type=Path, default=ROOT / "ephe")
    ap.add_argument("--concurrency", type=int, default=18)
    args = ap.parse_args(argv)

    binary = args.binary.resolve()
    if not binary.is_file():
        print(f"missing binary: {binary}", file=sys.stderr)
        return 2
    if not args.ephe.is_dir():
        print(f"missing ephemeris directory: {args.ephe}", file=sys.stderr)
        return 2

    failures: list[str] = []
    passed = 0

    def check(name: str, ok: bool, detail: str = "") -> None:
        nonlocal passed
        if ok:
            passed += 1
            print(f"  [PASS] {name}")
        else:
            failures.append(f"{name}: {detail}")
            print(f"  [FAIL] {name}: {detail}")

    chart_full = json.loads((SAMPLES / "chart_full.json").read_text())
    panchanga = json.loads((SAMPLES / "panchanga.json").read_text())

    proc, port = start_server(binary, args.ephe)
    try:
        print("=== readiness / capabilities ===")
        st, js, _ = http_call(port, "GET", "/healthz")
        check("GET /healthz 200", st == 200, f"status={st}")
        st, js, _ = http_call(port, "GET", "/readyz")
        check(
            "GET /readyz reports Swiss files",
            st == 200 and isinstance(js, dict) and js.get("ephemeris") == "files",
            f"status={st} body={str(js)[:200]}",
        )
        st, js, _ = http_call(port, "GET", "/api/v1/capabilities")
        check(
            "GET /api/v1/capabilities 200",
            st == 200 and isinstance(js, dict) and js.get("engine"),
            f"status={st}",
        )

        print("=== REST determinism / validation ===")
        st1, a, raw_a = http_call(port, "POST", "/api/v1/chart/full", chart_full)
        st2, b, raw_b = http_call(port, "POST", "/api/v1/chart/full", chart_full)
        check(
            "chart/full deterministic across repeated calls",
            st1 == 200 and st2 == 200 and a == b,
            f"statuses={st1},{st2} equal={a == b}",
        )

        bad_tz = json.loads(json.dumps(chart_full))
        bad_tz["birth_data"].pop("timezone_offset_hours", None)
        st, js, _ = http_call(port, "POST", "/api/v1/chart/full", bad_tz)
        check(
            "missing timezone -> 422 with detail",
            st == 422 and isinstance(js, dict) and "detail" in js,
            f"status={st} body={str(js)[:160]}",
        )

        bad_mode = json.loads(json.dumps(panchanga))
        bad_mode["rise_set_mode"] = "bogus"
        st, js, _ = http_call(port, "POST", "/api/v1/chart/panchanga", bad_mode)
        check(
            "invalid rise_set_mode -> 422",
            st == 422 and isinstance(js, dict) and "detail" in js,
            f"status={st} body={str(js)[:160]}",
        )

        bad_ayan = json.loads(json.dumps(chart_full))
        bad_ayan["profile"]["ayanamsa"] = "NoSuchAyanamsa"
        st, js, _ = http_call(port, "POST", "/api/v1/chart/full", bad_ayan)
        check(
            "invalid ayanamsa -> 422",
            st == 422 and isinstance(js, dict) and "detail" in js,
            f"status={st} body={str(js)[:160]}",
        )

        print("=== polar partial-report semantics ===")
        for date, tz, label in POLAR_CASES:
            place = {
                "date": date,
                "time": "12:00",
                "lat": 69.6492,
                "lon": 18.9553,
                "timezone_offset_hours": tz,
            }
            st, js, _ = http_call(port, "POST", "/api/v1/chart/panchanga", place)
            ok = (
                st == 200
                and isinstance(js, dict)
                and js.get("sunrise") is None
                and bool(js.get("sunrise_error"))
                and js.get("sunset") is None
                and bool(js.get("sunset_error"))
                and js.get("vedic_time") is None
                and bool(js.get("vedic_time_error"))
            )
            check(f"panchanga polar {label} null+error", ok, f"status={st} body={str(js)[:240]}")

            st, js, _ = http_call(port, "POST", "/api/v1/ext/panchanga/windows", place)
            ok = (
                st == 200
                and isinstance(js, dict)
                and js.get("tithi_window") is None
                and bool(js.get("tithi_window_error"))
                and js.get("karana_window") is None
                and bool(js.get("karana_window_error"))
                and bool(js.get("gauri_choghadiya_error"))
                and bool(js.get("choghadiya_error"))
                and isinstance(js.get("next_mesha_solar_date"), dict)
            )
            check(f"ext panchanga/windows polar {label} partial 200", ok, f"status={st} body={str(js)[:300]}")

        print("=== live profile isolation ===")
        profiles = {
            "lahiri": {"ayanamsa": "Lahiri", "node_type": "Mean", "house_system": "WholeSign"},
            "truechitra": {"ayanamsa": "TrueChitra", "node_type": "True", "house_system": "WholeSign"},
            "raman": {"ayanamsa": "Raman", "node_type": "Mean", "house_system": "WholeSign"},
        }
        iso_req = {
            "birth_data": chart_full["birth_data"],
            "modules": ["core", "vargas"],
        }
        baselines: dict[str, dict] = {}
        for key, profile in profiles.items():
            body = dict(iso_req)
            body["profile"] = profile
            st, js, _ = http_call(port, "POST", "/api/v1/chart/full", body)
            if st == 200 and isinstance(js, dict):
                baselines[key] = js
            else:
                check(f"profile baseline {key}", False, f"status={st} body={str(js)[:200]}")
        check(
            "all three profile baselines 200",
            len(baselines) == len(profiles),
            f"got={list(baselines)}",
        )
        if len(baselines) == len(profiles):
            check(
                "profiles produce distinct chart outputs",
                len({json.dumps(v, sort_keys=True) for v in baselines.values()}) == len(profiles),
                "two profiles unexpectedly identical",
            )

            def concurrent_request(i: int) -> tuple[str, bool, str]:
                key = list(profiles)[i % len(profiles)]
                body = dict(iso_req)
                body["profile"] = profiles[key]
                st, js, _ = http_call(port, "POST", "/api/v1/chart/full", body)
                if st != 200:
                    return key, False, f"status={st}"
                ok = js == baselines[key]
                return key, ok, "" if ok else "response differs from serial profile baseline"

            with concurrent.futures.ThreadPoolExecutor(max_workers=min(6, args.concurrency)) as ex:
                results = list(ex.map(concurrent_request, range(args.concurrency)))
            bad = [r for r in results if not r[1]]
            check(
                f"{args.concurrency} concurrent mixed-profile requests match serial baselines",
                not bad,
                f"failures={bad[:3]}",
            )

        print("=== MCP HTTP ===")
        st, js, _ = http_call(port, "GET", "/mcp/")
        check(
            "GET /mcp/ info advertises tools",
            st == 200 and isinstance(js, dict) and js.get("tools") == EXPECTED_MCP_TOOLS,
            f"status={st} body={str(js)[:200]}",
        )
        init_body = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": {"name": "live-gate", "version": "1"},
            },
        }
        st, js, _ = http_call(port, "POST", "/mcp/", init_body)
        check(
            "POST /mcp/ initialize",
            st == 200 and isinstance(js, dict) and "result" in js,
            f"status={st} body={str(js)[:200]}",
        )
        st, js, _ = http_call(port, "POST", "/mcp/", {"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        tools = [t.get("name") for t in (((js or {}).get("result") or {}).get("tools") or [])]
        check(
            f"POST /mcp/ tools/list -> {EXPECTED_MCP_TOOLS} unique tools",
            st == 200 and len(tools) == EXPECTED_MCP_TOOLS and len(set(tools)) == EXPECTED_MCP_TOOLS,
            f"status={st} n={len(tools)}",
        )

        # REST panchanga baseline for the same place-moment as the MCP call.
        rest_pan_req = {
            "date": DELHI["date"],
            "time": DELHI["time"],
            "lat": DELHI["lat"],
            "lon": DELHI["lon"],
            "timezone_offset_hours": DELHI["timezone_offset_hours"],
        }
        st, pan_js, _ = http_call(port, "POST", "/api/v1/chart/panchanga", rest_pan_req)
        rest_tithi = ((pan_js or {}).get("tithi") or {}).get("index") if isinstance(pan_js, dict) else None
        check("REST panchanga baseline tithi present", st == 200 and isinstance(rest_tithi, int), f"status={st} tithi={rest_tithi}")

        mcp_call = {
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "get_panchanga",
                "arguments": {
                    "date": DELHI["date"],
                    "time": DELHI["time"],
                    "latitude": DELHI["lat"],
                    "longitude": DELHI["lon"],
                    "timezone_offset_hours": DELHI["timezone_offset_hours"],
                },
            },
        }
        st, js, _ = http_call(port, "POST", "/mcp/", mcp_call)
        mcp_tithi = extract_mcp_panchanga_tithi((js or {}).get("result"))
        check(
            "POST /mcp/ tools/call get_panchanga matches REST tithi",
            st == 200 and isinstance(rest_tithi, int) and mcp_tithi == rest_tithi,
            f"status={st} rest={rest_tithi} mcp={mcp_tithi}",
        )
        st, _, raw = http_call(
            port, "POST", "/mcp/", {"jsonrpc": "2.0", "method": "notifications/initialized"}
        )
        check("POST /mcp/ notification -> 202", st == 202 and raw == b"", f"status={st} body={raw[:80]!r}")
        st, js, _ = http_call(port, "POST", "/mcp/", {"jsonrpc": "2.0", "id": 99, "method": "no/such"})
        check(
            "POST /mcp/ unknown method -> JSON-RPC -32601",
            st == 200 and isinstance(js, dict) and ((js.get("error") or {}).get("code") == -32601),
            f"status={st} body={str(js)[:200]}",
        )
        st, js, raw = http_call(port, "POST", "/mcp/", raw=b"{not json")
        check(
            "POST /mcp/ malformed JSON -> 422 detail",
            st == 422 and b"detail" in raw,
            f"status={st} body={raw[:160]!r}",
        )

        print("=== MCP stdio ===")
        mcp_input = "\n".join(
            json.dumps(x)
            for x in [
                init_body,
                {"jsonrpc": "2.0", "method": "notifications/initialized"},
                {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
                {"jsonrpc": "2.0", "id": 3, "method": "ping"},
                {
                    "jsonrpc": "2.0",
                    "id": 4,
                    "method": "tools/call",
                    "params": {
                        "name": "get_panchanga",
                        "arguments": {
                            "date": DELHI["date"],
                            "time": DELHI["time"],
                            "latitude": DELHI["lat"],
                            "longitude": DELHI["lon"],
                            "timezone_offset_hours": DELHI["timezone_offset_hours"],
                        },
                    },
                },
            ]
        ) + "\n"
        env = os.environ.copy()
        env.update(
            {
                "EPHE_PATH": str(args.ephe),
                "LOG_REQUESTS": "false",
                "RUST_LOG": "error",
            }
        )
        try:
            proc_stdio = subprocess.run(
                [str(binary), "mcp"],
                cwd=str(ROOT),
                env=env,
                input=mcp_input,
                text=True,
                capture_output=True,
                timeout=120,
            )
            responses: dict[int, dict] = {}
            for line in (proc_stdio.stdout or "").splitlines():
                line = line.strip()
                if not line:
                    continue
                try:
                    msg = json.loads(line)
                except Exception:
                    continue
                if isinstance(msg, dict) and isinstance(msg.get("id"), int):
                    responses[msg["id"]] = msg
            stdio_tools = [
                t.get("name")
                for t in ((((responses.get(2) or {}).get("result") or {}).get("tools")) or [])
            ]
            check(
                f"stdio tools/list -> {EXPECTED_MCP_TOOLS} unique tools",
                proc_stdio.returncode == 0
                and len(stdio_tools) == EXPECTED_MCP_TOOLS
                and len(set(stdio_tools)) == EXPECTED_MCP_TOOLS,
                f"rc={proc_stdio.returncode} n={len(stdio_tools)} stderr={proc_stdio.stderr[:160]}",
            )
            check(
                "stdio ping result",
                isinstance(responses.get(3), dict) and "result" in responses[3],
                f"response={responses.get(3)}",
            )
            stdio_tithi = extract_mcp_panchanga_tithi(((responses.get(4) or {}).get("result")))
            check(
                "stdio tools/call get_panchanga matches REST tithi",
                isinstance(rest_tithi, int) and stdio_tithi == rest_tithi,
                f"rest={rest_tithi} stdio={stdio_tithi}",
            )
        except Exception as exc:
            check("stdio MCP run", False, repr(exc))
    finally:
        stop_server(proc)

    print("=== readiness with missing EPHE_PATH ===")
    missing_proc = None
    try:
        port = free_port()
        env = os.environ.copy()
        env.update(
            {
                "PORT": str(port),
                "EPHE_PATH": str(ROOT / "does-not-exist-ephe"),
                "RATE_LIMIT_TIERS": "false",
                "RATE_LIMIT_PER_MIN": "1000000",
                "LOG_REQUESTS": "false",
                "RUST_LOG": "error",
            }
        )
        missing_proc = subprocess.Popen(
            [str(binary), "serve"],
            cwd=str(ROOT),
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
        deadline = time.perf_counter() + 30.0
        while time.perf_counter() < deadline and not get_200(port, "/healthz"):
            if missing_proc.poll() is not None:
                raise RuntimeError(f"server exited early with {missing_proc.returncode}")
            time.sleep(0.01)
        st, js, _ = http_call(port, "GET", "/readyz")
        check(
            "GET /readyz missing EPHE_PATH -> 503",
            st == 503 and isinstance(js, dict) and js.get("status") == "not_ready",
            f"status={st} body={str(js)[:200]}",
        )
    except Exception as exc:
        check("missing EPHE_PATH readiness check", False, repr(exc))
    finally:
        if missing_proc is not None:
            stop_server(missing_proc)

    print()
    print(f"Summary: {passed} passed, {len(failures)} failed")
    if failures:
        for f in failures:
            print("  FAIL:", f)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
