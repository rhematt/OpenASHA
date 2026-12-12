"""Live 48 kHz stereo WASAPI to independent 16 kHz ASHA channels."""
# SPDX-License-Identifier: MIT
from array import array
import asyncio
from contextlib import suppress
from pathlib import Path
import math
import subprocess
import time

import av

from asha_coc import mono_start_value
from exclusive_stream import send_all
from live_pair import connected

CAPTURE = Path(__file__).resolve().parents[1] / "build/live-audio.exe"
BLOCK = 960 * 4  # 20 ms, interleaved stereo PCM16
SILENCE = bytes(BLOCK)
QUIET_PEAK = 500
NORMAL_LEVEL = 30
QUIET_TOP = 35


def volume_curve(level):
    """Return the PCM peak bound and signed ASHA attenuation in 0.375 dB steps."""
    if type(level) is not int or not 0 <= level <= 100:
        raise ValueError("Invalid hearing aid volume")
    if level == 0:
        return 0, -128
    if level <= NORMAL_LEVEL:
        return 10 * level, -32  # preserve the original quiet start
    if level <= QUIET_TOP:
        return 300 + 40 * (level - NORMAL_LEVEL), -32
    # Logarithmic rise to unity. 100% leaves every signed 16-bit PCM
    # sample untouched and requests zero additional ASHA attenuation.
    fraction = (level - QUIET_TOP) / (100 - QUIET_TOP)
    return round(QUIET_PEAK * (32768 / QUIET_PEAK) ** fraction), -32 + round(32 * fraction)


class StreamingVolume:
    """Only update ASHA streaming gain, never the fitted hearing program."""
    def __init__(self, initial):
        self.level = min(initial, QUIET_TOP)
        self.setting = -32  # Start always requests the known quiet attenuation.
        self.next_step = 0

    async def apply(self, request, frame, ears):
        volume_curve(request)
        if request <= self.level:
            self.level = request
        elif frame >= self.next_step:
            self.level += 1
            self.next_step = frame + (10 if self.level >= 70 else 5)  # slow near the top
        _, setting = volume_curve(self.level)
        if setting != self.setting:
            data = bytes([setting & 255])
            # ASHA Volume is a signed int8 Write Command without a response.
            for ear in ears:
                if ear is not None:
                    ear.check_link()
                    await ear.profile.volume_characteristic.write_value(data, with_response=False)
            print(f"ASHA streaming volume={setting}, slider={self.level}.", flush=True)
            self.setting = setting
        return self.level


