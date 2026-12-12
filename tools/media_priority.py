"""Coordinate Windows media sessions with an opt-in Apple Media Service peer."""
# SPDX-License-Identifier: MIT
from pathlib import Path
import subprocess

BUILD = Path(__file__).resolve().parents[1] / "build"
PLAYER = BUILD / "MediaPriority.exe"
PHONE = BUILD / "exclusive/phone-media.dpapi"


def invoke(mode, timeout, *, expected=None):
    try:
        result = subprocess.run([PLAYER, mode], stdin=subprocess.DEVNULL, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                timeout=timeout, creationflags=subprocess.CREATE_NO_WINDOW)
        print(f"Media {mode}: {result.stdout.strip()} ({result.returncode}).", flush=True)
        return result.returncode == 0 and (expected is None or result.stdout.strip() == expected)
    except (OSError, subprocess.SubprocessError) as exc:
        print(f"Media {mode}: {type(exc).__name__}.", flush=True)
        return False


def pause_windows():
    # No keyboard injection, no toggle and no blanket pause of every session.
    return invoke("pc-pause", 3)


def pause_phone(ui, *, from_signal=False):
    if not PHONE.is_file():
        return True
    ui("Checking iPhone playback...")
    # Radio binding changes only after this process has closed its GATT handles.
    # A sound detected on the mix alone might just be a notification.
    ok = invoke("phone-auto" if from_signal else "phone-pause", 10)
    if not ok:
        return False
    return True


def wait_for_pc(listener, ui, reason, *, paused=False):
    """Allow exactly one restart on a fresh paused-to-playing Windows edge."""
    watch = None
    try:
        if PHONE.is_file() and listener.phone.is_set():
            try:
                watch = subprocess.Popen([PLAYER, "pc-wait"], stdin=subprocess.DEVNULL,
                                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                         creationflags=subprocess.CREATE_NO_WINDOW)
                ui("Released · Press Play on PC or Resume" if paused else
                   reason or "Released · Press Play on PC or Resume")
                # BTHUSB restoration can take seconds. A user can press Play
                # between our confirmed Pause and the new watcher's baseline.
                # Start watching first, then sample this gap. Never interpret
                # continuing, unpaused media as a new request.
                if paused and not listener.done.is_set() and invoke(
                        "pc-check", 2, expected="Windows media session Playing"):
                    if listener.phone.is_set() and not listener.done.is_set():
                        print("PC playback restarted during radio restoration.", flush=True)
                        listener.phone.clear()
                        return True
            except OSError:
                ui(reason or "Released · Resume when ready")
        elif reason:
            ui(reason)
        while listener.phone.is_set() and not listener.done.wait(.05):
            if listener.guard is not None and listener.guard.poll() is not None:
                raise RuntimeError("Speaker output changed.")
            code = watch.poll() if watch is not None else None
            if code is not None:
                if code == 0:
                    print("Fresh PC playback request. Trying once.", flush=True)
                    listener.phone.clear()
                    return True
                ui("Media controls unavailable · Use Resume")
                watch = None
        return False
    finally:
        if watch is not None:
            if watch.poll() is None:
                watch.terminate()
            watch.wait(timeout=2)
