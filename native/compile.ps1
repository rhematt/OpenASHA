# SPDX-License-Identifier: MIT
# Run from build.cmd inside the selected MSVC developer environment.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    & .\native\fluent\prepare.ps1
    $env:CARGO_TARGET_DIR = Join-Path $PWD 'build\cargo-app'
    $cargoRoot = if ($env:CARGO_HOME) { (Resolve-Path $env:CARGO_HOME).Path } else { Join-Path $env:USERPROFILE '.cargo' }
    $rustRoot = (rustc --print sysroot)
    if ($LASTEXITCODE) {throw 'Rust MSVC x64 is required.'}
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        '--remap-path-prefix', "$($PWD.Path)=openasha",
        '--remap-path-prefix', "$cargoRoot=cargo",
        '--remap-path-prefix', "$rustRoot=rust"
    ) -join [char]31
    cargo build --manifest-path native\app\Cargo.toml --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) {throw 'Rust build failed.'}
    & .\native\package.ps1
} finally {Pop-Location}