class LiveEncoder:
    def __init__(self):
        self.resampler = av.AudioResampler(format="s16p", layout="stereo", rate=16000)
        self.fifo = av.AudioFifo()
        self.codecs = []
        for _ in range(2):
            codec = av.CodecContext.create("g722", "w")
            codec.sample_rate = 16000
            codec.layout = "mono"
            codec.format = "s16"
            codec.bit_rate = 64000
            codec.open()
            self.codecs.append(codec)
        self.sequence = 0
        self.gain = 0.
        self.output_peak = 0
        self.feed(bytes(96 * 4), 96)  # prime the filter with 2 ms, not a full packet

    def feed(self, pcm, count=960):
        if len(pcm) != count * 4:
            raise ValueError("Invalid Windows PCM block")
        frame = av.AudioFrame("s16", "stereo", count)
        frame.sample_rate = 48000
        frame.planes[0].update(pcm)
        for converted in self.resampler.resample(frame):
            self.fifo.write(converted)

    def encode(self, pcm, volume, *, downmix=False):
        bound, _ = volume_curve(volume)
        self.feed(pcm)
        stereo = self.fifo.read(320)
        if stereo is None:
            raise ValueError("Incomplete resampled frame")
        planes = [array("h", bytes(p)[:640]) for p in stereo.planes]
        if downmix:
            mixed = array("h", ((l + r) // 2 for l, r in zip(*planes)))
            planes = [mixed, mixed[:]]
        peak = max(max(map(abs, samples)) for samples in planes)
        # Stereo-linked peak control. Quiet signals pass without the extra
        # 36 dB attenuation that is appropriate only for a full-scale sine.
        target = min(1., bound / max(QUIET_PEAK, peak))
        if self.gain and target > self.gain and volume != 100:
            target = min(target, self.gain * 1.08)
        self.output_peak = 0
        self.meters = []
        result = []
        for index, codec in enumerate(self.codecs):
            samples = planes[index]
            if volume < 100:
                for n, sample in enumerate(samples):
                    gain = min(target, self.gain + (target-self.gain) * ((n+1)/320))
                    samples[n] = round(sample * gain)
            channel_peak = max(map(abs, samples))
            self.meters.append(channel_peak)
            self.output_peak = max(self.output_peak, channel_peak)
            mono = av.AudioFrame("s16", "mono", 320)
            mono.sample_rate = 16000
            mono.planes[0].update(samples.tobytes())
            payload = b"".join(bytes(p) for p in codec.encode(mono))
            if len(payload) != 160:
                raise RuntimeError("Incorrect live G.722 packet length")
            result.append(bytes([self.sequence]) + payload)
        self.gain = target
        self.sequence = (self.sequence + 1) & 255
        return result


class WindowsMix:
    """Keep at most three 20 ms capture blocks, including during ASHA startup."""
    def __init__(self, command=None):
        self.command = command or (str(CAPTURE), "--pipe")
        self.queue = asyncio.Queue(3)
        self.limit = 3
        self.drops = 0
        self.underruns = 0

    def push(self, block):
        while self.queue.qsize() >= self.limit:
            self.queue.get_nowait()
            self.drops += 1
        self.queue.put_nowait(block)

    async def wait_for_signal(self, pair):
        while True:
            if pair is not None:
                pair.poll()
            if self.reader.done():
                self.reader.result()
                raise RuntimeError("Windows audio ended")
            if not self.queue.empty():
                # The real-time queue is capped. Don't use old audio as a trigger.
                block = self.queue.get_nowait()
                if max(map(abs, array("h", block))) >= 8:
                    if self.queue.empty():
                        self.queue.put_nowait(block)
                    return
            else:
                await asyncio.sleep(0.01)

    async def read(self):
        while True:
            self.push(await self.child.stdout.readexactly(BLOCK))

    def next_block(self):
        if self.reader.done():
            self.reader.result()
            raise RuntimeError("Windows audio stopped")
        if self.queue.empty():
            self.underruns += 1
            return SILENCE
        return self.queue.get_nowait()

    async def __aenter__(self):
        self.child = await asyncio.create_subprocess_exec(
            *self.command, stdin=subprocess.DEVNULL,
            stdout=asyncio.subprocess.PIPE, limit=BLOCK*4, creationflags=subprocess.CREATE_NO_WINDOW)
        self.reader = asyncio.create_task(self.read())
        return self

    async def __aexit__(self, *_):
        self.reader.cancel()
        await asyncio.gather(self.reader, return_exceptions=True)
        if self.child.returncode is None:
            with suppress(ProcessLookupError):
                self.child.terminate()
        await self.child.communicate()


async def stream(pair, source, level, ready, *, pause_idle=False, meter=None):
    encoder = LiveEncoder()
    frames = slips = 0
    quiet = input_peak = output_peak = 0
    sent, missed, blocked = [0, 0], [0, 0], [0, 0]
    longest = 0
    ears = pair.poll()
    revision = pair.revision
    active = [ear for ear in ears if ear is not None]
    start = time.perf_counter()
    try:
        await send_all(active, mono_start_value(len(active) == 2, media=True))
        before = time.perf_counter()
        print(f"ASHA Start wait={(before-start)*1000:.0f} ms, "
              f"captured queue={source.queue.qsize()*20} ms.", flush=True)
        volume = StreamingVolume(level())
        ready(len(active))
        deadline = before
        while True:
            ears = pair.poll()
            if pair.revision != revision:
                # End the mono run before restarting both at sequence zero.
                return
            pcm = source.next_block()
            peak = max(map(abs, array("h", pcm)))
            quiet = quiet + 1 if peak < 8 else 0
            if pause_idle and quiet >= 400:
                print("Eight seconds of silence. Pausing ASHA.", flush=True)
                return
            applied = await volume.apply(level(), frames, ears)
            packets = encoder.encode(pcm, applied, downmix=None in ears)
            input_peak = max(input_peak, peak)
            output_peak = max(output_peak, encoder.output_peak)
            now = time.perf_counter()
            gap = (now - before) * 1000
            longest = max(longest, gap)
            if gap >= 40:
                print(f"Send gap at frame {frames}: {gap:.1f} ms.", flush=True)
            before = now
            for i, ear in enumerate(ears):
                if ear is None:
                    continue
                # Each SDU fits a single negotiated PDU. Bumble drains only
                # after the NEXT credit if this write uses the final credit.
                # Never queue two SDUs for it to concatenate or hold up the peer.
                if ear.channel.credits == 0:
                    blocked[i] += 1
                    missed[i] += 1
                    if blocked[i] == 1:
                        print(f"{ear.side} out of credits at frame {frames}.", flush=True)
                    if blocked[i] >= 12:
                        print(f"{ear.side} flow control stalled. Reopening.", flush=True)
                        ear.stalled = True
                    continue
                blocked[i] = 0
                ear.channel.write(packets[i])
                sent[i] += 1
            if meter and frames % 4 == 0:
                meter(*[max(0, min(100, round(100 + 20*math.log10(max(1, p)/32768) + volume.setting*0.375)))
                        if p and ear is not None else 0 for ear,p in zip(ears,encoder.meters)])
            frames += 1
            deadline += 0.02
            now = time.perf_counter()
            if now > deadline:
                # A scheduler stall must not trigger a burst of stale audio.
                deadline = now + 0.02
                slips += 1
            if frames in (20,100) or frames % 250 == 0:
                credits = [ear.channel.credits if ear else None for ear in ears]
                print(f"Live frames={frames}, sent L/R={sent}, missed={missed}, credits={credits}, "
                      f"queue={source.queue.qsize()*20} ms, source drops={source.drops}, "
                      f"empty blocks={source.underruns}, resets={slips}, max gap={longest:.1f} ms, "
                      f"input peak={input_peak}, send peak={output_peak}, level={applied}, ASHA={volume.setting}.", flush=True)
                input_peak = output_peak = longest = 0
            await asyncio.sleep(max(0, deadline - time.perf_counter()))
    finally:
        if meter:
            meter(0,0)
        print(f"Live audio ended after {time.perf_counter()-start:.2f} s. Sent L/R={sent}, "
              f"missed={missed}, resets={slips}, last input peak={input_peak}.", flush=True)
        with suppress(Exception):
            await send_all([ear for ear in active if connected(ear)], b"\x02")
