"""Локальный просмотр каталогов и шаблонов с отслеживанием изменений."""
from hashlib import sha256
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import subprocess
from threading import Lock
import webbrowser

ROOT = Path(__file__).resolve().parents[2]
TEMPLATE = ROOT / "examples/viewer.html.in"
DATA = ROOT / "data"
WASM = Path(__file__).with_name("rcs.wasm.b64")


def build():
    # Cargo сообщает путь с учётом собственной конфигурации target-dir.
    result = subprocess.run(
        ["cargo", "build", "--release", "--no-default-features", "--example", "viewer",
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, stdout=subprocess.PIPE, check=True,
    )
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if item.get("target", {}).get("name") == "viewer" and item.get("executable"):
            return Path(item["executable"])
    raise RuntimeError("Cargo не сообщил путь к генератору")


def revision(manifests_only=False):
    digest = sha256()
    paths = sorted(DATA.glob("rolled/*/*/catalog.json"))
    paths += sorted(DATA.glob("rolled/*/family.json"))
    paths += sorted(DATA.glob("forms/*/geometry.rcs"))
    paths += sorted(DATA.glob("forms/*/form.json"))
    paths.append(DATA / "forms/verified-v1.json")
    if not manifests_only:
        paths += [TEMPLATE, WASM, *sorted(DATA.rglob("geometry.*")),
                  *sorted(DATA.rglob("calculation.json")), *sorted(DATA.rglob("calculated.jsonl"))]
    for path in paths:
        digest.update(path.relative_to(ROOT).as_posix().encode())
        try:
            stat = path.stat()
            digest.update(f"{stat.st_size}/{stat.st_mtime_ns}".encode())
        except FileNotFoundError:
            digest.update(b"missing")
    return digest.hexdigest()


class Viewer(ThreadingHTTPServer):
    def __init__(self, exe):
        super().__init__(("127.0.0.1", 0), Handler)
        self.exe = exe
        self.manifests = revision(True)
        self.lock = Lock()
        self.version = self.page = None

    def render(self):
        with self.lock:
            version = revision()
            if self.version == version:
                return self.page
            manifests = revision(True)
            if manifests != self.manifests:
                self.exe = build()
                self.manifests = manifests
            result = subprocess.run(
                [self.exe, "--live-json"], cwd=ROOT, timeout=90,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            )
            if result.returncode:
                raise ValueError(result.stderr.decode("utf-8", "replace"))
            template = TEMPLATE.read_bytes()
            if template.count(b"__CATALOGUE__") != 1 or template.count(b"const liveVersion=null;") != 1:
                raise ValueError("Неверный шаблон просмотрщика")
            page = template.replace(b"const liveVersion=null;",
                                    b'const liveVersion="' + version.encode() + b'";')
            self.page = page.replace(b"__RCS_WASM__", WASM.read_bytes()).replace(b"__CATALOGUE__", result.stdout.strip())
            self.version = version
            return self.page


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        if self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}":
            self.send_error(403)
            return
        status = 200
        mime = "text/html"
        try:
            if self.path == "/revision":
                mime = "text/plain"
                data = revision().encode()
            elif self.path == "/":
                data = self.server.render()
            else:
                self.send_error(404)
                return
        except (OSError, ValueError, subprocess.SubprocessError) as err:
            status = 503
            mime = "text/html"
            data = ('<!doctype html><meta charset="utf-8"><title>RConcrete Sections</title>'
                    '<h2>База не загружена</h2><pre>' + escape(str(err)) +
                    '</pre><p>Исправьте файл и обновите страницу.</p>').encode()
        self.send_response(status)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    with Viewer(build()) as server:
        url = f"http://127.0.0.1:{server.server_port}/"
        print(f"RConcrete Sections · {url} · Ctrl+C для выхода", flush=True)
        webbrowser.open(url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
