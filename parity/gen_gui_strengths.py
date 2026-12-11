"""Generate GUI-oracle strength vectors from the Jagannatha Hora desktop app.

Oracle (read-only): D:\\Astrology\\jhora-mcp-rust\\target\\release\\jhora-mcp.exe,
a stdio MCP server (newline-delimited JSON-RPC) whose
``jhora_copy_complete_calculations`` tool drives the running Jagannatha Hora
window (Enter Birthdata dialog + Copy-complete-calculations) and returns the
app's own complete-calculations text. This is an independent oracle from the
PyJHora service used by the other parity generators.

Protocol: initialize -> notifications/initialized -> tools/call, sequential in
one server session (each GUI calculation takes ~15-30s). Responses are
id-correlated; the tool result arrives as MCP ``content[0].text`` containing a
JSON string ``{"raw_text": "..."}`` (see jhora-mcp-rust src/main.rs
``tool_result`` / ``handle_call``).

Outputs (next to this script):
  - gui_raw_<label>.txt  full raw complete-calculations text per sample
  - gui_strengths_vectors.json {generated_by, source, samples:[{label, birth,
    shadbala_lines, bhava_bala_lines, raw_chars}]} where the *_lines are the
    captured Shadbala / Bhava Bala blocks (header + following lines, capped
    at 26 lines, stopping at the blank-line-separated next section).
"""
import os
import json
import queue
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

EXE = os.environ.get("JHORA_MCP_EXE", r"D:\Astrology\jhora-mcp-rust\target\release\jhora-mcp.exe")
OUT_DIR = Path(__file__).resolve().parent
INIT_TIMEOUT_S = 30
HEALTH_TIMEOUT_S = 30
CALL_TIMEOUT_S = 240

SAMPLES = [
    ("Delhi-1990", {
        "date": "01/01/1990", "time": "12:34:00",
        "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
        "city": "Delhi",
    }),
    ("Mumbai-2000", {
        "date": "29/02/2000", "time": "23:59:00",
        "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5,
        "city": "Mumbai",
    }),
    ("Sydney-2025", {
        "date": "31/12/2025", "time": "18:45:00",
        "lat": -33.8688, "lon": 151.2093, "timezone_offset_hours": 11,
        "city": "Sydney",
    }),
]


class McpStdioClient:
    """Minimal newline-delimited JSON-RPC MCP client over text pipes."""

    def __init__(self, exe: str):
        self.proc = subprocess.Popen(
            [exe],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
        )
        self._queue: "queue.Queue[str | None]" = queue.Queue()
        self._next_id = 1
        self._reader = threading.Thread(target=self._pump, daemon=True)
        self._reader.start()

    def _pump(self) -> None:
        try:
            assert self.proc.stdout is not None
            for line in self.proc.stdout:
                self._queue.put(line)
        except Exception:
            pass
        finally:
            self._queue.put(None)  # EOF sentinel

    def send(self, obj: dict) -> None:
        assert self.proc.stdin is not None
        self.proc.stdin.write(json.dumps(obj) + "\n")
        self.proc.stdin.flush()

    def request(self, method: str, params: dict, timeout_s: float) -> dict:
        req_id = self._next_id
        self._next_id += 1
        self.send({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params})
        deadline = time.monotonic() + timeout_s
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(
                    f"timed out after {timeout_s:.0f}s waiting for id={req_id} ({method})"
                )
            try:
                line = self._queue.get(timeout=remaining)
            except queue.Empty:
                raise TimeoutError(
                    f"timed out after {timeout_s:.0f}s waiting for id={req_id} ({method})"
                ) from None
            if line is None:
                raise EOFError(f"server stdout closed while waiting for id={req_id} ({method})")
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                print(f"  [non-JSON line ignored] {line[:200]!r}", file=sys.stderr)
                continue
            if msg.get("id") == req_id:
                if "error" in msg:
                    raise RuntimeError(f"JSON-RPC error for {method}: {msg['error']}")
                return msg
            # Notification or out-of-order message: log and keep waiting.
            print(f"  [interleaved msg ignored] {str(msg)[:200]}", file=sys.stderr)

    def notify(self, method: str, params: dict | None = None) -> None:
        msg: dict = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        self.send(msg)

    def call_tool(self, name: str, arguments: dict, timeout_s: float) -> dict:
        return self.request(
            "tools/call", {"name": name, "arguments": arguments}, timeout_s
        )

    def close(self) -> None:
        try:
            if self.proc.stdin is not None:
                self.proc.stdin.close()
        except Exception:
            pass
        try:
            self.proc.wait(timeout=5)
        except Exception:
            try:
                self.proc.terminate()
                self.proc.wait(timeout=5)
            except Exception:
                try:
                    self.proc.kill()
                except Exception:
                    pass


