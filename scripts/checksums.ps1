[CmdletBinding()]
param([string]$Target = $env:CARGO_TARGET_DIR)
$ErrorActionPreference = 'Stop'
if (!$Target) { $Target = Join-Path $PSScriptRoot '..\src-tauri\target' }
$release = Join-Path $Target 'release'
$version = (Get-Content -Raw (Join-Path $PSScriptRoot '..\src-tauri\tauri.conf.json') | ConvertFrom-Json).version
$files = @('mymfc.exe', "bundle/nsis/MyMFC_$($version)_x64-setup.exe")
$lines = foreach ($file in $files) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $release $file)).Hash.ToLowerInvariant()
    "$hash  $file"
}
$lines | Set-Content -Encoding ascii -LiteralPath (Join-Path $release 'SHA256SUMS.txt')
$lines
