"""Desktop sizing and single-instance behavior for clockifyREA."""

from __future__ import annotations

import ctypes
import json
import os
import threading
import time
from functools import wraps
from pathlib import Path

COMPACT_SIZE = (400, 620)
EXPANDED_SIZE = (1160, 820)


def physical_coordinates(function):
    """Use one physical-pixel coordinate space across mixed-DPI monitors/threads."""
    @wraps(function)
    def wrapped(*args, **kwargs):
        previous = None
        setter = None
        if os.name == "nt":
            try:
                setter = ctypes.windll.user32.SetThreadDpiAwarenessContext
                setter.restype = ctypes.c_void_p
                setter.argtypes = [ctypes.c_void_p]
                previous = setter(ctypes.c_void_p(-4))
            except AttributeError:
                pass
        try:
            return function(*args, **kwargs)
        finally:
            if previous and setter:
                setter(previous)
    return wrapped


@physical_coordinates
def monitors():
    if os.name != "nt":
        return [{"left": 0, "top": 0, "right": 1920, "bottom": 1040, "primary": True}]
    from ctypes import wintypes

    class Info(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("monitor", wintypes.RECT),
                    ("work", wintypes.RECT), ("flags", wintypes.DWORD)]

    result = []
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HMONITOR,
                                       wintypes.HDC, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)

    def collect(handle, _dc, _rect, _data):
        info = Info()
        info.size = ctypes.sizeof(info)
        if ctypes.windll.user32.GetMonitorInfoW(handle, ctypes.byref(info)):
            result.append({"left": info.work.left, "top": info.work.top,
                           "right": info.work.right, "bottom": info.work.bottom,
                           "primary": bool(info.flags & 1)})
        return True

    ctypes.windll.user32.EnumDisplayMonitors(None, None, callback_type(collect), 0)
    return result or [{"left": 0, "top": 0, "right": 1280, "bottom": 720, "primary": True}]


def launch_bounds(screens=None, compact=True):
    screens = screens or monitors()
    portrait = [s for s in screens if s["bottom"] - s["top"] > s["right"] - s["left"]]
    # The reference is the lower-left corner of the right-hand portrait display.
    screen = max(portrait, key=lambda s: s["left"]) if portrait else next(
        (s for s in screens if s["primary"]), screens[0])
    available_w, available_h = screen["right"] - screen["left"], screen["bottom"] - screen["top"]
    target_w, target_h = COMPACT_SIZE if compact else EXPANDED_SIZE
    width, height = min(target_w, available_w - 12), min(target_h, available_h - 24)
    return {"x": screen["left"] + 6, "y": screen["bottom"] - height - 16,
            "width": width, "height": height}


def resized_bounds(start, dx, dy, edge):
    if edge not in ("n", "s", "e", "w", "ne", "nw", "se", "sw"):
        raise ValueError("Invalid resize edge")
    result = {key: int(start[key]) for key in ("x", "y", "width", "height")}
    dx, dy = max(-10000, min(10000, int(dx))), max(-10000, min(10000, int(dy)))
    if "e" in edge or "w" in edge:
        result["width"] = max(320, result["width"] + (-dx if "w" in edge else dx))
        if "w" in edge:
            result["x"] = int(start["x"]) + int(start["width"]) - result["width"]
    if "n" in edge or "s" in edge:
        result["height"] = max(380, result["height"] + (-dy if "n" in edge else dy))
        if "n" in edge:
            result["y"] = int(start["y"]) + int(start["height"]) - result["height"]
    return result


class DesktopBridge:
    def __init__(self, update_status):
        self._window = None
        self._lock = threading.Lock()
        self._update_status = update_status

    @physical_coordinates
    def _bounds(self):
        if os.name == "nt" and self._window.native is not None:
            from ctypes import wintypes
            rect = wintypes.RECT()
            ctypes.windll.user32.GetWindowRect(ctypes.c_void_p(int(self._window.native.Handle.ToInt64())),
                                               ctypes.byref(rect))
            return {"x": rect.left, "y": rect.top, "width": rect.right - rect.left,
                    "height": rect.bottom - rect.top}
        return {"x": self._window.x, "y": self._window.y,
                "width": self._window.width, "height": self._window.height}

    @physical_coordinates
    def _set_bounds(self, bounds):
        if os.name == "nt" and self._window.native is not None:
            ctypes.windll.user32.SetWindowPos(
                ctypes.c_void_p(int(self._window.native.Handle.ToInt64())), None,
                bounds["x"], bounds["y"], bounds["width"], bounds["height"], 0x0014)
        else:
            self._window.resize(bounds["width"], bounds["height"])
            self._window.move(bounds["x"], bounds["y"])

    def home(self):
        """Every launch, including a second shortcut launch, returns to compact home."""
        with self._lock:
            self._window.restore()
            self._set_bounds(launch_bounds())
            self._window.show()
        return True

    def toggle_view(self):
        if not self._lock.acquire(blocking=False):
            return False
        try:
            self._window.restore()
            start = self._bounds()
            compact = start["width"] > 600
            target = launch_bounds(compact=compact)
            # Animate the actual native frame, keeping the lower-left anchor fixed.
            for step in range(1, 25):
                t = step / 24
                eased = 1 - (1 - t) ** 3
                self._set_bounds({k: round(start[k] + (target[k] - start[k]) * eased) for k in target})
                time.sleep(0.012)
            return True
        finally:
            self._lock.release()

    def open_update_folder(self):
        folder = self._update_status().get("source_dir")
        if folder and Path(folder).is_dir() and os.name == "nt":
            os.startfile(folder)
            return True
        return False

    def window_state(self):
        return self._bounds()

    def resize(self, payload):
        with self._lock:
            bounds = resized_bounds(payload["start"], payload["dx"], payload["dy"], payload["edge"])
            self._set_bounds(bounds)
            return self._bounds()

    def minimize(self):
        self._window.minimize()

    def close(self):
        self._window.destroy()

    @physical_coordinates
    def frame_metrics(self):
        if os.name != "nt" or self._window.native is None:
            return {"caption": False}
        from ctypes import wintypes
        handle = ctypes.c_void_p(int(self._window.native.Handle.ToInt64()))
        client = wintypes.RECT()
        ctypes.windll.user32.GetClientRect(handle, ctypes.byref(client))
        style = ctypes.windll.user32.GetWindowLongW(handle, -16)
        return {"caption": bool(style & 0x00C00000),
                "client_width": client.right, "client_height": client.bottom}


def acquire_instance_lock(data_dir):
    """Keep a Windows file lock open for the entire desktop process lifetime."""
    if os.name != "nt":
        return True
    import msvcrt
    Path(data_dir).mkdir(parents=True, exist_ok=True)
    lock = open(Path(data_dir) / "desktop.lock", "a+b")
    try:
        # Reading a byte already locked by the first process raises on Windows.
        if os.fstat(lock.fileno()).st_size == 0:
            lock.write(b"1")
            lock.flush()
        lock.seek(0)
        msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
    except OSError:
        lock.close()
        return None
    return lock
