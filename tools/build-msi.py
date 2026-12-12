# SPDX-License-Identifier: MIT
"""Build the per-user x64 MSI from the allowlisted OpenASHA release archive."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
import sys
from tempfile import TemporaryDirectory
import uuid
import warnings
from zipfile import ZipFile

# The build uses the Windows Installer binding included with CPython 3.11.
with warnings.catch_warnings():
    warnings.simplefilter("ignore", DeprecationWarning)
    import msilib
    from msilib import schema

from installer_ui import SEQUENCE, add_wizard


PRODUCT = "OpenASHA"
UPGRADE_CODE = uuid.UUID("56186bc4-d26e-49fd-8f55-6c0719ce830f")
ROOT = Path(__file__).resolve().parents[1]
RELEASE = ROOT / "build" / "release"
REGISTRY_KEY = r"Software\OpenASHA\Installer"
INSTALLER_FILES = frozenset((
    "OpenASHA.exe",
    "Prepare OpenASHA.cmd",
    "Set up hearing aids.cmd",
    "Remove hearing aid helper.cmd",
    "Restore Bluetooth.cmd",
    "README.md", "LICENSE", "THIRD_PARTY_NOTICES.md",
    "CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md",
    "assets/Material-Symbols-LICENSE.txt", "assets/NOTICE.md", "assets/hearing-aid.svg",
    "docs/architecture.md", "docs/build.md", "docs/compatibility.md",
    "docs/setup.md", "docs/troubleshooting.md", "docs/quick-controls.png",
    "build/RegisterListener.exe", "build/MediaPriority.exe",
    "build/exclusive-radio.exe", "build/radio-service.exe",
    "build/speaker-level.exe", "build/mix-status.exe", "build/live-audio.exe",
    "tools/requirements-win-x64.txt",
    "tools/aid_profiles.py", "tools/asha_coc.py", "tools/exclusive_bond.py",
    "tools/exclusive_playback.py", "tools/exclusive_stream.py", "tools/exclusive_usb.py",
    "tools/live_listener.py", "tools/live_pair.py", "tools/live_stream.py",
    "tools/media_priority.py",
))

# The execute sequence uses only standard Windows Installer actions. All
# package writes stay in the installation folder, shortcuts, and HKCU.
INITIALIZE = (
    ("FindRelatedProducts", "NOT Installed", 25),
    ("AppSearch", None, 50),
    ("LaunchConditions", None, 100),
    ("CostInitialize", None, 800),
    ("FileCost", None, 900),
    ("CostFinalize", None, 1000),
)
EXECUTE = INITIALIZE + (
    ("InstallValidate", None, 1400),
    ("InstallInitialize", None, 1500),
    ("RemoveExistingProducts", "OPENASHA_OLDER", 1510),
    ("ProcessComponents", None, 1600),
    ("UnpublishFeatures", None, 1800),
    ("RemoveRegistryValues", None, 2600),
    ("RemoveShortcuts", None, 3200),
    ("RemoveFiles", None, 3500),
    ("RemoveFolders", None, 3600),
    ("InstallFiles", None, 4000),
    ("CreateShortcuts", None, 4500),
    ("WriteRegistryValues", None, 5000),
    ("RegisterUser", None, 6000),
    ("RegisterProduct", None, 6100),
    ("PublishFeatures", None, 6300),
    ("PublishProduct", None, 6400),
    ("InstallFinalize", None, 6600),
)


def msi_guid(value: uuid.UUID) -> str:
    return "{" + str(value).upper() + "}"


def stable_id(label: str) -> str:
    return msi_guid(uuid.uuid5(UPGRADE_CODE, label))


def verify_version(version: str) -> str:
    if not re.fullmatch(r"[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}", version):
        raise argparse.ArgumentTypeError("Version must have the form major.minor.build.")
    major, minor, build = map(int, version.split("."))
    if major > 255 or minor > 255 or build > 65535:
        raise argparse.ArgumentTypeError("Version exceeds Windows Installer's field sizes.")
    return f"{major}.{minor}.{build}"


def archive_payload(archive: ZipFile, staging: Path) -> dict[str, Path]:
    paths = {}
    for entry in archive.infolist():
        path = PurePosixPath(entry.filename)
        if not path.parts or path.parts[0] != PRODUCT:
            raise ValueError(f"Unexpected release archive path {entry.filename!r}.")
        name = PurePosixPath(*path.parts[1:]).as_posix()
        if entry.is_dir():
            if name not in {".", "assets", "build", "docs", "tools"}:
                raise ValueError(f"Unexpected release archive directory {entry.filename!r}.")
            continue
        if name not in INSTALLER_FILES or entry.filename != f"{PRODUCT}/{name}" or name in paths:
            raise ValueError(f"Unexpected or duplicate release file {entry.filename!r}.")
        if not 0 < entry.file_size <= 8 * 1024 * 1024:
            raise ValueError(f"Unexpected release file size for {name}.")
        target = staging / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(archive.read(entry))
        paths[name] = target
    missing = INSTALLER_FILES.difference(paths)
    if missing:
        raise ValueError("Release archive is missing: " + ", ".join(sorted(missing)))
    return paths


def add_directories(db) -> dict[str, str]:
    directories = {
        ".": "AppDirectory",
        "assets": "AssetsDirectory",
        "build": "RuntimeDirectory",
        "docs": "DocsDirectory",
        "tools": "ToolsDirectory",
    }
    rows = [
        ("TARGETDIR", None, "SourceDir"),
        ("LocalAppDataFolder", "TARGETDIR", "."),
        ("LocalPrograms", "LocalAppDataFolder", "Programs"),
        ("AppDirectory", "LocalPrograms", "OpenASHA"),
        ("ProgramMenuFolder", "TARGETDIR", "."),
        ("OpenASHAMenu", "ProgramMenuFolder", "OpenASHA"),
        ("StartupFolder", "TARGETDIR", "."),
    ]
    rows.extend((key, "AppDirectory", name) for name, key in directories.items() if name != ".")
    msilib.add_data(db, "Directory", rows)
    return directories


def registry_component(db, key: str, directory: str, *, feature: str = "Application") -> str:
    marker = f"Registry_{key}"
    msilib.add_data(db, "Component", [
        (key, stable_id(key), directory, 4 | 256, None, marker),
    ])
    msilib.add_data(db, "Registry", [
        (marker, 1, REGISTRY_KEY, key, "#1", key),
    ])
    msilib.add_data(db, "FeatureComponents", [(feature, key)])
    return key


def id_for(path: str) -> str:
    # Install identifiers depend on the path, so reordering ZIP members never
    # changes the component metadata.
    return "F_" + hashlib.sha256(path.encode("ascii")).hexdigest()[:24]


def add_payload(db, paths: dict[str, Path], staging: Path, directories: dict[str, str]) -> None:
    components = {
        directory: registry_component(db, f"Component_{directory}", directory)
        for parent, directory in directories.items()
        if any(PurePosixPath(file).parent.as_posix() == parent for file in paths)
    }
    rows = []
    cabinet_files = []
    for index, (name, path) in enumerate(sorted(paths.items()), 1):
        relative = PurePosixPath(name)
        key = id_for(name)
        component = components[directories[relative.parent.as_posix()]]
        # Provide a stable unique short filename in directories when necessary.
        short = "F" + key[2:9].upper()
        suffix = relative.suffix[1:].upper()[:3]
        if suffix:
            short += "." + suffix
        rows.append((key, component, f"{short}|{relative.name}",
                     path.stat().st_size, None, None, 16384, index))
        cabinet_files.append((str(path), key))
    msilib.add_data(db, "File", rows)
    cab = staging / "openasha.cab"
    msilib.FCICreate(str(cab), cabinet_files)
    msilib.add_stream(db, "openasha.cab", str(cab))
    msilib.add_data(db, "Media", [(1, len(rows), None, "#openasha.cab", None, None)])


def add_shortcuts(db) -> None:
    menu = registry_component(db, "MenuShortcuts", "OpenASHAMenu")
    startup = registry_component(db, "StartupShortcut", "StartupFolder", feature="AtSignIn")
    icon = PRODUCT + ".ico"
    msilib.add_data(db, "Icon", [(icon, msilib.Binary(str(ROOT / "assets" / icon)))])
    links = (
        ("OpenApp", "OpenASHAMenu", PRODUCT, menu, "OpenASHA.exe",
         None, "Open the OpenASHA dashboard."),
        ("SetUpAids", "OpenASHAMenu", "Setup|Set up hearing aids", menu, "OpenASHA.exe",
         "--setup", "Set up hearing aids in OpenASHA."),
        ("RestoreBluetooth", "OpenASHAMenu", "Restore|Restore Bluetooth", menu, "Restore Bluetooth.cmd",
         None, "Restore the original Windows Bluetooth driver."),
        ("OpenAtSignIn", "StartupFolder", PRODUCT, startup, "OpenASHA.exe",
         "--tray", "Start OpenASHA in the notification area."),
    )
    rows = [
        (key, directory, name, component, f"[#{id_for(target)}]", args,
         help_text, None, icon, 0, 1, "AppDirectory")
        for key, directory, name, component, target, args, help_text in links
    ]
    msilib.add_data(db, "Shortcut", rows)
    msilib.add_data(db, "RemoveFile", [
        ("RemoveEmptyOpenASHAMenu", menu, None, "OpenASHAMenu", 2),
    ])


def create_database(msi: Path, version: str, digest: str, paths: dict[str, Path], staging: Path):
    db = msilib.init_database(str(msi), schema, PRODUCT, stable_id(f"product-{version}"),
                              version, "OpenASHA contributors")
    summary = db.GetSummaryInformation(20)
    summary.SetProperty(msilib.PID_TEMPLATE, "x64;1033")
    summary.SetProperty(msilib.PID_PAGECOUNT, 500)
    summary.SetProperty(msilib.PID_WORDCOUNT, 2 | 8)  # Compressed and per-user without elevation.
    summary.SetProperty(msilib.PID_REVNUMBER, stable_id(f"package-{version}-{digest}"))
    summary.Persist()
    msilib.add_data(db, "Property", [
        ("UpgradeCode", msi_guid(UPGRADE_CODE)),
        ("ARPPRODUCTICON", PRODUCT + ".ico"),
        ("ARPINSTALLLOCATION", "[AppDirectory]"),
        ("INSTALLLEVEL", "1"),
        ("SecureCustomProperties", "OPENASHA_OLDER;OPENASHA_NEWER;OPENASHA_OS_BUILD;OPENASHA_START_AT_SIGN_IN"),
    ])
    msilib.add_data(db, "Feature", [
        ("Application", None, PRODUCT, "Install the application for this Windows user.",
         1, 1, "AppDirectory", 0),
        ("AtSignIn", "Application", "Start at sign-in", "Launch in the notification area.",
         0, 1, None, 0),
    ])
    msilib.add_data(db, "Condition", [
        ("AtSignIn", 0, 'OPENASHA_START_AT_SIGN_IN <> "1" AND NOT Installed'),
    ])
    msilib.add_data(db, "Upgrade", [
        (msi_guid(UPGRADE_CODE), None, version, None, 0, None, "OPENASHA_OLDER"),
        (msi_guid(UPGRADE_CODE), version, None, None, 2 | 256, None, "OPENASHA_NEWER"),
    ])
    # Windows Installer may report the Windows 8.1 compatibility build in
    # WindowsBuild on a newer OS. Query the native OS build directly instead.
    msilib.add_data(db, "AppSearch", [("OPENASHA_OS_BUILD", "WindowsBuildNumber")])
    msilib.add_data(db, "RegLocator", [
        ("WindowsBuildNumber", 2, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
         "CurrentBuildNumber", 2 | 16),
    ])
    msilib.add_data(db, "LaunchCondition", [
        ("NOT ALLUSERS", "OpenASHA installs for the current Windows user."),
        ("Installed OR (VersionNT64 AND OPENASHA_OS_BUILD >= 22000)",
         "OpenASHA requires Windows 11 x64."),
        ("Installed OR NOT OPENASHA_NEWER", "A newer version of OpenASHA is already installed."),
    ])
    msilib.add_data(db, "InstallUISequence", INITIALIZE + SEQUENCE)
    msilib.add_data(db, "InstallExecuteSequence", EXECUTE)
    msilib.add_data(db, "AdminExecuteSequence", (
        ("CostInitialize", None, 800), ("FileCost", None, 900), ("CostFinalize", None, 1000),
        ("InstallValidate", None, 1400), ("InstallInitialize", None, 1500),
        ("InstallAdminPackage", None, 3900), ("InstallFiles", None, 4000),
        ("InstallFinalize", None, 6600),
    ))
    directories = add_directories(db)
    add_payload(db, paths, staging, directories)
    add_shortcuts(db)
    add_wizard(db, staging=staging, icon=ROOT / "assets" / "OpenASHA.ico",
               license_text=paths["LICENSE"].read_text(encoding="ascii"),
               dashboard=id_for("OpenASHA.exe"))
    db.Commit()
    summary = None
    db = None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, default=RELEASE / "OpenASHA-Windows-x64.zip")
    parser.add_argument("--version", type=verify_version, default="0.1.1")
    args = parser.parse_args()
    if sys.version_info[:2] != (3, 11) or not msilib.AMD64:
        parser.error("Use 64-bit CPython 3.11 on Windows to build the MSI.")
    archive = args.archive.resolve(strict=True)
    output = archive.with_name("OpenASHA-Windows-x64.msi")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    with TemporaryDirectory(prefix="openasha-msi-", dir=output.parent) as temporary:
        staging = Path(temporary)
        with ZipFile(archive) as release:
            paths = archive_payload(release, staging)
        package = staging / output.name
        create_database(package, args.version, digest, paths, staging)
        package.replace(output)
    checksum = hashlib.sha256(output.read_bytes()).hexdigest()
    output.with_suffix(".msi.sha256").write_text(f"{checksum}  {output.name}\n", encoding="ascii")
    print(f"MSI: {output}")
    print(f"SHA-256: {checksum}")


if __name__ == "__main__":
    main()
