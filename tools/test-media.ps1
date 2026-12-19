# Rebuild the synthetic inputs for the desktop video tests.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$media = (New-Item -ItemType Directory -Force -Path (Join-Path $root 'target\test-media')).FullName
$ffmpeg = (Get-Command ffmpeg -CommandType Application | Select-Object -First 1).Source

function New-OpenPhotosClip([string]$name, [string]$size, [bool]$audio) {
    $cmd = @('-nostdin','-v','error','-y','-f','lavfi','-i',('testsrc2=size='+$size+':rate=30'))
    if ($audio) {
        $cmd += @('-f','lavfi','-i','sine=frequency=440:sample_rate=44100','-c:a','aac','-c:v','libx264','-preset','veryfast','-crf','24')
    } else {
        $cmd += @('-an','-c:v','wmv2','-b:v','1200k')
    }
    $cmd += @('-pix_fmt','yuv420p','-t','4','-threads','3',(Join-Path $media $name))
    & $ffmpeg @cmd
    if ($LASTEXITCODE -ne 0) {throw "Could not generate $name"}
}
New-OpenPhotosClip '02_video.mp4' '1280x720' $true
New-OpenPhotosClip '04_vertical.mp4' '720x1280' $true
New-OpenPhotosClip '05_video.wmv' '960x540' $false
[IO.File]::WriteAllText((Join-Path $media '06_corrupto.mp4'), 'Invalid MP4 test input')
