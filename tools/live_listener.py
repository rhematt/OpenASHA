"""Unprivileged Windows listener. All pairing keys and PCM remain in the user's process."""
# SPDX-License-Identifier: MIT
import asyncio
import ctypes as ct
from ctypes import wintypes as wt
from datetime import datetime
from contextlib import contextmanager, nullcontext, suppress, redirect_stdout, redirect_stderr
import subprocess
import sys
import threading
import time
import traceback

from aid_profiles import selected_pair, discover_or_add
from exclusive_playback import ROOT, hardware, ChannelBusy
from live_stream import CAPTURE, WindowsMix, stream
from live_pair import LivePair, PairReleased
import media_priority

LOG = ROOT / "build/exclusive/listener.log"
HELPER = ROOT / "build/exclusive-radio.exe"
BROKER = "OpenASHA.Radio"
SPEAKERS = ROOT / "build/speaker-level.exe"
METER = ROOT / "build/mix-status.exe"


@contextmanager
def hold_speakers():
    with subprocess.Popen([SPEAKERS, "--hold"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=sys.stderr, text=True, creationflags=subprocess.CREATE_NO_WINDOW) as child:
        line = child.stdout.readline().strip()
        if line not in ("MUTED 0", "MUTED 1"):
            raise RuntimeError(line or "Unable to confirm speaker mute. Playback cancelled.")
        print(f"Speaker mute verified. Previously muted={line[-1]}.", flush=True)
        try:
            yield child
        finally:
            child.stdin.close()
            result = child.wait(timeout=5)
            if result not in (0, 5):
                raise RuntimeError("Check speaker mute in Windows Sound.")
            print(f"Speaker guard ended, code {result}.", flush=True)

class State(ct.Structure):
    _fields_ = [(key, wt.DWORD) for key in ("kind", "state", "controls", "error", "specific", "point", "wait")]

def api(name, *args, result=wt.BOOL):
    fn = getattr(ct.WinDLL("advapi32", use_last_error=True), name)
    fn.restype, fn.argtypes = result, list(args)
    return fn

open_scm = api("OpenSCManagerW", wt.LPCWSTR, wt.LPCWSTR, wt.DWORD, result=wt.HANDLE)
open_service = api("OpenServiceW", wt.HANDLE, wt.LPCWSTR, wt.DWORD, result=wt.HANDLE)
start_service = api("StartServiceW", wt.HANDLE, wt.DWORD, ct.c_void_p)
control_service = api("ControlService", wt.HANDLE, wt.DWORD, ct.POINTER(State))
query_service = api("QueryServiceStatus", wt.HANDLE, ct.POINTER(State))
close_handle = api("CloseServiceHandle", wt.HANDLE)

def require(ok):
    if not ok:
        raise ct.WinError(ct.get_last_error())
    return ok

def ui(text):
    print(datetime.now().isoformat(timespec="milliseconds"), text, flush=True)
    with suppress(OSError):
        print("UI " + text, file=sys.__stdout__, flush=True)

def probe(*args):
    return subprocess.run(args, check=True, timeout=15, stdout=sys.stdout, stderr=sys.stderr,
                          creationflags=subprocess.CREATE_NO_WINDOW)

class Radio:
    def __init__(self):
        scm = require(open_scm(None, None, 1))
        try:
            # QUERY_STATUS | START | STOP | USER_DEFINED_CONTROL, no service config access
            self.handle = open_service(scm, BROKER, 0x134)
            if not self.handle and ct.get_last_error() == 1060:
                raise RuntimeError("Run Set up hearing aids.cmd once, then reconnect.")
            require(self.handle)
        finally:
            close_handle(scm)
        self.owned = False

    def query(self):
        state = State()
        require(query_service(self.handle, ct.byref(state)))
        return state

    def control(self, code):
        require(control_service(self.handle, code, ct.byref(State())))

    def start(self):
        if self.query().state != 1:
            raise RuntimeError("A Bluetooth switch is already active. Wait for it to finish.")
        require(start_service(self.handle, 0, None))
        self.owned = True
        end = time.monotonic() + 40
        while time.monotonic() < end:
            s = self.query()
            if s.state == 4:
                self.control(128)
                probe(HELPER, "exclusive")
                return
            if s.state == 1:
                if s.error == 4319:
                    raise RuntimeError("Bluetooth busy (4319)")
                raise RuntimeError(f"Radio switch stopped, Windows error {s.error}.")
            time.sleep(0.05)
        raise TimeoutError("The Bluetooth switch timed out.")

    def close(self):
        try:
            if not self.owned:
                return
            end = time.monotonic() + 50
            requested = False
            while time.monotonic() < end:
                state = self.query().state
                if state == 1:
                    probe(HELPER, "original")
                    ui("Windows Bluetooth restored.")
                    return
                if state == 4 and not requested:
                    self.control(1)
                    requested = True
                time.sleep(0.05)
            raise TimeoutError("Bluetooth restoration timed out")
        except Exception as exc:
            raise RuntimeError("Check Settings → Restore Bluetooth before connecting.") from exc
        finally:
            close_handle(self.handle)

class AudioLoop(asyncio.ProactorEventLoop):
    """Keep asyncio timers and packet deadlines on the same Windows clock."""
    def __init__(self):
        super().__init__()
        # CPython 3.11's default Windows clock has a 15.625 ms tick. asyncio
        # also allows timers to fire one whole tick early when servicing I/O.
        self._clock_resolution = time.get_clock_info("perf_counter").resolution

    def time(self):
        return time.perf_counter()


@contextmanager
def audio_clock():
    # MMCSS applies only to this worker thread during playback. No registry
    # changes, realtime process class, or permanent power policy changes.
    timer, avrt = ct.WinDLL("winmm"), ct.WinDLL("avrt")
    register = avrt.AvSetMmThreadCharacteristicsW
    register.argtypes, register.restype = [wt.LPCWSTR, ct.POINTER(wt.DWORD)], wt.HANDLE
    revert = avrt.AvRevertMmThreadCharacteristics
    revert.argtypes, revert.restype = [wt.HANDLE], wt.BOOL
    handle = register("Audio", ct.byref(wt.DWORD()))
    fine = timer.timeBeginPeriod(1) == 0
    try:
        print(f"Audio scheduling={bool(handle)}, 1 ms timer={fine}.", flush=True)
        yield
    finally:
        if fine:
            timer.timeEndPeriod(1)
        if handle:
            revert(handle)


def show_meter(left, right):
    with suppress(OSError):
        print(f"UI METER {left} {right}", file=sys.__stdout__, flush=True)


class Listener:
    def __init__(self, profile="default", action="play", startup=False):
        self.profile = profile
        self.action = action
        self.startup = startup and action in ("play", "auto")
        self.phone = threading.Event()
        self.idle = False
        self.level = 0
        self.extended = False
        self.done = threading.Event()
        self.started = False
        self.was_playing = False
        self.requested_at = None

    def commands(self):
        try:
            for command in sys.stdin:
                if command.strip() == "phone":
                    self.phone.set()
                    continue
                if command.strip() == "resume":
                    self.phone.clear()
                    continue
                level = int(command.strip())
                if not 0 <= level <= 100:
                    break
                # A mixer can retain 100% across connections. Do not reinterpret
                # an old setting as a request for louder sound.
                if level <= 30:
                    if not self.extended and self.started:
                        ui("Volume ready. Raise the app slider gradually.")
                    self.extended = True
                self.level = level if self.extended else 30
        finally:
            print("Listener control closed. Releasing the radio.", flush=True)
            self.level = 0
            self.done.set()

    async def playback(self, left, right, rejoin):
        if self.done.is_set():
            return
        def report(side, value):
            ui(f"BATTERY {side} {value}")
        pair = LivePair(left, right, rejoin, ui, report)
        try:
            await pair.open()
            await self.listen(pair)
        finally:
            await pair.close()

    async def listen(self, pair):
        async with WindowsMix() as mix:
            def ready(count):
                self.started = True
                self.was_playing = True
                if self.requested_at is not None:
                    print(f"PC request to ASHA Start acknowledged: {(time.perf_counter()-self.requested_at)*1000:.0f} ms, ears={count}.", flush=True)
                    self.requested_at = None
                if not self.extended:
                    ui("Starting at 30%. Move the app slider to 30% before raising the volume.")
                elif count == 2:
                    ui("Streaming to both aids. Built-in speakers muted.")
                else:
                    ui("Streaming to one aid. Reconnecting the other.")
            while not self.done.is_set():
                self.idle = True
                self.was_playing = False
                if None not in pair.poll():
                    ui("Both aids ready. Speakers muted. Waiting for app audio.")
                waiter = asyncio.create_task(mix.wait_for_signal(pair))
                try:
                    done, _ = await asyncio.wait([waiter], timeout=8)
                    if not done:
                        if None not in pair.poll():
                            ui("No Windows audio yet. Play media and check the player volume.")
                        # Read-only per-session meters, no recorded samples. Do
                        # this once per idle period and never block streaming.
                        if METER.is_file():
                            task = asyncio.create_task(self.check_mix(waiter))
                            task.add_done_callback(lambda t: None if t.cancelled() else t.exception())
                    await waiter
                finally:
                    if not waiter.done():
                        waiter.cancel()
                        await asyncio.gather(waiter, return_exceptions=True)
                self.idle = False
                with audio_clock():
                    await stream(pair, mix, lambda: self.level, ready, pause_idle=True, meter=show_meter)

    async def check_mix(self, waiter):
        with suppress(OSError, subprocess.SubprocessError):
            result = await asyncio.to_thread(subprocess.run, [METER], timeout=5,
                                             capture_output=True, text=True,
                                             creationflags=subprocess.CREATE_NO_WINDOW)
            print(result.stdout, end="", flush=True)
            if waiter.done() or self.done.is_set():
                return
            for line in result.stdout.splitlines():
                if "active=1" in line and " mute=1 peak=" in line:
                    if float(line.split("peak=")[1]) > 0.0001:
                        ui("Player muted. Unmute it under Apps in Volume mixer. Leave Speakers muted.")
                        return

    async def connect(self):
        if self.action in ("scan", "enroll"):
            await discover_or_add(self.profile if self.action == "enroll" else None, ui)
            return
        consecutive = 0
        fast = True
        while not self.done.is_set():
            self.started = False
            try:
                await hardware(self.pair, self.playback, fast=fast)
                return
            except (ConnectionError, TimeoutError) as exc:
                fast = False
                if self.idle and "Both hearing aid links closed" in str(exc):
                    raise PairReleased("Both idle links closed.") from exc
                print(f"Reconnection requested: {exc}", flush=True)
                consecutive = 1 if self.started else consecutive + 1
                if consecutive > 2 or self.done.is_set():
                    raise
                for side in ("left", "right"):
                    ui(f"BATTERY {side} offline")
                ui("Connection lost. Reconnecting both saved aids...")
                await asyncio.sleep(1)

    async def session(self, radio):
        worker = asyncio.create_task(self.connect())
        next_pulse = 0
        try:
            while not self.done.is_set() and not self.phone.is_set():
                if self.guard is not None and self.guard.poll() is not None:
                    raise RuntimeError("Unable to keep the built-in speakers muted. Check the default output.")
                if time.monotonic() >= next_pulse:
                    radio.control(128)
                    next_pulse = time.monotonic() + 3
                if worker.done():
                    await worker
                    return
                await asyncio.sleep(0.08)
        finally:
            if not worker.done():
                worker.cancel()
            with suppress(asyncio.CancelledError):
                await worker

    async def wait_for_media(self):
        ui("Waiting for Windows audio...")
        async with WindowsMix() as mix:
            wait = asyncio.create_task(mix.wait_for_signal(None))
            try:
                while not wait.done() and not self.done.is_set() and not self.phone.is_set():
                    if self.guard is not None and self.guard.poll() is not None:
                        raise RuntimeError("Speaker output changed.")
                    await asyncio.sleep(.1)
                if wait.done():
                    await wait
            finally:
                wait.cancel()
                await asyncio.gather(wait, return_exceptions=True)

    def preflight(self, setup):
        # At sign-in the endpoints can appear after the dashboard. Retry only
        # read-only probes, never a handoff or a radio switch.
        deadline = time.monotonic() + (20 if self.startup else 0)
        checks = [(HELPER, "original", "Bluetooth", "Check Settings → Restore Bluetooth before connecting.")]
        if not setup:
            checks.insert(0, (CAPTURE, "--probe", "audio", "Windows audio unavailable. Select Connect to retry."))
        for program, option, label, message in checks:
            while not self.done.is_set():
                try:
                    probe(program, option)
                    break
                except subprocess.CalledProcessError as exc:
                    if time.monotonic() >= deadline:
                        raise RuntimeError(message) from exc
                    ui(f"Waiting for Windows {label}…")
                    self.done.wait(1)
            if self.done.is_set():
                return False
        return True

    def run(self):
        threading.Thread(target=self.commands, daemon=True).start()
        setup = self.action in ("scan", "enroll")
        if not setup:
            self.pair = selected_pair(self.profile)
        if not self.preflight(setup):
            return
        with (nullcontext(None) if setup else hold_speakers()) as self.guard:
            if self.action == "auto":
                with asyncio.Runner(loop_factory=AudioLoop) as runner:
                    runner.run(self.wait_for_media())
            release_reason = None
            paused = False
            from_signal = self.action == "auto"
            while not self.done.is_set():
                if self.phone.is_set():
                    ui("PHONE PC links released")
                    for side in ("left", "right"):
                        ui(f"BATTERY {side} offline")
                    from_signal = media_priority.wait_for_pc(self, ui, release_reason, paused=paused)
                    paused = False
                    release_reason = None
                    if self.done.is_set():
                        break
                self.requested_at = time.perf_counter()
                if not setup and not media_priority.pause_phone(ui, from_signal=from_signal):
                    # Keep ownership with the phone on an ambiguous response.
                    release_reason = "iPhone pause unconfirmed · Check phone, then Resume"
                    self.phone.set()
                    continue
                if self.done.is_set():
                    break
                if self.guard is not None and self.guard.poll() is not None:
                    raise RuntimeError("Speaker output changed.")
                self.was_playing = False
                self.idle = False
                radio = Radio()
                try:
                    ui("Starting Bluetooth...")
                    switch_at = time.perf_counter()
                    radio.start()
                    print(f"Windows radio switch: {(time.perf_counter()-switch_at)*1000:.0f} ms.", flush=True)
                    if not self.done.is_set():
                        ui("Looking for hearing aids...")
                        with asyncio.Runner(loop_factory=AudioLoop) as runner:
                            runner.run(self.session(radio))
                except (ChannelBusy, PairReleased) as exc:
                    if setup:
                        raise
                    print(f"Channel unavailable: {exc}", flush=True)
                    release_reason = ("Aids busy · Pause other audio before Resume"
                                      if isinstance(exc, ChannelBusy) else
                                      "Both aids disconnected · Resume when ready")
                    self.phone.set()
                finally:
                    try:
                        if self.phone.is_set() and self.was_playing and not self.done.is_set():
                            paused = media_priority.pause_windows()
                            if not paused:
                                release_reason = "Released · Pause PC media manually"
                    finally:
                        radio.close()
                if setup or not self.phone.is_set():
                    break

if __name__ == "__main__":
    if LOG.exists():
        with suppress(OSError):
            LOG.replace(LOG.with_suffix(".previous.log"))
    with LOG.open("w", encoding="utf-8", buffering=1) as log, redirect_stdout(log), redirect_stderr(log):
        try:
            import argparse
            parser = argparse.ArgumentParser()
            parser.add_argument("--profile", default="default")
            parser.add_argument("--action", choices=("play","auto","scan","enroll"), default="play")
            parser.add_argument("--startup", action="store_true")
            options = parser.parse_args()
            Listener(options.profile, options.action, options.startup).run()
        except Exception as exc:
            traceback.print_exc()
            ui(f"ERROR {str(exc) or type(exc).__name__}")
            sys.exit(1)
