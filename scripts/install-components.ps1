# This script never runs either executable.
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'com.fraille.mymfc\components\1.10.4'
$hashes = @{
    'Helpers/mfc-node.exe' = 'de93aa62e4b54c87d9e2a090e67f3c828313a625a10a8fcff2cdd86e10e37f32'
    'Helpers/MFCCudaMiner.exe' = '8977066a9a8c2b91ec684a1eaed8d66a640b6b0856867960377a17e3f201cc82'
    'Resources/chain-spec.raw.json' = 'fc7697eafd0d3acc5819a56312f7b337d4060ed4b07af4c596cabbc6179ee89b'
}
function Test-ComponentHash($path, $expected) {
    (Test-Path -LiteralPath $path -PathType Leaf) -and ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -eq $expected)
}
$missing = @($hashes.Keys | Where-Object { !(Test-ComponentHash (Join-Path $root (Split-Path $_ -Leaf)) $hashes[$_]) })
if (!$missing.Count) { Write-Host "Verified installed components in $root"; return }
Write-Host "Downloading the pinned unsigned MFC Miner 1.10.4 Windows release for verification. No program will be launched."
$temp = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
$zip = Join-Path $temp.FullName 'release.zip'
try {
    Invoke-WebRequest -UseBasicParsing 'https://github.com/TheHmmka/MFCMiner/releases/download/v1.10.4-windows/MFC-Miner-1.10.4-windows-x64.zip' -OutFile $zip
    if (!(Test-ComponentHash $zip '064bffbbbb72e06cb522dec1d49f2f89d41d54a10fbe709baae71ee73e5798b0')) { throw 'Archive checksum mismatch' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        foreach ($file in $missing) {
            $entries = @($archive.Entries | Where-Object { $_.FullName.Replace('\','/').EndsWith("/$file") -or $_.FullName.Replace('\','/') -ceq $file })
            if ($entries.Count -ne 1) { throw "Missing or duplicate $file" }
            $name = Split-Path $file -Leaf
            $path = Join-Path $temp.FullName $name
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0],$path)
            if (!(Test-ComponentHash $path $hashes[$file])) { throw "Checksum mismatch for $name" }
            New-Item -ItemType Directory -Force $root | Out-Null
            $dest = Join-Path $root $name
            if (Test-Path -LiteralPath $dest) { throw "Unexpected file at $dest. Inspect it before retrying." }
            Copy-Item -LiteralPath $path -Destination $dest
            Write-Host "Verified and installed $name"
            Remove-Item -LiteralPath $path
        }
    } finally { $archive.Dispose() }
} finally {
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
    if (!(Get-ChildItem -LiteralPath $temp.FullName -Force)) { Remove-Item -LiteralPath $temp.FullName }
}
