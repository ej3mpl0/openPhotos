# Windows PowerShell 5.1 / PowerShell 7
# .\tools\build.ps1 -Test -Offline
[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$Test,
    [switch]$DesktopTests
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot

function Invoke-OpenPhotosCargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw ('cargo ' + $args[0] + ' failed') }
}

Push-Location -LiteralPath $root
try {
    $cargoOptions = @('--locked')
    if ($Offline) { $cargoOptions += '--offline' }
    if ($Test -or $DesktopTests) {
        Invoke-OpenPhotosCargo fmt --all '--' --check
        Invoke-OpenPhotosCargo clippy @cargoOptions --all-targets '--' -D warnings
        if ($DesktopTests) {
            & (Join-Path $PSScriptRoot 'test-media.ps1')
            Invoke-OpenPhotosCargo test @cargoOptions '--' --include-ignored --skip render_store_screens --test-threads=1
        } else {
            Invoke-OpenPhotosCargo test @cargoOptions
        }
    }

    Invoke-OpenPhotosCargo build --release @cargoOptions
    $info = (Invoke-OpenPhotosCargo metadata --format-version 1 @cargoOptions | Out-String) | ConvertFrom-Json
    $project = $info.packages | Where-Object name -eq 'openphotos'
    $source = Join-Path $info.target_directory 'release\openphotos.exe'
    $out = (New-Item -ItemType Directory -Force -Path 'dist').FullName
    $exe = Join-Path $out 'OpenPhotos.exe'
    Copy-Item -LiteralPath $source -Destination $exe -Force
    $header = [IO.File]::ReadAllBytes($exe)
    $pe = [BitConverter]::ToInt32($header,60)
    $arch = switch ([BitConverter]::ToUInt16($header,$pe+4)) {
        0x8664 {'x64'}
        0xaa64 {'arm64'}
        0x014c {'x86'}
        default { throw 'Unknown target architecture' }
    }

    # Include the terms shipped by the locked crates. Retain the Unicode
    # data license for unicode-ident even when selecting the MIT option.
    $deps = Invoke-OpenPhotosCargo tree --edges normal --prefix none --no-dedupe @cargoOptions |
        ForEach-Object { ($_ -split ' \(')[0] } | Sort-Object -Unique
    $terms = [Text.StringBuilder]::new()
    [void]$terms.AppendLine([IO.File]::ReadAllText((Join-Path $root 'LICENSE'))).AppendLine()
    [void]$terms.AppendLine('OpenPhotos - third-party Rust components')
    foreach ($p in ($info.packages | Sort-Object -Property name,version)) {
        $key = $p.name + ' v' + $p.version
        if ($p.name -eq 'openphotos' -or $key -notin $deps) { continue }
        $folder = Split-Path -Parent $p.manifest_path
        $files = Get-ChildItem -LiteralPath $folder -File |
            Where-Object Name -Match '^LICENSE(-MIT|-UNICODE)?(\.txt|\.md)?$'
        if (-not $files -or $p.license -notmatch 'MIT') { throw ('Review license for ' + $key) }
        [void]$terms.AppendLine().AppendLine(('=' * 70)).AppendLine($key)
        foreach ($file in $files) {
            [void]$terms.AppendLine().AppendLine([IO.File]::ReadAllText($file.FullName).Trim())
        }
    }
    $notices = Join-Path $out 'LICENCIAS.txt'
    [IO.File]::WriteAllText($notices, $terms.ToString(), [Text.Encoding]::UTF8)
    $credits = Join-Path $out 'CREDITOS.md'
    $guide = Join-Path $out 'GUIA.md'
    $privacy = Join-Path $out 'PRIVACIDAD.md'
    Copy-Item -LiteralPath 'docs\es-ES\privacy.md' -Destination $privacy -Force
    Copy-Item -LiteralPath 'docs\es-ES\photos.md' -Destination $credits -Force
    Copy-Item -LiteralPath 'docs\es-ES\guide.md' -Destination $guide -Force

    $build = Get-ChildItem -LiteralPath (Join-Path $info.target_directory 'release\build') -Directory -Filter 'openphotos-*' |
        ForEach-Object {Join-Path $_.FullName 'out\OpenPhotos-300.png'} |
        Where-Object { Test-Path -LiteralPath $_ } | Get-Item | Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if (-not $build) {throw 'Could not find the package icons'}
    Copy-Item -LiteralPath (Join-Path $build.DirectoryName 'openphotos.ico') -Destination $out -Force
    foreach ($px in 44,50,150,300) {
        Copy-Item -LiteralPath (Join-Path $build.DirectoryName "OpenPhotos-$px.png") -Destination $out -Force
    }

    $zip = Join-Path $out ('OpenPhotos-' + $project.version + '-windows-' + $arch + '.zip')
    Compress-Archive -LiteralPath $exe,$notices,$credits,$guide,$privacy -DestinationPath $zip -Force -CompressionLevel Optimal
    $hashes = Get-FileHash -LiteralPath $exe,$zip -Algorithm SHA256 |
        ForEach-Object { $_.Hash.ToLowerInvariant() + '  ' + [IO.Path]::GetFileName($_.Path) }
    Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding Ascii -Value $hashes
    Get-Item -LiteralPath $exe,$zip | Select-Object -Property FullName,Length
} finally {
    Pop-Location
}
