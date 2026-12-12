# SPDX-License-Identifier: MIT
"""Build the ASHA Start command for bilateral streaming."""

def mono_start_value(other_ear_connected, *, media=False):
    if not isinstance(other_ear_connected, bool):
        raise ValueError("Supply the observed connection state of the other ear")
    # G.722/16 kHz, media (3) or unknown (0), -12 dB streaming gain.
    return bytes((1, 1, 3 if media else 0, 224, int(other_ear_connected)))
