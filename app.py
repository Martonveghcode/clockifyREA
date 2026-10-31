"""clockifyREA: local timer and reports, with compact desktop launch."""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import sys
import threading
import webbrowser
from contextlib import closing, contextmanager
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse
from urllib.request import Request, urlopen

from desktop import DesktopBridge, acquire_instance_lock, launch_bounds


ROOT = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
WEB = ROOT / "web"
SEED = ROOT / "projects.seed.json"
APP_DATA = Path(os.environ.get("LOCALAPPDATA", Path.home() / ".local" / "share")) / "ClockifyLocal"
DB = APP_DATA / "clockify-local.sqlite3"
VERSION = "2.0.3"


def update_status():
    install_root = Path(sys.executable).parent if getattr(sys, "frozen", False) else ROOT
    source = ROOT
    try:
        source = Path(json.loads((install_root / "install.json").read_text(encoding="utf-8-sig"))["source_dir"])
    except (OSError, ValueError, KeyError):
        pass
    available = VERSION
    try:
        candidate = json.loads((source / "version.json").read_text(encoding="utf-8-sig"))["version"]
        if all(part.isdigit() for part in candidate.split(".")):
            available = candidate
    except (OSError, ValueError, KeyError, AttributeError):
        pass
    newer = tuple(map(int, available.split("."))) > tuple(map(int, VERSION.split(".")))
    return {"version": VERSION, "available_version": available, "update_available": newer,
            "source_dir": str(source) if source.is_dir() else None}


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def parse_instant(value: str) -> str:
    if not isinstance(value, str):
        raise ValueError("A date and time are required")
    try:
        instant = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise ValueError("Invalid date and time") from exc
    if instant.tzinfo is None:
        raise ValueError("Date and time must include a timezone")
    return instant.astimezone(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def duration_seconds(start: str, end: str | None) -> int:
    a = datetime.fromisoformat(start.replace("Z", "+00:00"))
    b = datetime.fromisoformat((end or utc_now()).replace("Z", "+00:00"))
    return max(0, int((b - a).total_seconds()))


def connect(db_path: Path = DB) -> sqlite3.Connection:
    db_path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(db_path, timeout=15)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA foreign_keys=ON")
    return conn


@contextmanager
def db_session(db_path: Path = DB):
    with closing(connect(db_path)) as con:
        with con:
            yield con


def initialize(db_path: Path = DB, seed_path: Path = SEED) -> None:
    with db_session(db_path) as con:
        con.executescript("""
        CREATE TABLE IF NOT EXISTS projects (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL COLLATE NOCASE UNIQUE,
            color TEXT NOT NULL DEFAULT '#03A9F4',
            archived INTEGER NOT NULL DEFAULT 0,
            billable INTEGER NOT NULL DEFAULT 0,
            client TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS entries (
            id INTEGER PRIMARY KEY,
            description TEXT NOT NULL DEFAULT '',
            project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
            start_utc TEXT NOT NULL,
            end_utc TEXT,
            billable INTEGER NOT NULL DEFAULT 0,
            created_utc TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_entries_start ON entries(start_utc DESC);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_one_running ON entries((1)) WHERE end_utc IS NULL;
        """)
        if con.execute("SELECT COUNT(*) FROM projects").fetchone()[0] == 0 and seed_path.exists():
            for p in json.loads(seed_path.read_text(encoding="utf-8")):
                con.execute("INSERT OR IGNORE INTO projects(name,color,archived,billable,client) VALUES(?,?,?,?,?)",
                            (p["name"], p.get("color") or "#03A9F4", int(p.get("archived", False)),
                             int(p.get("billable", False)), p.get("client") or ""))


def list_projects(con: sqlite3.Connection) -> list[dict]:
    return [dict(x) for x in con.execute("SELECT * FROM projects ORDER BY archived,name COLLATE NOCASE")]


def list_entries(con: sqlite3.Connection, limit: int = 500) -> list[dict]:
    rows = con.execute("""SELECT e.*,p.name AS project_name,p.color AS project_color
                          FROM entries e LEFT JOIN projects p ON p.id=e.project_id
                          ORDER BY e.start_utc DESC LIMIT ?""", (limit,))
    return [dict(x) for x in rows]


def project_id_or_none(con: sqlite3.Connection, value) -> int | None:
    if value in (None, "", 0):
        return None
    try:
        ident = int(value)
    except (TypeError, ValueError) as exc:
        raise ValueError("Invalid project") from exc
    if not con.execute("SELECT 1 FROM projects WHERE id=?", (ident,)).fetchone():
        raise ValueError("Project not found")
    return ident


def clean_description(value) -> str:
    if not isinstance(value, str):
        raise ValueError("Description must be text")
    return value.strip()[:500]


def start_timer(con: sqlite3.Connection, payload: dict) -> int:
    description = clean_description(payload.get("description", ""))
    project_id = project_id_or_none(con, payload.get("project_id"))
    now = utc_now()
    con.execute("UPDATE entries SET end_utc=? WHERE end_utc IS NULL", (now,))
    cur = con.execute("INSERT INTO entries(description,project_id,start_utc,billable,created_utc) VALUES(?,?,?,?,?)",
                      (description, project_id, now, int(bool(payload.get("billable"))), now))
    return cur.lastrowid


def stop_timer(con: sqlite3.Connection) -> None:
    con.execute("UPDATE entries SET end_utc=? WHERE end_utc IS NULL", (utc_now(),))


def add_entry(con: sqlite3.Connection, payload: dict) -> int:
    start = parse_instant(payload.get("start"))
    end = parse_instant(payload.get("end"))
    if end <= start:
        raise ValueError("End must be after start")
    cur = con.execute("INSERT INTO entries(description,project_id,start_utc,end_utc,billable,created_utc) VALUES(?,?,?,?,?,?)",
                      (clean_description(payload.get("description", "")), project_id_or_none(con, payload.get("project_id")),
                       start, end, int(bool(payload.get("billable"))), utc_now()))
    return cur.lastrowid


def update_entry(con: sqlite3.Connection, entry_id: int, payload: dict) -> None:
    row = con.execute("SELECT * FROM entries WHERE id=?", (entry_id,)).fetchone()
    if not row:
        raise ValueError("Entry not found")
    start = parse_instant(payload["start"]) if "start" in payload else row["start_utc"]
    end = parse_instant(payload["end"]) if "end" in payload and payload["end"] is not None else row["end_utc"]
    if end is not None and end <= start:
        raise ValueError("End must be after start")
    description = clean_description(payload["description"]) if "description" in payload else row["description"]
    project_id = project_id_or_none(con, payload["project_id"]) if "project_id" in payload else row["project_id"]
    billable = int(bool(payload["billable"])) if "billable" in payload else row["billable"]
    con.execute("UPDATE entries SET description=?,project_id=?,start_utc=?,end_utc=?,billable=? WHERE id=?",
                (description, project_id, start, end, billable, entry_id))


def add_project(con: sqlite3.Connection, payload: dict) -> int:
    name = str(payload.get("name", "")).strip()[:120]
    if not name:
        raise ValueError("Project name is required")
    color = str(payload.get("color") or "#03A9F4")
    if len(color) != 7 or color[0] != "#" or any(c not in "0123456789abcdefABCDEF" for c in color[1:]):
        raise ValueError("Invalid project color")
    cur = con.execute("INSERT INTO projects(name,color,client,billable) VALUES(?,?,?,?)",
                      (name, color, str(payload.get("client") or "")[:120], int(bool(payload.get("billable")))))
    return cur.lastrowid


class Handler(BaseHTTPRequestHandler):
    server_version = "ClockifyLocal/1.0"

    def log_message(self, fmt, *args):
        pass

    def _json(self, status: int, data: dict):
        raw = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def _allowed(self) -> bool:
        host = self.headers.get("Host", "").split(":")[0]
        if host not in ("localhost", "127.0.0.1"):
            self._json(403, {"error": "Local access only"})
            return False
        return True

    def _mutating(self) -> bool:
        if not self._allowed():
            return False
        origin = self.headers.get("Origin")
        expected = f"http://{self.headers.get('Host')}"
        if origin and origin != expected:
            self._json(403, {"error": "Cross-origin requests are blocked"})
            return False
        if self.headers.get("X-Clockify-Local") != "1" or self.headers.get("Content-Type", "").split(";")[0] != "application/json":
            self._json(403, {"error": "Invalid local request"})
            return False
        return True

    def _body(self) -> dict:
        size = int(self.headers.get("Content-Length", "0"))
        if size < 0 or size > 100_000:
            raise ValueError("Request too large")
        payload = json.loads(self.rfile.read(size))
        if not isinstance(payload, dict):
            raise ValueError("Expected an object")
        return payload

    def do_GET(self):
        if not self._allowed():
            return
        path = urlparse(self.path).path
        if path.startswith("/api/"):
            with db_session(self.server.db_path) as con:
                if path == "/api/state":
                    self._json(200, {"projects": list_projects(con), "entries": list_entries(con), "now": utc_now()})
                elif path == "/api/health":
                    self._json(200, {"ok": True, "app": "clockifyREA", "version": VERSION})
                elif path == "/api/update":
                    self._json(200, update_status())
                elif path == "/api/window":
                    bridge = getattr(self.server, "desktop_bridge", None)
                    self._json(200, {"desktop": bool(bridge), "bounds": bridge.window_state() if bridge else None,
                                     "frame": bridge.frame_metrics() if bridge else None})
                else:
                    self._json(404, {"error": "Not found"})
            return
        name = path.lstrip("/") or "index.html"
        if name not in ("index.html", "app.js", "style.css"):
            self.send_error(404)
            return
        target = WEB / name
        if not target.exists():
            self.send_error(404)
            return
        raw = target.read_bytes()
        kind = {"index.html": "text/html", "app.js": "text/javascript", "style.css": "text/css"}[name]
        self.send_response(200)
        self.send_header("Content-Type", kind + "; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def _write(self, method: str):
        if not self._mutating():
            return
        path = urlparse(self.path).path
        try:
            payload = self._body()
            if method == "POST" and path == "/api/activate":
                bridge = getattr(self.server, "desktop_bridge", None)
                if bridge:
                    threading.Thread(target=bridge.home, daemon=True).start()
                self._json(200, {"ok": bool(bridge)})
                return
            if method == "POST" and path in ("/api/window/toggle", "/api/window/resize", "/api/window/minimize", "/api/window/close", "/api/update/open"):
                bridge = getattr(self.server, "desktop_bridge", None)
                if not bridge:
                    self._json(400, {"error": "Open the desktop app to use this control"})
                    return
                if path == "/api/window/toggle":
                    ok = bridge.toggle_view()
                    self._json(200, {"ok": ok, "bounds": bridge.window_state()})
                elif path == "/api/window/resize":
                    self._json(200, {"ok": True, "bounds": bridge.resize(payload)})
                elif path == "/api/window/minimize":
                    bridge.minimize()
                    self._json(200, {"ok": True})
                elif path == "/api/window/close":
                    self._json(200, {"ok": True})
                    threading.Timer(0.1, bridge.close).start()
                else:
                    self._json(200, {"ok": bridge.open_update_folder()})
                return
            with db_session(self.server.db_path) as con:
                if method == "POST" and path == "/api/timer/start":
                    result = {"id": start_timer(con, payload)}
                elif method == "POST" and path == "/api/timer/stop":
                    stop_timer(con); result = {"ok": True}
                elif method == "POST" and path == "/api/entries":
                    result = {"id": add_entry(con, payload)}
                elif method == "POST" and path == "/api/projects":
                    result = {"id": add_project(con, payload)}
                elif method == "PUT" and path.startswith("/api/entries/"):
                    update_entry(con, int(path.rsplit("/", 1)[1]), payload); result = {"ok": True}
                elif method == "DELETE" and path.startswith("/api/entries/"):
                    con.execute("DELETE FROM entries WHERE id=?", (int(path.rsplit("/", 1)[1]),)); result = {"ok": True}
                elif method == "PUT" and path.startswith("/api/projects/"):
                    ident = int(path.rsplit("/", 1)[1])
                    row = con.execute("SELECT * FROM projects WHERE id=?", (ident,)).fetchone()
                    if not row: raise ValueError("Project not found")
                    name = str(payload.get("name", row["name"])).strip()[:120]
                    if not name: raise ValueError("Project name is required")
                    color = str(payload.get("color", row["color"]))
                    if len(color) != 7 or color[0] != "#" or any(c not in "0123456789abcdefABCDEF" for c in color[1:]):
                        raise ValueError("Invalid project color")
                    con.execute("UPDATE projects SET name=?,color=?,archived=?,billable=?,client=? WHERE id=?",
                                (name,color,int(bool(payload.get("archived",row["archived"]))),
                                 int(bool(payload.get("billable",row["billable"]))),
                                 str(payload.get("client",row["client"]))[:120],ident))
                    result = {"ok": True}
                else:
                    self._json(404, {"error": "Not found"}); return
            self._json(200, result)
        except (ValueError, TypeError, json.JSONDecodeError, sqlite3.IntegrityError) as exc:
            self._json(400, {"error": str(exc)})

    def do_POST(self): self._write("POST")
    def do_PUT(self): self._write("PUT")
    def do_DELETE(self): self._write("DELETE")


def start_server(port: int = 8765, db_path: Path = DB, seed_path: Path = SEED):
    initialize(db_path, seed_path)
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.db_path = db_path
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server


def main():
    parser = argparse.ArgumentParser(description="Offline time tracker and local dashboard")
    parser.add_argument("--web-only", action="store_true", help="Open in the default browser")
    parser.add_argument("--no-browser", action="store_true", help="Serve without opening a window")
    parser.add_argument("--port", type=int, default=8765)
    args = parser.parse_args()
    instance_lock = None
    if not args.web_only and not args.no_browser:
        instance_lock = acquire_instance_lock(APP_DATA)
        if instance_lock is None:
            # Reuse the existing window rather than opening a second server/window.
            for _ in range(30):
                try:
                    request = Request(f"http://127.0.0.1:{args.port}/api/activate", data=b"{}",
                                      headers={"Content-Type": "application/json", "X-Clockify-Local": "1"})
                    with urlopen(request, timeout=2):
                        return
                except OSError:
                    threading.Event().wait(0.2)
            return
    server = start_server(args.port)
    url = f"http://127.0.0.1:{server.server_address[1]}"
    print(f"clockifyREA: {url}", flush=True)
    try:
        if args.no_browser:
            threading.Event().wait()
        elif args.web_only:
            webbrowser.open(url)
            threading.Event().wait()
        else:
            try:
                import webview
            except ImportError:
                webbrowser.open(url)
                threading.Event().wait()
            else:
                try:
                    bridge = DesktopBridge(update_status)
                    bounds = launch_bounds()
                    # pywebview multiplies initial coordinates by the Windows scale.
                    scale = 1
                    if os.name == "nt":
                        import ctypes
                        try:
                            scale = ctypes.windll.shcore.GetScaleFactorForDevice(0) / 100
                        except OSError:
                            pass
                    bridge._window = webview.create_window(
                        "clockifyREA", url, width=bounds["width"], height=bounds["height"],
                        x=round(bounds["x"] / scale), y=round(bounds["y"] / scale),
                        min_size=(320, 380), resizable=True, background_color="#344b5c",
                        frameless=True, easy_drag=False)
                    server.desktop_bridge = bridge
                    bridge._window.events.shown += bridge.home
                    webview.start()
                except Exception:
                    webbrowser.open(url)
                    threading.Event().wait()
    except KeyboardInterrupt:
        pass
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    main()
