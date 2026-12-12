# SPDX-License-Identifier: MIT
"""Build the native Windows Installer dialog and event tables."""
from __future__ import annotations

from pathlib import Path
import struct
import warnings

with warnings.catch_warnings():
    warnings.simplefilter("ignore", DeprecationWarning)
    import msilib


WIDTH = 394
HEIGHT = 278
VISIBLE = 1
ENABLED = 2
TAB_SKIP = 4
NO_PREFIX = 0x20000
STATIC = VISIBLE | ENABLED | TAB_SKIP
CONTROL = VISIBLE | ENABLED
MODAL = 3
MODELESS = 5
ERROR_DIALOG = MODAL | 0x10000

SEQUENCE = (
    ("WelcomeDlg", 'NOT Installed AND UILevel = 5', 1200),
    ("MaintenanceDlg", 'Installed AND NOT REMOVE AND NOT REINSTALL AND UILevel = 5', 1210),
    ("ProgressDlg", "UILevel = 5", 1280),
    ("ExecuteAction", None, 1300),
    ("FinishDlg", "UILevel = 5", -1),
    ("CancelledDlg", "UILevel = 5", -2),
    ("FailedDlg", "UILevel = 5", -3),
)


def banner(path: Path) -> None:
    """Write a short, self-contained 24-bit BMP for the header."""
    width, height = 394, 8
    pitch = ((width * 3 + 3) // 4) * 4
    row = bytearray()
    for x in range(width):
        start, end = (29, 76, 165), (12, 113, 136)
        colour = tuple(round(a + (b - a) * x / (width - 1)) for a, b in zip(start, end))
        row.extend(reversed(colour))
    row.extend(b"\0" * (pitch - len(row)))
    pixels = row * height
    header = struct.pack("<2sIHHI", b"BM", 54 + len(pixels), 0, 0, 54)
    dib = struct.pack("<IiiHHIIiiII", 40, width, height, 1, 24, 0,
                      len(pixels), 3780, 3780, 0, 0)
    path.write_bytes(header + dib + pixels)


def license_rtf(license_text: str) -> str:
    def escape(line: str) -> str:
        if not line.isascii():
            raise ValueError("The bundled license must use ASCII characters.")
        return line.replace("\\", "\\\\").replace("{", r"\{").replace("}", r"\}")

    lines = (escape(line) for line in license_text.splitlines())
    return (r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil Segoe UI;}}"
            r"\fs19 " + "\\par\r\n".join(lines) + "}")


class Dialogs:
    def __init__(self, db):
        self.db = db
        self.dialogs = []
        self.controls = []
        self.events = []
        self.conditions = []
        self.subscriptions = []

    def dialog(self, name, order, default, cancel, *, width=WIDTH, height=HEIGHT, flags=MODAL):
        self.dialogs.append((name, 50, 48, width, height, flags, "[ProductName] Setup",
                             order[0], default, cancel))
        return {
            first: following
            for first, following in zip(order, order[1:] + order[:1])
        }

    def control(self, dialog, name, kind, x, y, width, height, text=None, *,
                property_name=None, flags=STATIC, next_control=None):
        self.controls.append((dialog, name, kind, x, y, width, height, flags,
                              property_name, text, next_control, None))

    def event(self, dialog, control, event, argument, condition="1", order=1):
        self.events.append((dialog, control, event, argument, condition, order))

    def condition(self, dialog, control, action, condition):
        self.conditions.append((dialog, control, action, condition))

    def text(self, dialog, name, y, text, *, height=35, style="Body"):
        self.control(dialog, name, "Text", 21, y, WIDTH - 42, height,
                     "{\\" + style + "}" + text, flags=STATIC | NO_PREFIX)

    def page(self, name, title, stage, order, default, cancel="Cancel", *, flags=MODAL):
        buttons = self.dialog(name, order, default, cancel, flags=flags)
        self.control(name, "Top", "Bitmap", 0, 0, WIDTH, 5, "HeaderBand")
        self.control(name, "Logo", "Icon", 20, 17, 32, 32, "BrandIcon")
        self.control(name, "PageTitle", "Text", 64, 15, 306, 25,
                     "{\\Title}" + title, flags=STATIC | NO_PREFIX)
        self.control(name, "PageSubtitle", "Text", 65, 40, 305, 15,
                     "{\\Caption}" + stage, flags=STATIC | NO_PREFIX)
        self.control(name, "HeaderRule", "Line", 0, 61, WIDTH, 1)
        self.control(name, "FooterRule", "Line", 0, 238, WIDTH, 1)
        self.control(name, "Build", "Text", 21, 253, 170, 16,
                     "{\\Caption}OpenASHA [ProductVersion]", flags=STATIC | NO_PREFIX)
        return buttons

    def button(self, dialog, order, name, label, x, *, y=248, width=67):
        self.control(dialog, name, "PushButton", x, y, width, 20, label,
                     flags=CONTROL, next_control=order[name])

    def navigation(self, dialog, order, next_label, *, back=None):
        self.button(dialog, order, "Next", next_label, 229, width=75)
        self.button(dialog, order, "Cancel", "Cancel", 313)
        self.event(dialog, "Cancel", "SpawnDialog", "CancelDlg")
        if back:
            self.button(dialog, order, "Back", "< &Back", 153)
            self.event(dialog, "Back", "NewDialog", back)

    def check(self, dialog, order, name, text, property_name, y):
        self.control(dialog, name, "CheckBox", 21, y, WIDTH - 42, 20, text,
                     property_name=property_name, flags=CONTROL, next_control=order[name])

    def save(self):
        for name, rows in (
            ("Dialog", self.dialogs), ("Control", self.controls),
            ("ControlEvent", self.events), ("ControlCondition", self.conditions),
            ("EventMapping", self.subscriptions),
        ):
            msilib.add_data(self.db, name, rows)


