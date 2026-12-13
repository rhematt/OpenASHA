# Security policy

The latest native preview receives security fixes. Older previews, including the Python and C# editions, remain available for migration and rollback.

## Reporting a vulnerability

Use [private vulnerability reporting](https://github.com/rhematt/OpenASHA/security/advisories/new) on GitHub. Include the release or commit, Windows build, impact and the smallest safe reproduction you can provide. Keep sensitive details out of public issues, discussions and pull requests.

Do not send pairing keys, remote identity records, private audio, device addresses, full Bluetooth traces, account names or unredacted logs. Replace identifiers with short labels such as left and right.

## Trust boundaries

- The desktop app runs as the signed-in user. The per-user MSI places the app in a user-writable directory. The unsigned preview's SHA-256 sidecars can detect a mismatch with the release. They do not authenticate the publisher.
- The [radio service](native/service/README.md) runs with elevated privileges. Setup, removal and recovery require explicit actions. Verify the source of a package before allowing installation of the service. Keep the original radio driver available.
- The service accepts a limited set of operations for the supported adapter. It does not need access to hearing-aid records, media files or captured PCM. Preserve those boundaries in changes to the broker.
- The 0.2.7 preview loads the dashboard from an embedded document in WebView2. The [host](native/app/fluent.cpp) limits navigation and validates control messages. The Rust app handles protected records. Keep secrets out of UI state and avoid exposing host objects or arbitrary file and service operations.
- Pairing secrets and the approved remote identity use Windows DPAPI for the current user. Other processes running as that user may be able to read them. Pair names, preferences and diagnostics can still identify a person.
- The private profile is under `build\exclusive` beside the app. Exclude that directory from public archives and source control. The 0.2.7 preview also stores a WebView2 profile in `%LOCALAPPDATA%\OpenASHA\WebView2`. Keep both folders private. Uninstalling the MSI can leave them in place.

Only pair in a trusted environment. Use a non-Bluetooth input device for recovery. Pause private audio before stopping because playback can return to the speakers. Follow [recovery instructions](docs/troubleshooting.md) without weakening Windows security settings.