def extract_raw_text(resp: dict) -> str:
    """Pull raw_text out of an MCP tools/call response.

    The server returns content[0].text = JSON string {"raw_text": "..."}
    (or the plain error message when isError). Accept also structuredContent
    and plain-text content defensively.
    """
    result = resp.get("result") or {}
    texts: list[str] = []
    for item in result.get("content") or []:
        if isinstance(item, dict) and isinstance(item.get("text"), str):
            texts.append(item["text"])
    if result.get("isError"):
        raise RuntimeError("tool returned isError: " + ("\n".join(texts) or str(result)))
    for text in texts:
        try:
            parsed = json.loads(text)
        except (json.JSONDecodeError, TypeError):
            continue
        if isinstance(parsed, dict) and isinstance(parsed.get("raw_text"), str):
            return parsed["raw_text"]
    structured = result.get("structuredContent") or {}
    if isinstance(structured, dict) and isinstance(structured.get("raw_text"), str):
        return structured["raw_text"]
    if texts and all(not t.lstrip().startswith("{") for t in texts):
        return "\n".join(texts)
    raise RuntimeError(f"no raw_text found in response: {str(resp)[:500]}")


def capture_block(lines: list[str], start: int, max_lines: int = 26) -> list[str]:
    """Header line + following lines, stopping at the blank-line-separated
    next section (a blank line after at least the header + 1 content line),
    capped at max_lines total."""
    out: list[str] = []
    for line in lines[start:start + max_lines]:
        if not line.strip():
            if len(out) >= 2:
                break
            continue  # blank right after header: skip, keep scanning
        out.append(line.rstrip())
    return out


def find_shadbala(lines: list[str]) -> list[str]:
    for i, line in enumerate(lines):
        if "shadbala" in line.lower():
            return capture_block(lines, i)
    return []


def find_bhava_bala(lines: list[str]) -> list[str]:
    # Only a genuine Bhava-Bala header counts: a line mentioning Bhava with
    # "Bala" (e.g. "Bhava Bala"), or a truncated "Bhava B..." header variant.
    # NOTE: the Jagannatha Hora copy-complete text contains NO Bhava Bala
    # section (its only "bala" line is the Shadbala table header), while a
    # plain "Bhava Lagna ..." sphuta-position line does exist — capturing
    # that as Bhava Bala would be wrong, so there is deliberately no
    # fallback to arbitrary "Bhava" lines; absence yields [].
    for i, line in enumerate(lines):
        low = line.lower()
        if "bhava" in low and ("bala" in low or re.match(r"\s*bhava\s+b\b", low)):
            return capture_block(lines, i)
    return []


def main() -> int:
    client = McpStdioClient(EXE)
    samples_out: list[dict] = []
    try:
        init_resp = client.request(
            "initialize",
            {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": {"name": "gen_gui_strengths", "version": "0.1.0"},
            },
            INIT_TIMEOUT_S,
        )
        print(f"initialize -> {json.dumps(init_resp.get('result', {}))[:300]}")
        client.notify("notifications/initialized", {})

        try:
            health = client.call_tool("jhora_health", {}, HEALTH_TIMEOUT_S)
            print(f"jhora_health -> {json.dumps(health)[:500]}")
        except Exception as exc:  # health is advisory only
            print(f"jhora_health failed (continuing): {exc}", file=sys.stderr)

        for label, birth in SAMPLES:
            print(f"\n=== {label}: {birth} ===", flush=True)
            record: dict = {
                "label": label,
                "birth": dict(birth),
                "shadbala_lines": [],
                "bhava_bala_lines": [],
                "raw_chars": 0,
            }
            try:
                t0 = time.monotonic()
                resp = client.call_tool(
                    "jhora_copy_complete_calculations", dict(birth), CALL_TIMEOUT_S
                )
                raw_text = extract_raw_text(resp)
                elapsed = time.monotonic() - t0
            except Exception as exc:
                record["error"] = f"{type(exc).__name__}: {exc}"
                print(f"  FAILED: {record['error']}", file=sys.stderr, flush=True)
                samples_out.append(record)
                continue

            raw_path = OUT_DIR / f"gui_raw_{label}.txt"
            raw_path.write_text(raw_text, encoding="utf-8")

            lines = raw_text.splitlines()
            record["shadbala_lines"] = find_shadbala(lines)
            record["bhava_bala_lines"] = find_bhava_bala(lines)
            record["raw_chars"] = len(raw_text)
            print(
                f"  ok in {elapsed:.1f}s: raw_chars={len(raw_text)} lines={len(lines)} "
                f"shadbala_lines={len(record['shadbala_lines'])} "
                f"bhava_bala_lines={len(record['bhava_bala_lines'])} -> {raw_path.name}",
                flush=True,
            )
            samples_out.append(record)
    finally:
        client.close()

    payload = {
        "generated_by": "gen_gui_strengths.py",
        "source": "Jagannatha Hora GUI via jhora-mcp-rust copy-complete",
        "samples": samples_out,
    }
    out_path = OUT_DIR / "gui_strengths_vectors.json"
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"\nwrote {out_path} ({len(samples_out)} samples)")

    for s in samples_out:
        print(f"\n--- {s['label']}: raw_chars={s['raw_chars']} "
              f"shadbala={len(s['shadbala_lines'])} bhava_bala={len(s['bhava_bala_lines'])}"
              + (f" error={s['error']}" if "error" in s else ""))
    delhi = next((s for s in samples_out if s["label"] == "Delhi-1990"), None)
    if delhi and delhi["shadbala_lines"]:
        print("\nDelhi shadbala lines (first 12):")
        for line in delhi["shadbala_lines"][:12]:
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
