# Feed a curated folder into the off-screen renderer. Compare uses the next photo in the folder.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Cover,
    [Parameter(Mandatory)][string]$Compare,
    [Parameter(Mandatory)][string]$Crop,
    [Parameter(Mandatory)][string]$Video,
    [string]$OutDir,
    [switch]$CheckLayouts,
    [switch]$Offline
)
$ErrorActionPreference='Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) { $OutDir = Join-Path $root ('.local\shots-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
$folder = (New-Item -ItemType Directory -Path $OutDir).FullName
if ($CheckLayouts) { New-Item -ItemType Directory -Path (Join-Path $folder 'layouts') | Out-Null }
$files = @($Cover,$Compare,$Crop,$Video | ForEach-Object { (Resolve-Path -LiteralPath $_).Path })
[IO.File]::WriteAllLines((Join-Path $folder 'files.txt'), [string[]]$files, [Text.UTF8Encoding]::new($false))
$oldHome = $env:OPENPHOTOS_HOME
$oldShots = $env:OPENPHOTOS_SHOTS
Push-Location -LiteralPath $root
try {
    $env:OPENPHOTOS_SHOTS=$folder
    $env:OPENPHOTOS_HOME=Join-Path $folder 'profile'
    $extra = @()
    if ($Offline) { $extra += '--offline' }
    & cargo test --locked @extra render_store_screens -- --ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) {throw 'Could not render the interface'}
    Get-ChildItem -LiteralPath $folder -Filter '*.png' | Select-Object Name,Length
} finally {
    $env:OPENPHOTOS_HOME=$oldHome
    $env:OPENPHOTOS_SHOTS=$oldShots
    Pop-Location
}
