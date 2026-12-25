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

# One GOP with red, green and blue seconds. A display matrix turns the yellow
# bar at the left into the bottom edge, as in portrait phone recordings.
$bars = 'color=c=red:size=960x540:rate=30:d=1[r];color=c=lime:size=960x540:rate=30:d=1[g];color=c=blue:size=960x540:rate=30:d=1[b];[r][g][b]concat=n=3:v=1:a=0,drawbox=x=0:y=0:w=120:h=ih:color=yellow:t=fill'
& $ffmpeg -v error -nostdin -y -f lavfi -i $bars -c:v libx264 -g 90 -sc_threshold 0 -threads 3 -pix_fmt yuv420p -an (Join-Path $media '07_bars.mp4')
if ($LASTEXITCODE -ne 0) {throw 'Could not generate the color test clip'}
& $ffmpeg -v error -nostdin -y -display_rotation:v:0 90 -i (Join-Path $media '07_bars.mp4') -c copy (Join-Path $media '08_portrait.mp4')
if ($LASTEXITCODE -ne 0) {throw 'Could not generate the portrait test clip'}

# Exercise timeline cells that have to share a frame, and the seek path for a
# recording longer than two minutes. Small frames keep both fixtures cheap.
& $ffmpeg -v error -nostdin -y -f lavfi -i 'color=c=lime:size=320x180:rate=30:d=0.1' -c:v libx264 -pix_fmt yuv420p -an (Join-Path $media '09_short.mp4')
if ($LASTEXITCODE -ne 0) {throw 'Could not generate the three-frame test clip'}
$sections = 'color=c=red:size=320x180:rate=4:d=50[r];color=c=lime:size=320x180:rate=4:d=40[g];color=c=blue:size=320x180:rate=4:d=50[b];[r][g][b]concat=n=3:v=1:a=0'
& $ffmpeg -v error -nostdin -y -f lavfi -i $sections -c:v libx264 -g 4 -sc_threshold 0 -threads 3 -pix_fmt yuv420p -an (Join-Path $media '10_long.mp4')
if ($LASTEXITCODE -ne 0) {throw 'Could not generate the long test clip'}
$fast = 'color=c=red:size=320x180:rate=60:d=10[r];color=c=lime:size=320x180:rate=60:d=8[g];color=c=blue:size=320x180:rate=60:d=10[b];[r][g][b]concat=n=3:v=1:a=0'
& $ffmpeg -v error -nostdin -y -f lavfi -i $fast -c:v libx264 -g 60 -sc_threshold 0 -threads 3 -pix_fmt yuv420p -an (Join-Path $media '11_fast.mp4')
if ($LASTEXITCODE -ne 0) {throw 'Could not generate the high frame rate test clip'}
