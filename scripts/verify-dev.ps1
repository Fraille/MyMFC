#Requires -Version 7.0
[CmdletBinding()]
param([switch]$Package)
$ErrorActionPreference = 'Stop'
$oldTarget = $env:CARGO_TARGET_DIR
$oldJobs = $env:CARGO_BUILD_JOBS
$oldUnits = $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS
function Invoke-DevCheck([string]$Program, [string[]]$Arguments) {
    Write-Host ">> $Program $Arguments"
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program $Arguments failed ($LASTEXITCODE)" }
}
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if ((git branch --show-current) -ne 'dev') { throw 'Expected dev' }
    $env:CARGO_TARGET_DIR = Join-Path ([IO.Path]::GetTempPath()) 'MyMFC-concept07-build'
    $env:CARGO_BUILD_JOBS = '3'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    Invoke-DevCheck git @('-c','core.safecrlf=false','diff','--check','HEAD')
    Invoke-DevCheck npm.cmd @('run','lint')
    Invoke-DevCheck npm.cmd @('test')
    Push-Location src-tauri
    try {
        Invoke-DevCheck cargo @('fmt','--check')
        Invoke-DevCheck cargo @('clippy','--locked','--all-targets','--','-D','warnings')
        Invoke-DevCheck cargo @('test','--locked')
    } finally { Pop-Location }
    Invoke-DevCheck npm.cmd @('run','test:ui')
    if ($Package) {
        Invoke-DevCheck npm.cmd @('run','tauri','build','--','--ci','--','--locked')
        & (Join-Path $PSScriptRoot 'checksums.ps1') -Target $env:CARGO_TARGET_DIR
        $expected = (Get-Content -Raw package.json | ConvertFrom-Json).version
        $exe = Get-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\mymfc.exe')
        if ($exe.VersionInfo.ProductVersion -ne $expected) { throw 'Unexpected EXE version' }
        Write-Host "Verified build $expected at $($exe.FullName)"
    }
    Write-Host 'Dev checks passed.'
} finally {
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:CARGO_BUILD_JOBS = $oldJobs
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $oldUnits
    Pop-Location
}
