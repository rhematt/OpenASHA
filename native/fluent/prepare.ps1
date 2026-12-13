# SPDX-License-Identifier: MIT
$ErrorActionPreference = 'Stop'
$build = Join-Path $PSScriptRoot '..\..\build'
$archive = Join-Path $build 'webview2.zip'
$sdk = Join-Path $build 'webview2'
$url = 'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3650.58/microsoft.web.webview2.1.0.3650.58.nupkg'
if (!(Test-Path -LiteralPath $archive)) { Invoke-WebRequest $url -OutFile $archive }
if ((Get-FileHash -LiteralPath $archive).Hash -ne '911A472128C82AC8BAA0C486C23342CC9DD6E7DC50D754E676726642CA065C60') {
    throw 'WebView2 SDK digest mismatch. Check build\webview2.zip.'
}
Expand-Archive -LiteralPath $archive -DestinationPath $sdk -Force
Push-Location $PSScriptRoot
try {
    if ([int](& node -p "process.versions.node.split('.')[0]") -lt 22) {throw 'Node.js 22 or later is required.'}
    & npm.cmd ci --ignore-scripts --no-fund --no-audit
    if ($LASTEXITCODE) {throw 'Fluent dependency restore failed.'}
    & node build.mjs
    if ($LASTEXITCODE) {throw 'Fluent UI build failed.'}
} finally { Pop-Location }
