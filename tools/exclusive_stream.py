# SPDX-License-Identifier: MIT
import asyncio
from dataclasses import dataclass



@dataclass
class Ear:
    side: str
    conn: object
    channel: object
    profile: object
    render_delay: int
    pending: asyncio.Future | None = None

    disconnected: bool = False
    stalled: bool = False
    disconnect_reason: int | None = None
    disconnected_at: float | None = None

    def check_link(self):
        if (self.disconnected or self.stalled or not self.conn.is_encrypted or self.conn.parameters.connection_interval != 20
                or self.conn.data_length.max_tx_octets < 167
                or self.channel.state != self.channel.State.CONNECTED):
            raise ConnectionError(f"The encrypted 20 ms {self.side} channel changed")

    @property
    def status(self):
        return self.profile.audio_status_point_characteristic

    def notified(self, value):
        if self.pending is not None and not self.pending.done():
            self.pending.set_result(bytes(value))

    async def command(self, value):
        name = "Start" if value[0] == 1 else "Stop"
        if self.pending is not None:
            raise RuntimeError("Overlapping ASHA commands")
        self.pending = asyncio.get_running_loop().create_future()
        try:
            async with asyncio.timeout(3):
                await self.profile.audio_control_point_characteristic.write_value(value, with_response=True)
                result = await self.pending
                if result != b"\x00":
                    raise RuntimeError(f"{self.side} declined ASHA {name}, status {result.hex()}")
            print(f"{self.side.capitalize()} ASHA {name} acknowledged.", flush=True)
        except TimeoutError as exc:
            raise TimeoutError(f"{self.side} did not acknowledge ASHA {name}") from exc
        finally:
            self.pending = None

    async def other_changed(self, state):
        # ASHA Status is a write command without an AudioStatusPoint response.
        async with asyncio.timeout(2):
            await self.profile.audio_control_point_characteristic.write_value(
                bytes((3, state)), with_response=False)


async def send_all(ears, value):
    # Always finish both transactions before issuing cleanup commands.
    results = await asyncio.gather(*(ear.command(value) for ear in ears), return_exceptions=True)
    for result in results:
        if isinstance(result, BaseException):
            raise result
