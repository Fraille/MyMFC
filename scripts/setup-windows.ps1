[CmdletBinding()]
param([switch]$CheckOnly,[switch]$WithComponents)
$ErrorActionPreference = 'Stop'
$issues = [System.Collections.Generic.List[string]]::new()
function Update-SessionPath {
    $env:Path = "$HOME\.cargo\bin;$env:Path;" + [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
}
function Install-Prerequisite([string]$Id,[string]$Options='') {
    if ($CheckOnly) { return }
    if (!(Get-Command winget.exe -ErrorAction SilentlyContinue)) { $issues.Add("Install App Installer (winget) or install $Id manually."); return }
    $parameters = @('install','--exact','--id',$Id,'--source','winget','--accept-source-agreements','--accept-package-agreements')
    if ($Options) { $parameters += @('--override',$Options) }
    & winget.exe @parameters
    if ($LASTEXITCODE) { $issues.Add("$Id installer returned $LASTEXITCODE. Check permissions or restart requirements.") }
    Update-SessionPath
}
function Get-VisualTools {
    $finder = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $finder) { & $finder -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath }
}
function Get-SdkVersion {
    $include = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\Include'
    Get-ChildItem $include -Directory -ErrorAction SilentlyContinue | Where-Object { Test-Path (Join-Path $_.FullName 'um\Windows.h') } | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty Name
}
function Get-WebViewRuntime {
    $paths = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\*','HKCU:\Software\Microsoft\EdgeUpdate\Clients\*'
    Get-ItemProperty $paths -ErrorAction SilentlyContinue | Where-Object name -Match 'WebView2' | Select-Object -First 1 -ExpandProperty pv
}
Update-SessionPath
$os = Get-CimInstance Win32_OperatingSystem
Write-Host "$($os.Caption) $($os.Version) $($os.OSArchitecture), PowerShell $($PSVersionTable.PSVersion)"
if (![Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Use x64 PowerShell on Windows x64.' }
$tools = [ordered]@{'git.exe'='Git.Git';'node.exe'='OpenJS.NodeJS.LTS';'rustup.exe'='Rustlang.Rustup'}
foreach ($name in $tools.Keys) {
    if (!(Get-Command $name -ErrorAction SilentlyContinue)) { Install-Prerequisite $tools[$name] }
}
if (!(Get-VisualTools)) { Install-Prerequisite 'Microsoft.VisualStudio.2022.BuildTools' '--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended' }
if (!(Get-SdkVersion)) { Install-Prerequisite 'Microsoft.WindowsSDK.10.0.26100' }
if (!(Get-WebViewRuntime)) { Install-Prerequisite 'Microsoft.EdgeWebView2Runtime' }
$vs=Get-VisualTools
$sdk=Get-SdkVersion
$wv=Get-WebViewRuntime
if (!$vs) { $issues.Add('Install the Visual Studio Desktop development with C++ workload.') }
if (!$sdk) { $issues.Add('Install a Windows 11 SDK in Visual Studio Installer.') }
if (!$wv) { $issues.Add('Install the Evergreen WebView2 Runtime.') }
Write-Host "MSVC: $vs  SDK: $sdk  WebView2: $wv"
if ($vs) { Get-ChildItem "$vs\VC\Tools\MSVC" -Name }
if (Get-Command rustup.exe -ErrorAction SilentlyContinue) {
    if (!(rustup toolchain list | Select-String 'stable-x86_64-pc-windows-msvc') -and !$CheckOnly) {
        rustup toolchain install stable-x86_64-pc-windows-msvc --profile default
    }
    $env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-msvc'
}
foreach ($name in @('git.exe','node.exe','npm.cmd','rustup.exe','cargo.exe','rustc.exe','rustfmt.exe','cargo-clippy.exe')) {
    if (Get-Command $name -ErrorAction SilentlyContinue) {
        & $name --version
        if ($LASTEXITCODE) { $issues.Add("$name version check failed") }
    } else { $issues.Add("Missing $name") }
}
if (Get-Command node.exe -ErrorAction SilentlyContinue) {
    if ([int](node -p 'process.versions.node.split(".")[0]') -lt 22) { $issues.Add('Install a supported Node.js LTS release (22.13+).') }
}
if (Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue) {
    nvidia-smi --query-gpu=name,driver_version,compute_cap,temperature.gpu --format=csv
    if ($LASTEXITCODE) { Write-Warning 'GPU unavailable. Check the NVIDIA driver manually.' }
} else { Write-Warning 'GPU monitoring and CUDA mining require an NVIDIA driver.' }
if ($issues.Count) { $issues | ForEach-Object { Write-Warning $_ }; throw 'Unresolved prerequisites' }
Push-Location (Split-Path $PSScriptRoot)
try {
    if (!$CheckOnly) {
        npm.cmd ci
        if ($LASTEXITCODE) { throw 'npm ci failed' }
        cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE) { throw 'Cargo fetch failed' }
        if ($WithComponents) { & "$PSScriptRoot\install-components.ps1" }
    }
    Write-Host 'Windows prerequisites verified. Run npm run tauri build for the full build check.'
} finally { Pop-Location }