def installation_pages(ui: Dialogs, license_text: str) -> None:
    page = "WelcomeDlg"
    order = ui.page(page, "Welcome to OpenASHA", "1 of 4  |  Welcome",
                    ("Next", "Cancel"), "Next")
    ui.text(page, "Intro", 83, "Stream Windows audio to compatible ASHA hearing aids.", style="Lead")
    ui.text(page, "Scope", 126,
            "Setup installs the application and its Start menu shortcuts for your Windows account.")
    ui.text(page, "Bluetooth", 163,
            "You can set up your hearing aids in OpenASHA after installation.")
    ui.navigation(page, order, "&Next >")
    ui.event(page, "Next", "NewDialog", "LicenseDlg")

    page = "LicenseDlg"
    order = ui.page(page, "Open source license", "2 of 4  |  License",
                    ("License", "Accept", "Back", "Next", "Cancel"), "Next")
    ui.control(page, "License", "ScrollableText", 21, 76, WIDTH - 42, 116,
               license_rtf(license_text), flags=CONTROL, next_control=order["License"])
    ui.check(page, order, "Accept", "I &accept the MIT License.", "OPENASHA_LICENSE", 204)
    ui.navigation(page, order, "&Next >", back="WelcomeDlg")
    ui.condition(page, "Next", "Enable", 'OPENASHA_LICENSE = "1"')
    ui.condition(page, "Next", "Disable", 'OPENASHA_LICENSE <> "1"')
    ui.event(page, "Next", "NewDialog", "OptionsDlg", 'OPENASHA_LICENSE = "1"')

    page = "OptionsDlg"
    order = ui.page(page, "Setup options", "3 of 4  |  Options",
                    ("SignIn", "Back", "Next", "Cancel"), "Next")
    ui.check(page, order, "SignIn", "&Start OpenASHA in the notification area at sign-in",
             "OPENASHA_START_AT_SIGN_IN", 84)
    ui.text(page, "StartupInfo", 122,
            "OpenASHA waits for you to connect your hearing aids. Use Windows Startup settings "
            "to change how the app launches in Xbox mode.", height=47)
    ui.text(page, "InstallFolder", 184, "Install folder", height=16, style="Lead")
    ui.text(page, "Folder", 204, "[AppDirectory]", height=31, style="Caption")
    ui.navigation(page, order, "&Next >", back="LicenseDlg")
    ui.event(page, "Next", "NewDialog", "ReadyDlg")

    page = "ReadyDlg"
    order = ui.page(page, "Ready to install", "4 of 4  |  Review",
                    ("Back", "Next", "Cancel"), "Next")
    ui.text(page, "Ready", 83, "Install OpenASHA for your Windows account.", style="Lead")
    ui.text(page, "Details", 127,
            "Your saved hearing-aid sets and optional Bluetooth helper will stay in place.")
    ui.text(page, "ReadyWithStartup", 176, "Start at sign-in is enabled.")
    ui.condition(page, "ReadyWithStartup", "Show", 'OPENASHA_START_AT_SIGN_IN = "1"')
    ui.condition(page, "ReadyWithStartup", "Hide", 'OPENASHA_START_AT_SIGN_IN <> "1"')
    ui.text(page, "ReadyWithoutStartup", 176, "Start at sign-in is off.")
    ui.condition(page, "ReadyWithoutStartup", "Show", 'OPENASHA_START_AT_SIGN_IN <> "1"')
    ui.condition(page, "ReadyWithoutStartup", "Hide", 'OPENASHA_START_AT_SIGN_IN = "1"')
    ui.navigation(page, order, "&Install", back="OptionsDlg")
    ui.event(page, "Next", "AddLocal", "AtSignIn", 'OPENASHA_START_AT_SIGN_IN = "1"', 1)
    ui.event(page, "Next", "Remove", "AtSignIn", 'OPENASHA_START_AT_SIGN_IN <> "1"', 2)
    # Carry an explicit value for unchecked into the execute sequence, where
    # Windows Installer evaluates the feature level again.
    ui.event(page, "Next", "[OPENASHA_START_AT_SIGN_IN]", "0",
             'OPENASHA_START_AT_SIGN_IN <> "1"', 3)
    ui.event(page, "Next", "EndDialog", "Return", 'OPENASHA_LICENSE = "1"', 4)


