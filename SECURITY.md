# Security policy

## Supported release

Report vulnerabilities against the latest preview release. Include the affected release or commit and the Windows version.

## Report a vulnerability privately

Open the repository's [private vulnerability reporting form](https://github.com/rhematt/OpenASHA/security/advisories/new) under **Security → Advisories → Report a vulnerability**. Include the impact, reproduction steps and any steps that reduce the exposure. Keep exploit details and sensitive artifacts out of public issues and pull requests. See the [GitHub reporting guide](https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/reporting-a-security-vulnerability-privately).

## Local security model

The dashboard and listener run with the interactive Windows user's permissions. One-time setup registers a demand-start service that switches the supported Bluetooth device between its installed OEM driver and Windows' inbox WinUSB driver. The service runs as LocalSystem and keeps its executable and verified adapter binding under Program Files. Its fixed control operations are available to the account that registered it and Windows administrators. Read more in the [architecture guide](docs/architecture.md).

The listener protects pairing records using Windows Data Protection API in the current user scope. These records can reconnect OpenASHA to the aids. Keep `.dpapi` files, addresses, device instance paths and unredacted session logs private. Audio is processed in memory and the app does not write it to a recording file. [Windows Data Protection API](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata).

Report suspected unauthorized radio switching, cross-account access, restoration failures that can leave a device unavailable, invalid input to the helper, insecure packaging or exposure of pairing information.
