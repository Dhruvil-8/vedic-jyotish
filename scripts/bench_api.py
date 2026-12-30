#!/usr/bin/env python3
"""Local HTTP benchmark / regression check for `jyotish-api serve`.

Mirrors the Rust column of the README performance table on the same machine:

    startup to first 200 OK
    POST /api/v1/chart/full (first request, unique charts, cached repeat)
    POST /api/v1/chart/panchanga
    POST /api/v1/chart/dasha (level 1)
    POST /api/v1/chart/strength
    RSS at startup / after N unique chart/full requests
    200-request sequential run + 40 concurrent requests

Usage:
    cargo build --release --locked -p jyotish-api
    python3 scripts/bench_api.py

The server is started locally with the bundled `ephe/` directory and rate
limiting disabled (the benchmark intentionally exceeds the public per-minute
caps).  Only the Python standard library is required.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import http.client
import json
import os
import signal
import socket
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SAMPLES = ROOT / "crates" / "jyotish-api" / "samples"

# README Rust baseline on the same laptop model (4-core Ryzen 5 2500U).
OLD_RUST = {
    "startup_s": (0.02, 0.6),
    "chart_full_first_s": (0.13, 0.23),
    "chart_full_unique_s": (0.13, 0.18),
    "chart_full_cached_s": (0.0035, 0.0052),
    "panchanga_s": (0.052, 0.136),
    "dasha_l1_s": (0.0097, 0.010),
    "strength_s": (0.055, 0.056),
    "rss_startup_mb": (5.8, 6.7),
    "rss_after_unique_mb": (28.0, 31.0),
}


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def rss_mb(pid: int) -> float | None:
    try:
        text = Path(f"/proc/{pid}/status").read_text()
    except OSError:
        return None
    for line in text.splitlines():
        if line.startswith("VmRSS:"):
            parts = line.split()
            if len(parts) >= 2:
                return int(parts[1]) / 1024.0
    return None


def http_get(port: int, path: str, timeout: float = 2.0) -> tuple[int, bytes]:
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    try:
        conn.request("GET", path)
        resp = conn.getresponse()
        data = resp.read()
        return resp.status, data
    finally:
        conn.close()


def start_server(binary: Path, ephe: Path, port: int) -> tuple[subprocess.Popen, float]:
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
    t0 = time.perf_counter()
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
        try:
            status, _ = http_get(port, "/readyz", timeout=0.5)
            if status == 200:
                return proc, time.perf_counter() - t0
        except OSError:
            pass
        time.sleep(0.005)
    proc.kill()
    raise RuntimeError("server did not become ready within 30s")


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


class Client:
    def __init__(self, port: int):
        self.port = port
        self.conn: http.client.HTTPConnection | None = None

    def _new(self) -> http.client.HTTPConnection:
        return http.client.HTTPConnection("127.0.0.1", self.port, timeout=180)

    def post(self, path: str, payload: dict) -> tuple[int, float]:
        body = json.dumps(payload, separators=(",", ":")).encode()
        for attempt in range(2):
            if self.conn is None:
                self.conn = self._new()
            t0 = time.perf_counter()
            try:
                self.conn.request(
                    "POST", path, body=body, headers={"Content-Type": "application/json"}
                )
                resp = self.conn.getresponse()
                data = resp.read()
                elapsed = time.perf_counter() - t0
                if resp.status != 200:
                    raise RuntimeError(
                        f"POST {path} returned {resp.status}: {data[:200]!r}"
                    )
                return resp.status, elapsed
            except (http.client.HTTPException, OSError):
                try:
                    self.conn.close()
                except OSError:
                    pass
                self.conn = None
                if attempt == 1:
                    raise
        raise AssertionError("unreachable")

    def close(self) -> None:
        if self.conn is not None:
            self.conn.close()
            self.conn = None


def summarize(samples: list[float]) -> dict:
    return {
        "median": statistics.median(samples),
        "min": min(samples),
        "max": max(samples),
        "n": len(samples),
    }


def fmt_ms(s: float) -> str:
    return f"{s * 1000.0:.2f} ms"


def fmt_range(summary: dict, kind: str = "ms") -> str:
    conv = (lambda x: x * 1000.0) if kind == "ms" else (lambda x: x)
    unit = "ms" if kind == "ms" else "s"
    return (
        f"median {conv(summary['median']):.2f} {unit} "
        f"(range {conv(summary['min']):.2f}-{conv(summary['max']):.2f})"
    )


def make_unique_chart(base: dict, offset_days: int) -> dict:
    req = json.loads(json.dumps(base))
    d = dt.date(1990, 1, 1) + dt.timedelta(days=offset_days)
    req["birth_data"]["date"] = d.strftime("%d/%m/%Y")
    return req


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--binary", type=Path, default=ROOT / "target" / "release" / "jyotish-api")
    parser.add_argument("--ephe", type=Path, default=ROOT / "ephe")
    parser.add_argument("--unique", type=int, default=200, help="number of unique chart/full requests")
    parser.add_argument("--repeat", type=int, default=20, help="repeat count for cached/simple endpoints")
    parser.add_argument("--concurrent", type=int, default=40)
    parser.add_argument("--startup-runs", type=int, default=3)
    args = parser.parse_args(argv)

    if not args.binary.is_file():
        print(f"missing release binary: {args.binary}", file=sys.stderr)
        return 2
    if not args.ephe.is_dir():
        print(f"missing ephemeris directory: {args.ephe}", file=sys.stderr)
        return 2

    chart_full = json.loads((SAMPLES / "chart_full.json").read_text())
    panchanga = json.loads((SAMPLES / "panchanga.json").read_text())
    dasha = json.loads((SAMPLES / "dasha_vimshottari.json").read_text())
    dasha["level"] = 1
    strength = {
        "birth_data": chart_full["birth_data"],
        "profile": chart_full["profile"],
    }

    startup_times: list[float] = []
    for _ in range(max(1, args.startup_runs)):
        port = free_port()
        proc, elapsed = start_server(args.binary, args.ephe, port)
        startup_times.append(elapsed)
        stop_server(proc)

    port = free_port()
    proc, _ = start_server(args.binary, args.ephe, port)
    try:
        client = Client(port)
        rss_startup = rss_mb(proc.pid)

        _, first_chart = client.post("/api/v1/chart/full", chart_full)

        unique_times: list[float] = []
        unique_t0 = time.perf_counter()
        for i in range(args.unique):
            # Offset by one so every unique chart differs from the warm
            # first-request payload above (avoid a cache hit in the unique
            # timing distribution).
            _, elapsed = client.post("/api/v1/chart/full", make_unique_chart(chart_full, i + 1))
            unique_times.append(elapsed)
        unique_wall = time.perf_counter() - unique_t0
        rss_after = rss_mb(proc.pid)

        cached_times: list[float] = []
        for _ in range(args.repeat):
            _, elapsed = client.post("/api/v1/chart/full", chart_full)
            cached_times.append(elapsed)

        panchanga_times: list[float] = []
        for _ in range(args.repeat):
            _, elapsed = client.post("/api/v1/chart/panchanga", panchanga)
            panchanga_times.append(elapsed)

        dasha_times: list[float] = []
        for _ in range(args.repeat):
            _, elapsed = client.post("/api/v1/chart/dasha", dasha)
            dasha_times.append(elapsed)

        strength_times: list[float] = []
        for _ in range(args.repeat):
            _, elapsed = client.post("/api/v1/chart/strength", strength)
            strength_times.append(elapsed)

        # Concurrent smoke test using independent keep-alive connections.
        def one_concurrent_request() -> int:
            c = Client(port)
            try:
                status, _ = c.post("/api/v1/chart/full", chart_full)
                return status
            finally:
                c.close()

        concurrent_t0 = time.perf_counter()
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.concurrent) as pool:
            results = list(
                pool.map(lambda _: one_concurrent_request(), range(args.concurrent))
            )
        concurrent_ok = sum(1 for status in results if status == 200)
        concurrent_wall = time.perf_counter() - concurrent_t0
    finally:
        try:
            client.close()
        except Exception:
            pass
        stop_server(proc)

    startup_summary = summarize(startup_times)
    unique_summary = summarize(unique_times)
    cached_summary = summarize(cached_times)
    panchanga_summary = summarize(panchanga_times)
    dasha_summary = summarize(dasha_times)
    strength_summary = summarize(strength_times)

    def verdict(name: str, value: float) -> str:
        lo, hi = OLD_RUST[name]
        if lo <= value <= hi:
            return "within old range"
        return f"outside old range ({lo:g}-{hi:g})"

    print("jyotish-api local HTTP benchmark")
    print(f"  binary: {args.binary}")
    print(f"  ephe:   {args.ephe}")
    print(f"  cpu:    {os.environ.get('BENCH_CPU', 'AMD Ryzen 5 2500U / reported above')}")
    print(f"  unique: {args.unique}   repeat: {args.repeat}   concurrent: {args.concurrent}")
    print()
    rss_startup_txt = (
        f"{rss_startup:.2f} MB ({verdict('rss_startup_mb', rss_startup)})"
        if rss_startup is not None
        else "n/a"
    )
    rss_after_txt = (
        f"{rss_after:.2f} MB ({verdict('rss_after_unique_mb', rss_after)})"
        if rss_after is not None
        else "n/a"
    )
    print(f"Startup to /readyz 200: {fmt_range(startup_summary, 's')} ({verdict('startup_s', startup_summary['median'])})")
    print(f"chart/full first:       {first_chart * 1000:.2f} ms ({verdict('chart_full_first_s', first_chart)})")
    print(f"chart/full unique:      {fmt_range(unique_summary)} ({verdict('chart_full_unique_s', unique_summary['median'])})")
    print(f"chart/full cached:      {fmt_range(cached_summary)} ({verdict('chart_full_cached_s', cached_summary['median'])})")
    print(f"panchanga:              {fmt_range(panchanga_summary)} ({verdict('panchanga_s', panchanga_summary['median'])})")
    print(f"dasha level 1:          {fmt_range(dasha_summary)} ({verdict('dasha_l1_s', dasha_summary['median'])})")
    print(f"strength:               {fmt_range(strength_summary)} ({verdict('strength_s', strength_summary['median'])})")
    print(f"RSS at startup:         {rss_startup_txt}")
    print(f"RSS after {args.unique} unique:  {rss_after_txt}")
    print(
        f"{args.unique}-request sequential: {unique_wall:.2f} s total, "
        f"{args.unique / unique_wall:.2f} charts/s, 0 failures"
    )
    print(
        f"{args.concurrent} concurrent chart/full: {concurrent_wall * 1000:.1f} ms wall, "
        f"{concurrent_ok}/{args.concurrent} HTTP 200"
    )
    print()
    print("Reference (README old Rust / Ryzen 5 2500U):")
    for key, (lo, hi) in OLD_RUST.items():
        print(f"  {key:24s} {lo:g} .. {hi:g}")
    return 0 if concurrent_ok == args.concurrent else 1


if __name__ == "__main__":
    sys.exit(main())
