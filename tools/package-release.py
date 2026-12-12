# SPDX-License-Identifier: MIT
"""Create the Windows release ZIP from reviewed paths only."""

import hashlib
from pathlib import Path
import shutil
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RELEASE = ROOT / "build" / "release"
BUNDLE = RELEASE / "OpenASHA"

BINARIES = (
    "OpenASHA.exe",
    "build/exclusive-radio.exe",
    "build/radio-service.exe",
    "build/speaker-level.exe",
    "build/mix-status.exe",
    "build/live-audio.exe",
    "build/RegisterListener.exe",
    "build/MediaPriority.exe",
)
RUNTIME = (
    "Prepare OpenASHA.cmd",
    "Set up hearing aids.cmd",
    "Remove hearing aid helper.cmd",
    "Restore Bluetooth.cmd",
    "tools/requirements-win-x64.txt",
    "tools/aid_profiles.py",
    "tools/asha_coc.py",
    "tools/exclusive_bond.py",
    "tools/exclusive_playback.py",
    "tools/exclusive_stream.py",
    "tools/exclusive_usb.py",
    "tools/live_listener.py",
    "tools/live_pair.py",
    "tools/live_stream.py",
    "tools/media_priority.py",
)
DOCS = (
    "README.md",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "CHANGELOG.md",
    "docs/setup.md",
    "docs/quick-controls.png",
    "docs/troubleshooting.md",
    "docs/architecture.md",
    "docs/compatibility.md",
    "docs/build.md",
    "assets/NOTICE.md",
    "assets/Material-Symbols-LICENSE.txt",
    "assets/hearing-aid.svg",
)


def package():
    for relative in RUNTIME + DOCS:
        destination = BUNDLE / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / relative, destination)

    archive = RELEASE / "OpenASHA-Windows-x64.zip"
    temp = archive.with_suffix(".zip.tmp")
    try:
        with zipfile.ZipFile(temp, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as output:
            for relative in BINARIES + RUNTIME + DOCS:
                entry = zipfile.ZipInfo(f"OpenASHA/{relative}", (2000, 1, 1, 0, 0, 0))
                output.writestr(entry, (BUNDLE / relative).read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
        temp.replace(archive)
    finally:
        temp.unlink(missing_ok=True)
    with archive.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{digest}  {archive.name}\n", encoding="ascii")
    print(f"Release archive: {archive}")
    print(f"SHA-256: {digest}")


if __name__ == "__main__":
    package()
