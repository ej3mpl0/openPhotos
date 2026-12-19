# Prueba el visor en una ventana separada sin enviar pulsaciones al escritorio.
# .\tools\probe.ps1 -Media .\assets\braies.jpg -Steps 'wait:400;shot:foto;key:right;wait:900;shot:segunda'
param(
    [string] $Media,
    [string] $Steps = 'wait:800;shot:inicio',
    [string] $Exe = 'target\release\openphotos.exe',
    [string] $OutDir = '.local\probe',
    [string] $Profile,
    [int] $Width = 1260,
    [int] $Height = 840
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('OpenPhotosProbe' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class OpenPhotosProbe {
    public delegate bool EnumCallback(IntPtr hwnd,IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumCallback callback,IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd,StringBuilder buffer,int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd,StringBuilder buffer,int n);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd,IntPtr after,int x,int y,int w,int h,uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr hwnd,int cmd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd,out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    public struct RECT {public int Left,Top,Right,Bottom;}
    public static IntPtr Handle(int id) {
        IntPtr found=IntPtr.Zero;
        EnumWindows(delegate(IntPtr h,IntPtr d) {
            uint p;
            GetWindowThreadProcessId(h,out p);
            if(p==id) {
                var b=new StringBuilder(128);GetClassName(h,b,b.Capacity);
                if (b.ToString()=="OpenPhotos.Viewer.1") {found=h;return false;}
            }
            return true;
        },IntPtr.Zero);
        return found;
    }
    public static string Title(IntPtr h) {
        var b=new StringBuilder(1024);
        GetWindowText(h,b,b.Capacity);
        return b.ToString();
    }
}
"@
}
$dir = (New-Item -ItemType Directory -Force -Path $OutDir).FullName
if (-not $Profile) { $Profile = Join-Path $dir ('profile-' + [Guid]::NewGuid().ToString('N')) }
$profileDir = (New-Item -ItemType Directory -Force -Path $Profile).FullName
$settings = Join-Path $profileDir 'openphotos.ini'
if (-not (Test-Path -LiteralPath $settings)) { Set-Content -LiteralPath $settings -Encoding Ascii -Value "muted=1" }
$oldHome = $env:OPENPHOTOS_HOME
$oldTrace = $env:OPENPHOTOS_TRACE
$env:OPENPHOTOS_HOME = $profileDir
$traceFile = Join-Path $profileDir ('trace-' + [DateTime]::Now.Ticks + '.txt')
$env:OPENPHOTOS_TRACE = $traceFile
$oldDpi = [OpenPhotosProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
$proc = $null
$handle = [IntPtr]::Zero
function Set-ProbeWindowSize([int]$w,[int]$h) {
    [void][OpenPhotosProbe]::SetWindowPos($handle,[IntPtr]1,-9000,20,$w,$h,0x0050)
}
function Send-ProbeMessage([uint32]$message,[int]$a,[int]$b) {
    [void][OpenPhotosProbe]::PostMessage($handle,$message,[IntPtr]$a,[IntPtr]$b)
}
function Get-ProbeScreenshot([string]$name) {
    if ($name -notmatch '^[a-zA-Z0-9_-]+$') { throw 'Nombre de captura no valido' }
    $r=New-Object OpenPhotosProbe+RECT
    [void][OpenPhotosProbe]::GetWindowRect($handle,[ref]$r)
    $img=New-Object System.Drawing.Bitmap(($r.Right-$r.Left),($r.Bottom-$r.Top))
    $g=[System.Drawing.Graphics]::FromImage($img)
    $dc=$g.GetHdc()
    try {
        if (-not [OpenPhotosProbe]::PrintWindow($handle,$dc,2)) {throw 'No se pudo capturar la ventana'}
    } finally { $g.ReleaseHdc($dc);$g.Dispose() }
    $img.Save((Join-Path $dir "$name.png"),[System.Drawing.Imaging.ImageFormat]::Png)
    $img.Dispose()
    $proc.Refresh()
    '{0}  {1}  WS {2:F1} MiB   Private {3:F1} MiB   Peak {4:F1} MiB' -f $name, [OpenPhotosProbe]::Title($handle), ($proc.WorkingSet64/1MB), ($proc.PrivateMemorySize64/1MB), ($proc.PeakWorkingSet64/1MB)
}
try {
    $arguments = '--new-window'
    if ($Media) { $arguments += ' "' + (Resolve-Path -LiteralPath $Media).Path + '"' }
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath (Resolve-Path -LiteralPath $Exe).Path -ArgumentList $arguments -WindowStyle Hidden -PassThru
    while ($watch.ElapsedMilliseconds -lt 6000 -and -not $proc.HasExited) {
        $handle = [OpenPhotosProbe]::Handle($proc.Id)
        if ($handle -ne [IntPtr]::Zero -and (Test-Path -LiteralPath $traceFile) -and (Select-String -Quiet -LiteralPath $traceFile -Pattern 'window shown')) { break }
        Start-Sleep -Milliseconds 15
    }
    if ($handle -eq [IntPtr]::Zero -or $proc.HasExited) { throw 'OpenPhotos no pudo iniciar' }
    Set-ProbeWindowSize $Width $Height
    $keys=@{ right=39; left=37; up=38; down=40; home=36; end=35; space=32; enter=13; esc=27; f1=112; f2=113; f5=116; f11=122; plus=187; minus=189; tab=9; back=8; apps=93 }
    foreach ($step in $Steps.Split(';')) {
        $op,$param=$step.Trim().Split(':',2)
        switch ($op) {
            'wait' { Start-Sleep -Milliseconds ([int]$param) }
            'shot' { Get-ProbeScreenshot $param }
            'key' {
                $k=$keys[$param]
                if (-not $k -and $param.Length -eq 1) { $k=[int][char]$param.ToUpperInvariant() }
                if (-not $k) {throw "Tecla desconocida $param"}
                Send-ProbeMessage 0x100 $k 1
                Send-ProbeMessage 0x101 $k (-1073741823)
            }
            'size' { $x,$y=$param.Split(','); Set-ProbeWindowSize $x $y }
            'minimize' { [void][OpenPhotosProbe]::ShowWindowAsync($handle,7) }
            'restore' { [void][OpenPhotosProbe]::ShowWindowAsync($handle,4) }
            { $_ -in 'move','down','up','click','context','double' } {
                $x,$y=$param.Split(',')
                $point=([int]$y -shl 16) -bor [int]$x
                Send-ProbeMessage 0x200 0 $point
                if ($op -in 'click','down','double') { Send-ProbeMessage 0x201 1 $point }
                if ($op -in 'click','up','double') { Send-ProbeMessage 0x202 0 $point }
                if ($op -eq 'double') { Send-ProbeMessage 0x203 1 $point; Send-ProbeMessage 0x202 0 $point }
                if ($op -eq 'context') { Send-ProbeMessage 0x205 0 $point }
            }
            'cpu' {
                $proc.Refresh()
                $before=$proc.TotalProcessorTime.TotalMilliseconds
                $clock=[Diagnostics.Stopwatch]::StartNew()
                Start-Sleep -Milliseconds ([int]$param)
                $proc.Refresh()
                $ms=$proc.TotalProcessorTime.TotalMilliseconds-$before
                'CPU {0:F2} ms / {1} ms ({2:F2}% de un nucleo)' -f $ms, $clock.ElapsedMilliseconds, (100*$ms/$clock.ElapsedMilliseconds)
            }
            default { throw "Operacion desconocida $op" }
        }
        if ($proc.HasExited) {throw "OpenPhotos termino durante $step"}
    }
} finally {
    if ($proc -and -not $proc.HasExited) {
        if ($handle -ne [IntPtr]::Zero) { Send-ProbeMessage 0x10 0 0 }
        if (-not $proc.WaitForExit(3500)) { $proc.Kill(); Write-Warning 'OpenPhotos no cerro a tiempo' }
    }
    if (Test-Path -LiteralPath $traceFile) { Get-Content -LiteralPath $traceFile }
    $env:OPENPHOTOS_HOME=$oldHome
    $env:OPENPHOTOS_TRACE=$oldTrace
    [void][OpenPhotosProbe]::SetThreadDpiAwarenessContext($oldDpi)
}
