# Summarise only matched runs after warm-up. No application is launched.
[CmdletBinding()]
param(
    [string]$Path = (Join-Path $PSScriptRoot '..\docs\benchmarks\windows-11.json'),
    [string[]]$Cases,
    [string]$Exe
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$report = Get-Content -Raw -LiteralPath $Path -Encoding UTF8 | ConvertFrom-Json
if ($Exe -and (Get-FileHash -LiteralPath $Exe).Hash -ne $report.exeSha256) {
    throw 'The executable does not match the measured build'
}
function Get-OpenPhotosMedian([object[]]$Numbers) {
    $values = @($Numbers | Sort-Object)
    $middle = [int][Math]::Floor($values.Count / 2)
    if ($values.Count % 2 -eq 1) { return $values[$middle] }
    ($values[$middle-1] + $values[$middle]) / 2.0
}
$players = @('OpenPhotos')
if ($report.microsoftPhotos) { $players += 'Microsoft.Windows.Photos' }
foreach ($fixture in $report.fixtures) {
    $id = $fixture.id
    if ($Cases -and $id -notin $Cases) {continue}
    $groups = $report.samples | Where-Object { $_.case -eq $id -and $_.run -gt 0 } | Group-Object run
    $matched = @(
        foreach ($g in $groups) {
            $entries = $g.Group
            $valid = $entries.Count -eq $players.Count
            foreach ($player in $players) {
                if (@($entries | Where-Object player -eq $player).Count -ne 1) { $valid = $false }
            }
            foreach ($sample in $entries) {
                $m = $sample.metrics
                if ($m.ImageMs -le 0 -or $m.Width -ne 1260 -or $m.Height -ne 840 -or
                    ($id -eq 'video' -and -not $m.VideoAdvanced)) { $valid = $false }
            }
            if ($valid) { $entries } else { Write-Warning "Excluded incomplete or invalid run $id #$($g.Name)" }
        }
    )
    if (-not $matched.Count) {continue}
    foreach ($player in $players) {
        $rows = @($matched | Where-Object player -eq $player | ForEach-Object { $_.metrics })
        $range = $rows | Measure-Object ImageMs -Minimum -Maximum
        [pscustomobject]@{
            Case=$id; Player=$player; N=$rows.Count
            ImageMs=(Get-OpenPhotosMedian $rows.ImageMs)
            WorkingMiB=(Get-OpenPhotosMedian $rows.WorkingMiB)
            PrivateMiB=(Get-OpenPhotosMedian $rows.PrivateMiB)
            CpuCorePercent=(Get-OpenPhotosMedian $rows.CpuCorePercent)
            MinMs=$range.Minimum; MaxMs=$range.Maximum
            Prelaunched=@($rows | Where-Object Prelaunched).Count
        }
    }
}
