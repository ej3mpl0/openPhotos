# Compile the per-user Windows installer. Does not launch Setup.
[CmdletBinding()]
param([string]$Compiler)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
$exe = Join-Path $dist 'OpenPhotos.exe'
$release = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
if ($release -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected x.y.z product version'}
$pe = [IO.File]::ReadAllBytes($exe)
if ([BitConverter]::ToUInt16($pe, [BitConverter]::ToInt32($pe,60)+4) -ne 0x8664) {
    throw 'Build OpenPhotos for Windows x64 before compiling Setup'
}
if (-not $Compiler) {
    $cmd = Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { $Compiler = $cmd.Source }
    else {
        $Compiler = @(
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
            (Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6\ISCC.exe'),
            (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
        ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
}
if (-not $Compiler) {throw 'Install Inno Setup 6.7+ with the Spanish language or use -Compiler'}
& $Compiler "/DProductVersion=$release" (Join-Path $root 'installer\OpenPhotos.iss')
if ($LASTEXITCODE -ne 0) {throw 'Inno Setup compilation failed'}
$installer = Join-Path $dist "OpenPhotos-Setup-$release-x64.exe"
$portable = Join-Path $dist "OpenPhotos-$release-windows-x64.zip"
$hashes = Get-FileHash -LiteralPath $exe,$portable,$installer -Algorithm SHA256 |
    ForEach-Object { $_.Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($_.Path) }
Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding Ascii -Value $hashes
Get-Item -LiteralPath $installer | Select-Object FullName,Length
