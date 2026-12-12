# Third-party notices

OpenASHA source code is available under the [MIT License](LICENSE). Third-party components retain their original licenses.

## Included artwork

The OpenASHA application icon incorporates Google's Material Symbols Rounded hearing-aid symbol under the Apache License 2.0. The [artwork notice](assets/NOTICE.md) identifies the original source and describes the changes. A copy of the [Apache License 2.0](assets/Material-Symbols-LICENSE.txt) accompanies the icon.

## Runtime dependencies

The OpenASHA release archive contains the application, its helper programs, and its supporting files. [CPython](https://www.python.org/) and the Python wheels are installed separately. The version and hash for each wheel appear in the [Windows x64 dependency lock](tools/requirements-win-x64.txt). The installed wheels carry their own license and attribution files.

| Project | Purpose | License |
| --- | --- | --- |
| [CPython](https://www.python.org/) | Python interpreter | [Python Software Foundation License 2 and bundled licenses](https://docs.python.org/3.11/license.html) |
| [Bumble](https://github.com/google/bumble) | Bluetooth host stack | [Apache-2.0](https://github.com/google/bumble/blob/main/LICENSE) |
| [PyAV](https://github.com/PyAV-Org/PyAV) | Python bindings for audio conversion and encoding | [BSD-3-Clause](https://github.com/PyAV-Org/PyAV/blob/main/LICENSE.txt) |
| [FFmpeg](https://ffmpeg.org/) | Libraries used by PyAV for audio processing and G.722 | [LGPL-2.1-or-later with optional GPL components](https://ffmpeg.org/legal.html). The license of a given build depends on its enabled components. |
| [libusb-package](https://github.com/pyocd/libusb-package) | Distributes libusb for Python | [Apache-2.0 for the Python package](https://github.com/pyocd/libusb-package/blob/main/LICENSE) |
| [python-libusb1](https://github.com/vpelletier/python-libusb1) and [libusb](https://github.com/libusb/libusb) | USB transport | [LGPL-2.1-or-later](https://github.com/libusb/libusb/blob/master/COPYING) |

Python wheels may contain native libraries with separate licenses. Consult the corresponding upstream release and those libraries' license files before redistributing an installed environment.

Windows supplies WinUSB and the system audio APIs. OpenASHA uses the installed Windows components and the radio manufacturer's locally staged driver. Their terms apply separately.
