#Requires -Version 7.0
# Run only on reviewed, trusted builds. The signer is the only child given the key.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Target,[string]$Notes='MyMFC for Windows x64')
$ErrorActionPreference='Stop'
$project = Split-Path $PSScriptRoot
$config = Get-Content -Raw "$project\src-tauri\tauri.conf.json" | ConvertFrom-Json
$v = $config.version
if ($v -notmatch '^\d+\.\d+\.\d+(-dev\.\d+)?$') {throw 'Unsupported tag format'}
$dir = (Resolve-Path "$Target\release\bundle\nsis").Path
$name = "MyMFC_$($v)_x64-setup.exe"
$file = Join-Path $dir $name
if ((Get-Item -LiteralPath $file).VersionInfo.ProductVersion -ne $v) {throw 'Unexpected setup version'}
$keys = Join-Path $env:USERPROFILE '.tauri\MyMFC'
if ((Get-Content -Raw "$keys\signing.key.pub").Trim() -cne $config.plugins.updater.pubkey) {throw 'Wrong signing identity'}
if ($env:TAURI_SIGNING_PRIVATE_KEY -or $env:TAURI_SIGNING_PRIVATE_KEY_PATH -or $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -or $env:MYMFC_TEST_PUBLIC) {throw 'Use a clean shell'}
$secret=ConvertTo-SecureString (Get-Content "$keys\signing.dpapi")
try {
    $env:TAURI_SIGNING_PRIVATE_KEY = ConvertFrom-SecureString $secret -AsPlainText
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
    & "$project\node_modules\.bin\tauri.cmd" signer sign --app-version $v $file *> $null
    if ($LASTEXITCODE) {throw 'Tauri signing failed'}
} finally {
    $env:TAURI_SIGNING_PRIVATE_KEY=$null
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$null
    $secret.Dispose()
}
Push-Location "$project\src-tauri"
try {
    $env:MYMFC_VERIFY_FILE=$file
    $env:MYMFC_VERIFY_VERSION=$v
    cargo test --locked updates::tests::signed_fixture -- --ignored --exact
    if ($LASTEXITCODE) {throw 'Tauri signature verification failed'}
} finally {
    $env:MYMFC_VERIFY_FILE=$null
    $env:MYMFC_VERIFY_VERSION=$null
    Pop-Location
}
$asset = @{
    signature=(Get-Content -Raw "$file.sig").Trim()
    url="https://github.com/Fraille/MyMFC/releases/download/v$v/$name"
}
@{version=$v;notes=$Notes;platforms=@{'windows-x86_64'=$asset}} | ConvertTo-Json -Depth 5 | Set-Content "$dir\latest.json" -Encoding utf8
Write-Host "Verified $name. Publish it with $name.sig and latest.json under v$v."
