#Requires -Version 7.0
# Exercise the rendered NSIS installer with a disposable identity. Never run MyMFC.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Target, [string]$PreviousExe)
$ErrorActionPreference = 'Stop'
$release = Join-Path $Target 'release'
$nsis = Join-Path $release 'nsis\x64'
$source = Get-Content -LiteralPath (Join-Path $nsis 'installer.nsi') -Raw
$version = (Get-Content -Raw "$PSScriptRoot\..\package.json" | ConvertFrom-Json).version
$tag = 'MyMFC-Smoke-' + [guid]::NewGuid().ToString('N')
$root = Join-Path ([IO.Path]::GetTempPath()) $tag
$dir = Join-Path $root 'Test install'
$profileDir = Join-Path $root "$tag.profile"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$tag"
$pathKey = "HKCU:\Software\Fraille\$tag"
$setup = Join-Path $root 'nsis-output.exe'
$exe = Join-Path $dir 'mymfc.exe'
$uninstall = Join-Path $dir 'uninstall.exe'
$compiler = (Get-ChildItem "$env:LOCALAPPDATA\tauri\NSIS-*\makensis.exe" | Select-Object -First 1).FullName
if (!(Test-Path 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}')) { throw 'Preinstall WebView2 on the test host.' }
if ($source.Contains('{{') -or !$source.Contains('!define APP "MyMFC"') -or !$source.Contains('!define BUNDLEID "com.fraille.mymfc"')) { throw 'Unexpected template' }
$source = $source.Replace('!define APP "MyMFC"', "!define APP ""$tag""").Replace('com.fraille.mymfc', "$tag.profile")
$source = $source.Replace('$LOCALAPPDATA', $root).Replace('$DESKTOP',"$root\desktop").Replace('$SMPROGRAMS',"$root\menu")
$source = $source.Replace('Section /o "Desktop shortcut"', 'Section "Desktop shortcut"')
$restart = 'Exec ''"$INSTDIR\${EXE}"'''
if (!$source.Contains($restart)) { throw 'Unexpected restart command' }
$source = $source.Replace($restart, 'WriteINIStr "$INSTDIR\restart.ini" "Test" "Requested" "yes"')
$mining = $source.IndexOf('Section "Mining components')
if ($mining -lt 0 -or $mining -gt $source.IndexOf('Section "Desktop shortcut"')) { throw 'Component defaults or order changed' }
$source = $source.Replace('Section "Mining components','Section /o "Mining components')
if (!$source.Contains('Section /o "Mining components') -or $source.Contains('com.fraille.mymfc')) { throw 'Unsafe fixture' }
New-Item -ItemType Directory -Path $root,$profileDir,"$root\desktop","$root\menu" | Out-Null
Copy-Item -LiteralPath "$nsis\shell.nsh" -Destination $root
$source | Set-Content -LiteralPath "$root\test.nsi" -Encoding utf8BOM
& $compiler /V2 "$root\test.nsi"
if ($LASTEXITCODE -or !(Test-Path $setup)) { throw 'Test compile failed' }
function Invoke-FixtureSetup([switch]$Blocked, [switch]$Update) {
    $mode = if ($Update) { '/UPDATE /R' } else { '' }
    $result = Start-Process -WindowStyle Hidden -Wait -PassThru -FilePath $setup -ArgumentList "/S $mode /D=$dir"
    if (($result.ExitCode -eq 0) -eq $Blocked.IsPresent) { throw "Unexpected setup result $($result.ExitCode)" }
}
function Assert-Fixture {
    if ((Get-ItemProperty $key).DisplayVersion -ne $version) { throw 'Registration mismatch' }
    if ((Get-FileHash $exe).Hash -ne (Get-FileHash "$release\mymfc.exe").Hash) { throw 'Incorrect payload' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($folder in 'menu','desktop') {
        if ($shell.CreateShortcut("$root\$folder\$tag.lnk").TargetPath -ne $exe) { throw "Incorrect shortcut in $folder" }
    }
}
function Uninstall-Fixture {
    $result = Start-Process -WindowStyle Hidden -Wait -PassThru -FilePath $uninstall -ArgumentList "/S /DELETEAPPDATA"
    if ($result.ExitCode -or (Test-Path $uninstall) -or (Test-Path $exe) -or (Test-Path $key) -or (Test-Path $pathKey) -or (Test-Path "$root\menu\$tag.lnk") -or (Test-Path "$root\desktop\$tag.lnk")) { throw "Uninstall failed in $root" }
    if ((Get-Content "$profileDir\wallet-v1.sqlite") -ne 'synthetic') { throw 'Profile lost' }
}
'synthetic' | Set-Content "$profileDir\wallet-v1.sqlite"
Invoke-FixtureSetup
Assert-Fixture
$lock = [IO.File]::Open("$profileDir\instance.lock",'Create','ReadWrite','None')
try { Invoke-FixtureSetup -Blocked } finally { $lock.Dispose() }
Set-ItemProperty $key -Name DisplayVersion -Value '99.0.0'
Invoke-FixtureSetup -Blocked
Set-ItemProperty $key -Name DisplayVersion -Value $version
$busy = [IO.File]::Open($uninstall,'Open','Read','None')
try { Invoke-FixtureSetup -Blocked } finally { $busy.Dispose() }
Assert-Fixture
$previousVersion = '0.6.0'
if ($PreviousExe) {
    $previousVersion = (Get-Item -LiteralPath $PreviousExe).VersionInfo.ProductVersion
    if ($previousVersion -notin '0.6.0','0.7.0-dev.3') { throw 'Unexpected previous build' }
    Copy-Item -LiteralPath $PreviousExe -Destination $exe -Force
}
Set-ItemProperty $key -Name DisplayVersion -Value $previousVersion
Invoke-FixtureSetup -Update
Assert-Fixture
if (!(Test-Path "$dir\restart.ini")) { throw 'Update did not request a restart' }
Uninstall-Fixture
Invoke-FixtureSetup
Assert-Fixture
Uninstall-Fixture
if ((Resolve-Path -LiteralPath $root).Path -eq (Join-Path ([IO.Path]::GetTempPath()) $tag) -and $tag -match '^MyMFC-Smoke-[a-f0-9]{32}$') {
    Remove-Item -LiteralPath $root -Recurse -Force
}
Write-Host 'Isolated install, shortcuts, lock, downgrade refusal, rollback, upgrade, uninstall, profile retention and reinstall passed.'
