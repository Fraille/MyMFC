#Requires -Version 7.0
# Run only on reviewed, trusted builds. The signer is the only child given the key.
[CmdletBinding(DefaultParameterSetName='Windows')]
param(
    [Parameter(Mandatory,ParameterSetName='Windows')][string]$Target,
    [Parameter(ParameterSetName='Windows')][string]$Notes='MyMFC for Windows x64',
    [Parameter(Mandatory,ParameterSetName='Unix')][string]$UnixPackage,
    [Parameter(Mandatory,ParameterSetName='Unix')][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256
)
$ErrorActionPreference='Stop'
$project = Split-Path $PSScriptRoot
$config = Get-Content -Raw "$project\src-tauri\tauri.conf.json" | ConvertFrom-Json
if ($PSCmdlet.ParameterSetName -eq 'Unix') {
    $item = Get-Item -LiteralPath $UnixPackage
    if ($item.PSIsContainer -or $item.LinkType -or $item.Length -lt 512 -or $item.Length -gt 128MB) {
        throw 'Expected a regular package between 512 bytes and 128 MiB'
    }
    $file = $item.FullName
    $name = $item.Name
    if ($name.EndsWith('_amd64.deb')) { $platform = 'linux' }
    elseif ($name.EndsWith('_aarch64.dmg')) { $platform = 'macos' }
    else { throw 'Expected an Ubuntu amd64 deb or Apple Silicon dmg' }
    $v = (Get-Content -Raw "$project\src-tauri\tauri.$platform.conf.json" | ConvertFrom-Json).version
    $suffix = if ($platform -eq 'linux') { 'amd64.deb' } else { 'aarch64.dmg' }
    if ($name -cne "MyMFC_${v}_$suffix") { throw 'Unexpected package name or version' }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $ExpectedSha256) { throw 'Package hash mismatch' }
} else {
    $v = $config.version
    $dir = (Resolve-Path "$Target\release\bundle\nsis").Path
    $name = "MyMFC_$($v)_x64-setup.exe"
    $file = Join-Path $dir $name
    if ((Get-Item -LiteralPath $file).VersionInfo.ProductVersion -ne $v) {throw 'Unexpected setup version'}
}
if ($v -notmatch '^\d+\.\d+\.\d+(-(dev|rc)\.\d+)?$') {throw 'Unsupported tag format'}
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
if ($PSCmdlet.ParameterSetName -eq 'Unix') {
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $ExpectedSha256) { throw 'Package changed' }
    Write-Host "Verified $name. Publish it with $name.sig under v$v."
    return
}
$asset = @{
    signature=(Get-Content -Raw "$file.sig").Trim()
    url="https://github.com/Fraille/MyMFC/releases/download/v$v/$name"
}
@{version=$v;notes=$Notes;platforms=@{'windows-x86_64'=$asset}} | ConvertTo-Json -Depth 5 | Set-Content "$dir\latest.json" -Encoding utf8
Write-Host "Verified $name. Publish it with $name.sig and latest.json under v$v."
