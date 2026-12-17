#!/usr/bin/env python3
"""Serve examples/ (like `python3 -m http.server`) and collect benchmark results from a phone.

  python3 scripts/serve.py 8000

  GET  /ping      -> "pong" (a quick check from the phone)
  POST /results   -> JSON body, at most 64 KB, only from a private-network (or loopback) address; saved to
                     results/iphone-<UTC stamp>.json and one line is printed here.
Standard library only. Plain HTTP, no certificate: it is for a trusted home network. Stop it with Ctrl-C.
"""
import datetime
import ipaddress
import json
import os
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXAMPLES = os.path.join(ROOT, "examples")
RESULTS = os.path.join(ROOT, "results")
MAX_BYTES = 64 * 1024


def is_private(addr: str) -> bool:
    try:
        ip = ipaddress.ip_address(addr.split("%")[0])
    except ValueError:
        return False
    if getattr(ip, "ipv4_mapped", None):
        ip = ip.ipv4_mapped
    return ip.is_private or ip.is_loopback or ip.is_link_local


class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def _reply(self, code: int, text: str):
        body = text.encode()
        self.send_response(code)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.split("?")[0] == "/ping":
            return self._reply(200, "pong")
        return super().do_GET()

    def do_POST(self):
        if self.path.split("?")[0] != "/results":
            return self._reply(404, "not found")
        if not is_private(self.client_address[0]):
            return self._reply(403, "only private-network addresses")
        try:
            n = int(self.headers.get("Content-Length", "-1"))
        except ValueError:
            n = -1
        if n < 0:
            return self._reply(411, "Content-Length required")
        if n > MAX_BYTES:
            return self._reply(413, f"too big (limit {MAX_BYTES} bytes)")
        raw = self.rfile.read(n)
        try:
            data = json.loads(raw)
        except ValueError:
            return self._reply(400, "not JSON")
        os.makedirs(RESULTS, exist_ok=True)
        stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        path = os.path.join(RESULTS, f"iphone-{stamp}.json")
        k = 1
        while os.path.exists(path):
            k += 1
            path = os.path.join(RESULTS, f"iphone-{stamp}-{k}.json")
        with open(path, "w") as f:
            json.dump(data, f, indent=1)
        cand = data.get("candidate", "?") if isinstance(data, dict) else "?"
        ua = (data.get("ua") if isinstance(data, dict) else None) or self.headers.get("User-Agent", "?")
        print(f"RESULTS {cand} from {self.client_address[0]} -> {os.path.relpath(path, ROOT)} ({n} bytes) UA: {ua}", flush=True)
        return self._reply(200, "ok")

    def log_message(self, fmt, *args):
        if "/ping" in (args[0] if args else ""):
            return
        super().log_message(fmt, *args)


class Server(ThreadingHTTPServer):
    request_queue_size = 128  # a page asks for many files at once; Python's default of 5 makes macOS reset connections


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8000
    srv = Server(("0.0.0.0", port), partial(Handler, directory=EXAMPLES))
    print(f"serving {EXAMPLES} on http://0.0.0.0:{port}/  (phone: http://<computer-name>.local:{port}/index.html)\nresults go to {RESULTS}/ ; Ctrl-C stops", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("stopped")


if __name__ == "__main__":
    main()
