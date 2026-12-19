# Windows SDK, PowerShell 5.1 or later. No certificate, registration or installation.
[CmdletBinding()]
param(
    [string]$Identity,
    [string]$SdkBin
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
if (-not $Identity) { $Identity = Join-Path $root '.local\store-identity.json' }
if (-not (Test-Path -LiteralPath $Identity -PathType Leaf)) {
    throw 'Missing Partner Center JSON. See store/README.md for the required fields.'
}
$identityData = Get-Content -Raw -Encoding UTF8 -LiteralPath $Identity | ConvertFrom-Json
foreach ($field in 'name','publisher','publisherDisplayName','displayName','familyName') {
    if ([string]::IsNullOrWhiteSpace($identityData.$field) -or $identityData.$field.Trim() -cne $identityData.$field) {
        throw "Missing or invalid identity field $field"
    }
}
if (-not ('OpenPhotosIdentity' -as [type])) {
    Add-Type -Path (Join-Path $PSScriptRoot 'PackageIdentity.cs')
}
$family = [OpenPhotosIdentity]::Family($identityData.name, $identityData.publisher)
if ($family -cne $identityData.familyName) { throw 'Package family does not match Partner Center' }
if ($identityData.PSObject.Properties['sid'] -and [OpenPhotosIdentity]::Sid($family) -cne $identityData.sid) {
    throw 'Package SID does not match Partner Center'
}
if (-not $SdkBin) {
    $kits = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
    $SdkBin = Get-ChildItem -LiteralPath (Join-Path $kits 'bin') -Directory |
        Where-Object { $_.Name -match '^10\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64' } |
        Where-Object { Test-Path -LiteralPath (Join-Path $_ 'MakeAppx.exe') } |
        Select-Object -First 1
}
if (-not $SdkBin) {throw 'Install a Windows 10 or 11 SDK with MakeAppx.exe'}
$makeAppx = (Resolve-Path -LiteralPath (Join-Path $SdkBin 'MakeAppx.exe')).Path
$exe = Join-Path $dist 'OpenPhotos.exe'
$pe = [IO.File]::ReadAllBytes($exe)
if ([BitConverter]::ToUInt16($pe, [BitConverter]::ToInt32($pe,60)+4) -ne 0x8664) {
    throw 'This manifest requires the Windows x64 build'
}
$release = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
if ($release -notmatch '^[1-9]\d*\.\d+\.\d+$') { throw 'Expected release version x.y.z' }
$version = $release + '.0'
$manifest = [xml][IO.File]::ReadAllText((Join-Path $root 'store\AppxManifest.xml'))
$manifest.Package.Identity.SetAttribute('Name',$identityData.name)
$manifest.Package.Identity.SetAttribute('Publisher',$identityData.publisher)
$manifest.Package.Identity.SetAttribute('Version',$version)
$manifest.Package.Properties.DisplayName = $identityData.displayName
$manifest.Package.Properties.PublisherDisplayName = $identityData.publisherDisplayName
$uap = $manifest.DocumentElement.GetNamespaceOfPrefix('uap')
$manifest.GetElementsByTagName('VisualElements',$uap)[0].SetAttribute('DisplayName',$identityData.displayName)
$catalog = [IO.File]::ReadAllText((Join-Path $root 'src\catalog.rs'))
$names = @{openphotosimages='PHOTO'; openphotosvideos='VIDEO'}
$associations = $manifest.GetElementsByTagName('FileTypeAssociation',$uap)
if ($associations.Count -ne $names.Count) { throw 'Unexpected association groups' }
foreach ($group in $associations) {
    $constant = $names[$group.GetAttribute('Name')]
    $body = [regex]::Match($catalog, "(?s)pub const $constant\:[^=]+=\s*&\[(.*?)\];").Groups[1].Value
    $exts = [regex]::Matches($body, '"([a-z0-9]+)"')
    if (-not $exts.Count) { throw "No extensions in $constant" }
    $types = $group.GetElementsByTagName('SupportedFileTypes',$uap)[0]
    foreach ($extension in $exts) {
        $element = $manifest.CreateElement('uap','FileType',$uap)
        $element.InnerText = '.' + $extension.Groups[1].Value
        [void]$types.AppendChild($element)
    }
}
$work = Join-Path $root ('.local\msix-' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $work 'source'
$extract = Join-Path $work 'unpacked'
$images = (New-Item -ItemType Directory -Path (Join-Path $stage 'Assets') -Force).FullName
$output = (New-Item -ItemType Directory -Force -Path (Join-Path $dist 'store')).FullName
$filename = 'OpenPhotos-' + $version + '-x64.msix'
$package = Join-Path $work $filename
$manifest.Save((Join-Path $stage 'AppxManifest.xml'))
foreach ($file in 'OpenPhotos.exe','LICENCIAS.txt','CREDITOS.md','GUIA.md','PRIVACIDAD.md') {
    Copy-Item -LiteralPath (Join-Path $dist $file) -Destination $stage
}
$icons = @{'StoreLogo'=50; 'Square44x44Logo'=44; 'Square150x150Logo'=150}
foreach ($key in $icons.Keys) {
    Copy-Item -LiteralPath (Join-Path $dist ('OpenPhotos-'+$icons[$key]+'.png')) -Destination (Join-Path $images ($key+'.png'))
}
& $makeAppx pack /d $stage /p $package /h SHA256 /o
if ($LASTEXITCODE -ne 0) {throw 'MakeAppx pack failed'}
& $makeAppx unpack /p $package /d $extract /o
if ($LASTEXITCODE -ne 0) {throw 'MakeAppx unpack failed'}
foreach ($file in (Get-ChildItem -LiteralPath $stage -File -Recurse)) {
    $copy = Join-Path $extract $file.FullName.Substring($stage.Length + 1)
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -cne (Get-FileHash -LiteralPath $copy).Hash) {
        throw "Bad file in MSIX: $($file.Name)"
    }
}
$final = Join-Path $output $filename
Copy-Item -LiteralPath $package -Destination $final -Force
$hash = (Get-FileHash -LiteralPath $final).Hash.ToLowerInvariant()
Set-Content -LiteralPath ($final + '.sha256') -Encoding Ascii -Value ($hash + '  ' + $filename)
Copy-Item -LiteralPath (Join-Path $dist 'OpenPhotos-300.png') -Destination $output -Force
[pscustomobject]@{
    File=$final; Version=$version; Family=$family; DisplayName=$identityData.displayName
    Extensions=$manifest.GetElementsByTagName('FileType',$uap).Count; SHA256=$hash
}
