// PowerShell test helper only. Both viewers use the same external pixel check.
// Never read the desktop, send global input, or close a pre-existing window.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Threading;

public static class ViewerBenchmark
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ShellInfo {
        public int size, mask;
        public IntPtr owner;
        public string verb, file, parameters, directory;
        public int show;
        public IntPtr instance, itemList;
        public string progId;
        public IntPtr key;
        public uint hotKey;
        public IntPtr icon, process;
    }
    [DllImport("shell32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern bool ShellExecuteEx(ref ShellInfo info);
    [DllImport("kernel32.dll")] static extern int GetProcessId(IntPtr handle);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    static int Activate(string progId, string path)
    {
        // SEE_MASK_CLASSNAME selects the installed Photos handler without
        // making any changes to the user's default file associations.
        ShellInfo info=new ShellInfo();
        info.size=Marshal.SizeOf(info);
        info.mask=0x1 | 0x40 | 0x100 | 0x400;
        info.progId=progId;
        info.file=path;
        info.verb="open";
        info.show=4;
        if(!ShellExecuteEx(ref info)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        if(info.process==IntPtr.Zero) return -1;
        try {return GetProcessId(info.process);} finally {CloseHandle(info.process);}
    }

    delegate bool Callback(IntPtr window,IntPtr arg);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out int pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window,IntPtr dc,uint flags);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window,out Bounds rect);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window,IntPtr z,int x,int y,int w,int h,uint flags);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr process,out ulong cycles);

    struct Bounds {
        public int Left,Top,Right,Bottom;
        public int Width { get {return Right-Left;} }
        public int Height { get {return Bottom-Top;} }
    }

    public sealed class Sample {
        public double WindowMs,ImageMs,WorkingMiB,PrivateMiB,PeakWorkingMiB,CpuMs,IntervalMs,CpuCorePercent;
        public long Cycles;
        public int Width,Height;
        internal int Pid;
        public bool Prelaunched,VideoAdvanced;
    }

    static int Owner(IntPtr h) {
        int pid; GetWindowThreadProcessId(h,out pid); return pid;
    }

    static IntPtr Find(HashSet<int> ids, bool visibleOnly) {
        var found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h,IntPtr unused) {
            if (!ids.Contains(Owner(h)) || (visibleOnly && !IsWindowVisible(h))) return true;
            Bounds b;
            if (!GetWindowRect(h,out b) || b.Width<450 || b.Height<300) return true;
            found=h;
            return false;
        },IntPtr.Zero);
        return found;
    }

    static HashSet<int> PhotosProcesses() {
        var ids = new HashSet<int>();
        foreach(var p in Process.GetProcessesByName("Photos")) using(p) { ids.Add(p.Id); }
        return ids;
    }

    // Cyan and red panels meet at the centre of every fixture. The sample
    // positions tolerate letterboxing and slightly different native chrome.
    static bool ContainsTarget(Bitmap frame,bool later) {
        for(int y=frame.Height/2-60;y<=frame.Height/2+60;y+=20) {
            int x=frame.Width/2;
            Color a=frame.GetPixel(x-32,y), b=frame.GetPixel(x+32,y);
            if (a.R<80 && a.G>165 && a.B>165 && b.R>165 && b.G<80 && b.B<80) return true;
            if (later && a.R<80 && a.G>165 && a.B<80 && b.R>165 && b.G<80 && b.B<80) return true;
        }
        return false;
    }

    static double MiB(long bytes) { return Math.Round(bytes/1048576.0,2); }
    static double Time(Stopwatch sw) { return Math.Round(sw.Elapsed.TotalMilliseconds,2); }

    public static Sample Run(string exe,string progId,string path,string profile,int settleMs,int sampleMs,string capture)
    {
        bool microsoft=!String.IsNullOrEmpty(progId);
        HashSet<int> existing=microsoft ? PhotosProcesses() : new HashSet<int>();
        if (microsoft && Find(existing,true)!=IntPtr.Zero)
            throw new InvalidOperationException("Close Microsoft Photos before running the benchmark.");
        var ids=new HashSet<int>(existing);
        var result=new Sample();
        IntPtr h=IntPtr.Zero;
        var dpi=SetThreadDpiAwarenessContext(new IntPtr(-4));
        Process launched=null;
        bool confirmed=false;
        try {
            var psi = new ProcessStartInfo(exe,"--new-window \""+path+"\"");
            psi.UseShellExecute=false;
            psi.CreateNoWindow=true;
            psi.WindowStyle=ProcessWindowStyle.Hidden;
            psi.EnvironmentVariables["OPENPHOTOS_HOME"]=profile;
            psi.EnvironmentVariables.Remove("OPENPHOTOS_TRACE");
            psi.EnvironmentVariables.Remove("OPENPHOTOS_SOFTWARE");
            using(var bitmap=new Bitmap(1260,840,PixelFormat.Format32bppRgb))
            using(var g=Graphics.FromImage(bitmap)) {
                var timer=Stopwatch.StartNew();
                if (microsoft) { ids.Add(Activate(progId,path)); }
                else { launched=Process.Start(psi); ids.Add(launched.Id); }
                long refresh=0;
                while (timer.ElapsedMilliseconds<15000) {
                    if (h==IntPtr.Zero) {
                        h=Find(ids,microsoft);
                        if (h==IntPtr.Zero && microsoft && timer.ElapsedMilliseconds>=refresh) {
                            ids.UnionWith(PhotosProcesses());
                            refresh=timer.ElapsedMilliseconds+80;
                        }
                        if (h==IntPtr.Zero) {Thread.Sleep(2);continue;}
                        result.Pid=Owner(h);
                        result.Prelaunched=existing.Contains(result.Pid);
                        result.WindowMs=Time(timer);
                    }
                    if (!IsWindow(h) || Owner(h)!=result.Pid) throw new Exception("Viewer closed before presenting the image");
                    Bounds b;
                    GetWindowRect(h,out b);
                    if (b.Left!=-9000 || b.Width!=1260 || b.Height!=840 || !IsWindowVisible(h)) {
                        SetWindowPos(h,new IntPtr(1),-9000,20,1260,840,0x0050);
                    }
                    IntPtr dc=g.GetHdc();
                    bool ok;
                    try {ok=PrintWindow(h,dc,2);} finally {g.ReleaseHdc(dc);}
                    if (ok && ContainsTarget(bitmap,false)) {
                        result.ImageMs=Time(timer);
                        confirmed=true;
                        break;
                    }
                    Thread.Sleep(6);
                }
                if (!String.IsNullOrEmpty(capture)) bitmap.Save(capture,ImageFormat.Png);
                if (!confirmed) throw new TimeoutException("Did not detect the reference pixels in the viewer. No result recorded.");
            }
            Thread.Sleep(settleMs);
            GetSize(h,result);
            using(var proc=Process.GetProcessById(result.Pid)) {
                proc.Refresh();
                result.WorkingMiB=MiB(proc.WorkingSet64);
                result.PrivateMiB=MiB(proc.PrivateMemorySize64);
                result.PeakWorkingMiB=MiB(proc.PeakWorkingSet64);
                ulong start,end;
                if (!QueryProcessCycleTime(proc.Handle,out start)) throw new Exception("Could not read process clock");
                var cpu=proc.TotalProcessorTime;
                var clock=Stopwatch.StartNew();
                Thread.Sleep(sampleMs);
                proc.Refresh();
                result.CpuMs=Math.Round((proc.TotalProcessorTime-cpu).TotalMilliseconds,3);
                result.IntervalMs=Time(clock);
                QueryProcessCycleTime(proc.Handle,out end);
                result.Cycles=(long)(end-start);
                result.CpuCorePercent=Math.Round(100.0*result.CpuMs/result.IntervalMs,3);
            }
            if (path.EndsWith(".mp4",StringComparison.OrdinalIgnoreCase)) {
                using(var bitmap=new Bitmap(1260,840,PixelFormat.Format32bppRgb))
                using(var g=Graphics.FromImage(bitmap)) {
                    IntPtr dc=g.GetHdc();
                    try {PrintWindow(h,dc,2);} finally {g.ReleaseHdc(dc);}
                    result.VideoAdvanced=ContainsTarget(bitmap,true) && !ContainsTarget(bitmap,false);
                    if (!String.IsNullOrEmpty(capture)) bitmap.Save(capture+".end.png",ImageFormat.Png);
                }
            }
            return result;
        } finally {
            if (h!=IntPtr.Zero && IsWindow(h) && Owner(h)==result.Pid && (confirmed || !microsoft)) {
                PostMessage(h,0x10,IntPtr.Zero,IntPtr.Zero);
                for (int i=0;i<200 && IsWindow(h);++i) Thread.Sleep(10);
            }
            if (launched!=null) launched.Dispose();
            SetThreadDpiAwarenessContext(dpi);
        }
    }

    static void GetSize(IntPtr h,Sample sample) {
        Bounds b;
        if (!GetWindowRect(h,out b)) throw new Exception("Viewer was closed during sampling");
        sample.Width=b.Width;
        sample.Height=b.Height;
    }
}
