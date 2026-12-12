# Third-party notices

OpenASHA's original source is [MIT licensed](LICENSE). Retain the following third-party notices when redistributing the application.

| Component | Source and attribution | Distribution |
| --- | --- | --- |
| Hearing-aid icon | Google Material Symbols Rounded, Apache License 2.0. [Source, revision and rendering changes](assets/NOTICE.md). | [Apache licence](assets/Material-Symbols-LICENSE.txt) and icon notice |
| G.722 encoder | [Sippy libg722 at a2688d2](https://github.com/sippy/libg722/tree/a2688d2123d36f2d4392a1a92e1a8132a3eaceda). Original notices, authors and terms are preserved. See the [audio guide](native/audio/README.md) for local changes. | [Vendored licence](native/audio/vendor/libg722/LICENSE) |
| Rust dependencies | The [application lockfile](native/app/Cargo.lock) records the resolved versions and registry checksums. The audio and transport crates have separate lockfiles for independent builds. | Each packaged dependency's licence text and crate version appear in `THIRD_PARTY.txt`. |

The [packaging script](native/package.ps1) reads the locked Windows x64 dependency graph from Cargo metadata. It includes the icon, codec and selected dependency licences in the MSI and ZIP. Review terms and update the packaging allowlist before adding a dependency with different licensing requirements.

Windows runtime interfaces and system fonts are supplied by the operating system. The native release uses the installed adapter drivers. It does not redistribute MediaTek firmware, the Windows SDK or an external virtual audio driver.

For dependencies of the former Python and C# application, see the [0.1.3 notices](https://github.com/rhematt/OpenASHA/blob/v0.1.3/THIRD_PARTY_NOTICES.md).