def maintenance_pages(ui: Dialogs) -> None:
    page = "MaintenanceDlg"
    order = ui.page(page, "Maintain OpenASHA", "Choose what to do",
                    ("Repair", "Remove", "Cancel"), "Repair")
    ui.button(page, order, "Repair", "&Repair...", 21, y=83, width=100)
    ui.text(page, "RepairInfo", 112,
            "Repair application files and installed shortcuts. Keep saved hearing-aid sets.")
    ui.button(page, order, "Remove", "Re&move...", 21, y=155, width=100)
    ui.text(page, "RemoveInfo", 185,
            "Remove the application and its shortcuts. Keep local pairing data and the Bluetooth helper.",
            height=43)
    ui.button(page, order, "Cancel", "Cancel", 313)
    ui.event(page, "Repair", "NewDialog", "RepairDlg")
    ui.event(page, "Remove", "NewDialog", "RemoveDlg")
    ui.event(page, "Cancel", "SpawnDialog", "CancelDlg")

    page = "RepairDlg"
    order = ui.page(page, "Ready to repair", "Maintenance  |  Repair",
                    ("Back", "Next", "Cancel"), "Next")
    ui.text(page, "Info", 85, "Restore the application files and shortcuts installed for this account.")
    ui.navigation(page, order, "&Repair", back="MaintenanceDlg")
    ui.event(page, "Next", "ReinstallMode", "amus", order=1)
    ui.event(page, "Next", "Reinstall", "ALL", order=2)
    ui.event(page, "Next", "EndDialog", "Return", order=3)

    page = "RemoveDlg"
    order = ui.page(page, "Ready to remove", "Maintenance  |  Remove",
                    ("Back", "Next", "Cancel"), "Next")
    ui.text(page, "Info", 85, "Remove the dashboard, Start menu and sign-in shortcuts.")
    ui.text(page, "UserData", 127, "Your pairing data and the Bluetooth helper stay on this PC.")
    ui.text(page, "Helper", 170,
            "To remove the helper too, use the Help guide in OpenASHA before uninstalling.",
            height=42)
    ui.navigation(page, order, "Re&move", back="MaintenanceDlg")
    ui.event(page, "Next", "Remove", "ALL", order=1)
    ui.event(page, "Next", "EndDialog", "Return", order=2)


