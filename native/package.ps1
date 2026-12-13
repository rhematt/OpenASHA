# SPDX-License-Identifier: MIT
# Package only the five release files. Never traverse a running application's data.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $out = Join-Path $PWD 'build\native'
    $package = Join-Path $out 'package'
    [void][IO.Directory]::CreateDirectory($package)
    $names = @('OpenASHA.exe','OpenASHA.Radio.exe','LICENSE.txt','THIRD_PARTY.txt','README.txt')
    foreach ($item in Get-ChildItem -LiteralPath $package -Force) {
        if ($item.Name -notin $names -or $item.PSIsContainer -or $item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'The release staging folder contains unrelated files. Build from a clean checkout.'
        }
    }
    $meta = cargo metadata --offline --locked --manifest-path native/app/Cargo.toml --filter-platform x86_64-pc-windows-msvc --format-version 1
    if ($LASTEXITCODE) {throw 'Could not obtain Cargo metadata.'}
    $deps = ($meta | ConvertFrom-Json).packages | Where-Object source | Sort-Object name,version
    $notices = [Text.StringBuilder]::new()
    function Add-LicenseText ([string]$title,[string]$path) {
        [void]$notices.AppendLine($title)
        [void]$notices.AppendLine([IO.File]::ReadAllText((Resolve-Path -LiteralPath $path).Path))
    }
    Add-LicenseText 'OpenASHA icon' 'assets\NOTICE.md'
    Add-LicenseText 'Fluent interface dependencies' 'build\native\fluent-notices.txt'
    Add-LicenseText 'Microsoft WebView2 SDK' 'build\webview2\LICENSE.txt'
    Add-LicenseText 'Microsoft WebView2 notices' 'build\webview2\NOTICE.txt'
    Add-LicenseText 'Google Material Symbols' 'assets\Material-Symbols-LICENSE.txt'
    Add-LicenseText 'Sippy G.722 encoder' 'native\audio\vendor\libg722\LICENSE'
    foreach ($dep in $deps) {
        $file = Get-ChildItem -LiteralPath (Split-Path $dep.manifest_path) -File |
            Where-Object Name -Match '^LICENSE(-MIT|\.MIT|_MIT)?(\.txt|\.md)?$' |
            Sort-Object @{Expression={$_.Name -match 'MIT'};Descending=$true} | Select-Object -First 1
        if (!$file -or $dep.license -notmatch 'MIT|BSD-3-Clause') {throw "Review license for $($dep.name) first."}
        Add-LicenseText "$($dep.name) $($dep.version)  https://crates.io/crates/$($dep.name)/$($dep.version)" $file.FullName
    }
    $utf8 = [Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllText((Join-Path $package 'THIRD_PARTY.txt'), $notices.ToString(), $utf8)
    Copy-Item -LiteralPath 'LICENSE' -Destination "$package\LICENSE.txt"
    Copy-Item -LiteralPath 'native\README.md' -Destination "$package\README.txt"
    Copy-Item -LiteralPath 'build\cargo-app\x86_64-pc-windows-msvc\release\OpenASHA.exe' -Destination "$package\OpenASHA.exe"
    Copy-Item -LiteralPath "$out\OpenASHA.Radio.exe" -Destination "$package\OpenASHA.Radio.exe"
    & .\native\installer\package.cmd
    if ($LASTEXITCODE) {throw 'The MSI build failed.'}
    $files = $names | ForEach-Object {Join-Path $package $_}
    $base = Join-Path $out 'OpenASHA-Native-x64'
    Compress-Archive -LiteralPath $files -DestinationPath "$base.zip" -Force
    foreach ($ext in 'msi','zip') {
        $path = "$base.$ext"
        $sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLowerInvariant()
        [IO.File]::WriteAllText("$path.sha256", "$sha  $(Split-Path $path -Leaf)" + [Environment]::NewLine, $utf8)
        Write-Output "$sha  $path"
    }
} finally {Pop-Location}
