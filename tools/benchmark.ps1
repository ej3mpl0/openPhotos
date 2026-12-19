# Windows PowerShell 5.1. Installs nothing and does not change file handlers.
# Close Microsoft Photos before running. Requires ffmpeg on PATH for fixtures.
[CmdletBinding()]
param(
    [ValidateRange(1,50)][int]$Runs=7,
    [ValidateRange(500,5000)][int]$SettleMs=2000,
    [ValidateRange(1000,8000)][int]$SampleMs=3000,
    [string]$Exe='dist\OpenPhotos.exe',
    [string]$OutDir,
    [switch]$OpenPhotosOnly,
    [switch]$Capture,
    [ValidateSet('jpeg2','jpeg24','jpeg108','png8','video')][string[]]$Cases=@('jpeg2','jpeg24','jpeg108','png8','video')
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
Write-Warning 'This interactive test repeatedly opens and closes viewer windows. Run it on an idle desktop. Ctrl+C stops the series.'
$root=Split-Path -Parent $PSScriptRoot
$exePath=(Resolve-Path -LiteralPath $Exe).Path
if (-not $OutDir) {
    $OutDir=Join-Path $root ('.local\bench-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
}
$out=(New-Item -ItemType Directory -Path $OutDir).FullName
if (-not ('ViewerBenchmark' -as [type])) {
    Add-Type -Path (Join-Path $PSScriptRoot 'ViewerBenchmark.cs') -ReferencedAssemblies System.Drawing
}
$players=@('OpenPhotos')
$version=$null
$assoc=$null
if (-not $OpenPhotosOnly) {
    $package=Get-AppxPackage -Name Microsoft.Windows.Photos
    if (-not $package) {throw 'Microsoft.Windows.Photos is missing. To measure only OpenPhotos add -OpenPhotosOnly.'}
    $name=$package.PackageFullName
    $version=$package.Version.ToString()
    $key="HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\$name\App\Capabilities\FileAssociations"
    $assoc=Get-ItemProperty -LiteralPath $key
    $players+='Microsoft.Windows.Photos'
}
$ffmpeg=(Get-Command ffmpeg -CommandType Application | Select-Object -First 1).Source
$inputPhoto=Join-Path $root 'assets\braies.jpg'

function New-OpenPhotosFixture([string]$label,[int]$width,[int]$height,[string]$ext) {
    $folder=(New-Item -ItemType Directory -Path (Join-Path $out $label)).FullName
    $dest=Join-Path $folder ("OpenPhotos-Benchmark-$label.$ext")
    $left='drawbox=x=iw*0.39:y=ih*0.38:w=iw*0.11:h=ih*0.24'
    $right='drawbox=x=iw*0.5:y=ih*0.38:w=iw*0.11:h=ih*0.24'
    $markers=$left+':color=cyan:t=fill,'+$right+':color=red:t=fill'
    $ffargs=@('-nostdin','-v','error','-filter_threads','1')
    if ($ext -eq 'mp4') {
        $filter=$markers+','+$left+":color=lime:t=fill:enable='gte(t,1.5)'"
        $ffargs+=@('-f','lavfi','-i','testsrc2=size=1280x720:rate=30','-t','18','-an','-vf',$filter,'-c:v','libx264','-preset','veryfast','-crf','20','-threads','1','-pix_fmt','yuv420p','-movflags','+faststart')
    } else {
        $filter="scale=$width" + ':' + "$height" + ':force_original_aspect_ratio=increase:flags=bicubic,crop=' + $width + ':' + $height + ',setsar=1,noise=alls=6:all_seed=577,' + $markers
        $ffargs+=@('-i',$inputPhoto,'-vf',$filter,'-frames:v','1','-threads','1')
        if ($ext -eq 'jpg') { $ffargs+=@('-pix_fmt','yuvj420p','-q:v','3') }
    }
    & $ffmpeg @ffargs $dest
    if ($LASTEXITCODE -ne 0) {throw "Could not generate $dest"}
    $file=Get-Item -LiteralPath $dest
    [pscustomobject]@{
        id=$label; width=$width; height=$height; ext=$ext; bytes=$file.Length
        sha256=(Get-FileHash -LiteralPath $dest).Hash.ToLowerInvariant()
    }
}

$stimuli=@(
    if ('jpeg2' -in $Cases) {New-OpenPhotosFixture jpeg2 1920 1080 jpg}
    if ('jpeg24' -in $Cases) {New-OpenPhotosFixture jpeg24 6000 4000 jpg}
    if ('jpeg108' -in $Cases) {New-OpenPhotosFixture jpeg108 12000 9000 jpg}
    if ('png8' -in $Cases) {New-OpenPhotosFixture png8 3840 2160 png}
    if ('video' -in $Cases) {New-OpenPhotosFixture video 1280 720 mp4}
)
$system=Get-CimInstance Win32_OperatingSystem
$report=[ordered]@{
    utc=[DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    windows=$system.Caption; build=$system.BuildNumber
    cpu=(Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
    ramGiB=[Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB)
    gpu=@((Get-CimInstance Win32_VideoController).Name)
    ffmpeg=(& $ffmpeg -version | Select-Object -First 1)
    openPhotos=(Get-Item -LiteralPath $exePath).VersionInfo.ProductVersion
    exeSha256=(Get-FileHash -LiteralPath $exePath).Hash.ToLowerInvariant()
    microsoftPhotos=$version; repetitions=$Runs; warmups=1; settleMs=$SettleMs; intervalMs=$SampleMs
    fixtures=$stimuli; samples=@()
}
$json=Join-Path $out 'measurements.json'
Write-Host "Results in $json"
foreach ($case in $stimuli) {
    $file=Join-Path (Join-Path $out $case.id) ('OpenPhotos-Benchmark-'+$case.id+'.'+$case.ext)
    for ($i=0;$i -le $Runs;$i++) {
        $order=$players.Clone()
        if ($i % 2 -eq 0) { [array]::Reverse($order) }
        foreach ($app in $order) {
            $prog=''
            if ($app -ne 'OpenPhotos') {
                $prog=$assoc.('.'+$case.ext)
                if (-not $prog) {throw "No installed Photos handler for $($case.ext)"}
            }
            $profile=Join-Path $out ('empty-profile-'+$case.id+'-'+$i)
            $screenshot=''
            if ($i -eq 0 -and $Capture) { $screenshot=Join-Path $out ($case.id+'-'+$app+'.png') }
            $sample=[ViewerBenchmark]::Run($exePath,$prog,$file,$profile,$SettleMs,$SampleMs,$screenshot)
            if ($sample.Width -ne 1260 -or $sample.Height -ne 840) {throw 'Window size changed. Run again at 100% display scaling.'}
            if ($case.id -eq 'video' -and -not $sample.VideoAdvanced) {throw 'The video did not advance. This sample is invalid.'}
            $entry=[pscustomobject]@{case=$case.id; player=$app; run=$i; metrics=$sample}
            $report.samples+=$entry
            $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $json -Encoding UTF8
            '{0}  {1,2}  {2,-24}  {3,8:F2} ms  {4,7:F2} MiB WS  {5,7:F2} MiB private  {6,5:F2}% CPU  spare={7}  playing={8}' -f $case.id,$i,$app,$sample.ImageMs,$sample.WorkingMiB,$sample.PrivateMiB,$sample.CpuCorePercent,$sample.Prelaunched,$sample.VideoAdvanced
            Start-Sleep -Milliseconds 500
        }
    }
}