def after_installation(ui: Dialogs) -> None:
    page = "ProgressDlg"
    order = ui.page(page, "Working on OpenASHA", "Please wait",
                    ("Cancel",), "Cancel", flags=MODELESS)
    ui.text(page, "Info", 85, "Windows Installer is applying your changes.")
    ui.text(page, "Action", 136, "", height=21, style="Caption")
    ui.control(page, "Progress", "ProgressBar", 21, 165, WIDTH - 42, 13,
               "Installation progress", flags=STATIC | 0x10000)
    ui.subscriptions.extend(((page, "Action", "ActionText", "Text"),
                             (page, "Progress", "SetProgress", "Progress")))
    ui.button(page, order, "Cancel", "Cancel", 313)
    ui.event(page, "Cancel", "SpawnDialog", "CancelDlg")

    page = "FinishDlg"
    order = ui.page(page, "Setup complete", "OpenASHA",
                    ("Open", "Finish"), "Finish", "Finish")
    ui.text(page, "InstalledInfo", 85, "OpenASHA is available from Start.")
    ui.text(page, "MaintenanceInfo", 85, "Windows Installer completed the requested operation.")
    ui.check(page, order, "Open", "&Open OpenASHA now", "OPEN_AFTER_INSTALL", 150)
    for control in ("Open", "InstalledInfo"):
        ui.condition(page, control, "Show", 'NOT Installed AND REMOVE <> "ALL"')
        ui.condition(page, control, "Hide", 'Installed OR REMOVE = "ALL"')
    ui.condition(page, "MaintenanceInfo", "Show", 'Installed OR REMOVE = "ALL"')
    ui.condition(page, "MaintenanceInfo", "Hide", 'NOT Installed AND REMOVE <> "ALL"')
    ui.button(page, order, "Finish", "&Finish", 313)
    ui.event(page, "Finish", "DoAction", "LaunchDashboard",
             'OPEN_AFTER_INSTALL = "1" AND NOT Installed AND REMOVE <> "ALL" AND UILevel = 5', 1)
    ui.event(page, "Finish", "EndDialog", "Return", order=2)

    for page, title, info in (
        ("CancelledDlg", "Setup cancelled", "You cancelled setup. No further changes will be made."),
        ("FailedDlg", "Setup could not finish",
         "Close OpenASHA if it is running, then try again. See the troubleshooting guide for help."),
    ):
        order = ui.page(page, title, "OpenASHA", ("Finish",), "Finish", "Finish")
        ui.text(page, "Info", 85, info, height=68)
        ui.button(page, order, "Finish", "&Close", 313)
        ui.event(page, "Finish", "EndDialog", "Return")


def prompts(ui: Dialogs) -> None:
    page = "CancelDlg"
    order = ui.dialog(page, ("No", "Yes"), "No", "No", width=278, height=98)
    ui.control(page, "Prompt", "Text", 16, 16, 242, 38,
               "Cancel OpenASHA setup?", flags=STATIC | NO_PREFIX)
    ui.button(page, order, "Yes", "&Yes", 117, y=61)
    ui.button(page, order, "No", "&No", 196, y=61)
    ui.event(page, "Yes", "EndDialog", "Exit")
    ui.event(page, "No", "EndDialog", "Return")

    page = "ErrorDlg"
    choices = {"A": ("Cancel", "ErrorAbort"), "C": ("Cancel", "ErrorCancel"),
               "I": ("Ignore", "ErrorIgnore"), "N": ("No", "ErrorNo"),
               "O": ("OK", "ErrorOk"), "R": ("Retry", "ErrorRetry"), "Y": ("Yes", "ErrorYes")}
    # Windows Installer lays out and enables only the choices for this message.
    order = ui.dialog(page, tuple(choices), "O", "C", width=310, height=130, flags=ERROR_DIALOG)
    ui.control(page, "ErrorText", "Text", 16, 13, 276, 77, "[ErrorText]",
               flags=STATIC | NO_PREFIX)
    for key, (label, result) in choices.items():
        ui.button(page, order, key, label, 121, y=97)
        ui.event(page, key, "EndDialog", result)


def add_wizard(db, *, staging: Path, icon: Path, license_text: str, dashboard: str) -> None:
    image = staging / "installer-header.bmp"
    banner(image)
    msilib.add_data(db, "Binary", [
        ("HeaderBand", msilib.Binary(str(image))),
        ("BrandIcon", msilib.Binary(str(icon))),
    ])
    msilib.add_data(db, "TextStyle", [
        ("Body", "Segoe UI", 10, None, 0),
        ("Caption", "Segoe UI", 9, None, 0),
        ("Lead", "Segoe UI", 11, None, 1),
        ("Title", "Segoe UI", 16, None, 1),
    ])
    msilib.add_data(db, "Property", [
        ("DefaultUIFont", "Body"),
        ("ErrorDialog", "ErrorDlg"),
        ("OPENASHA_START_AT_SIGN_IN", "1"),
        ("OPEN_AFTER_INSTALL", "1"),
    ])
    msilib.add_data(db, "CheckBox", [
        ("OPENASHA_LICENSE", "1"),
        ("OPENASHA_START_AT_SIGN_IN", "1"),
        ("OPEN_AFTER_INSTALL", "1"),
    ])
    # Type 18 uses the installed executable's File key. The async/no-wait
    # flags keep it outside the installer lifetime. This immediate action is
    # reachable only from the full-UI success dialog's Finish button.
    msilib.add_data(db, "CustomAction", [("LaunchDashboard", 18 | 64 | 128, dashboard, None)])

    ui = Dialogs(db)
    installation_pages(ui, license_text)
    maintenance_pages(ui)
    after_installation(ui)
    prompts(ui)
    ui.save()
