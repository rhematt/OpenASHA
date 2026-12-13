# Third-party notices

OpenASHA's original source is [MIT licensed](LICENSE). Retain the following third-party notices when redistributing the application.

| Component | Source and attribution | Distribution |
| --- | --- | --- |
| Hearing-aid icon | Google Material Symbols Rounded, Apache License 2.0. [Source, revision and rendering changes](assets/NOTICE.md). | [Apache licence](assets/Material-Symbols-LICENSE.txt) and icon notice |
| G.722 encoder | [Sippy libg722 at a2688d2](https://github.com/sippy/libg722/tree/a2688d2123d36f2d4392a1a92e1a8132a3eaceda). Original notices, authors and terms are preserved. See the [audio guide](native/audio/README.md) for local changes. | [Vendored licence](native/audio/vendor/libg722/LICENSE) |
| Fluent UI React, Fluent icons and React | The [frontend manifest](native/fluent/package.json) pins the direct dependencies. The [npm lockfile](native/fluent/package-lock.json) records resolved versions and integrity values. | [build.mjs](native/fluent/build.mjs) collects licences and notices for bundled packages. The [Fluent icon licence](native/fluent/Fluent-System-Icons-LICENSE.txt) comes from [the matching Microsoft revision](https://github.com/microsoft/fluentui-system-icons/blob/fb10df88729c16fa4906dd4756b29727883dd7a3/LICENSE). |
| WebView2 SDK | [Microsoft.Web.WebView2 1.0.3650.58](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58). The application links the static WebView2 loader. | The SDK's `LICENSE.txt` and `NOTICE.txt` are included in `THIRD_PARTY.txt`. |
| Rust dependencies | The [application lockfile](native/app/Cargo.lock) records the resolved versions and registry checksums. The audio and transport crates have separate lockfiles for independent builds. | Each packaged dependency's licence text and crate version appear in `THIRD_PARTY.txt`. |

The [packaging script](native/package.ps1) reads the locked Windows x64 dependency graph from Cargo metadata. It combines the icon, codec, Rust, frontend and SDK notices into `THIRD_PARTY.txt` for both the MSI and ZIP. Review terms and update the packaging allowlist before adding a dependency with different licensing requirements.

Windows runtime interfaces and system fonts are supplied by the operating system. The Fluent dashboard uses the [installed WebView2 Evergreen Runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). The native application uses the installed adapter drivers. It does not redistribute MediaTek firmware, the Windows SDK or an external virtual audio driver.

For dependencies of the former Python and C# application, see the [0.1.3 notices](https://github.com/rhematt/OpenASHA/blob/v0.1.3/THIRD_PARTY_NOTICES.md).
