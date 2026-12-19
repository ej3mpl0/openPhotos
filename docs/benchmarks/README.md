# OpenPhotos vs. Microsoft Photos

How long does it take to see the photo you just opened? How much memory does the viewer use once you stop interacting with it?

[Main run](windows-11.json) · [Pilot](pilot.json) · [Measurement code](../../tools/ViewerBenchmark.cs) · [Fixture generator](../../tools/benchmark.ps1) · [Median calculation](../../tools/results.ps1)

![Median time to visible image and resident memory](results.svg)

## Test system

Measured December 19, 2026 on Windows 11 Pro build 26300 with a Ryzen 7 7700X, 32 GiB of RAM and an NVIDIA GeForce RTX 3060. The comparison used OpenPhotos 1.0.0 x64 in release mode and **Microsoft Photos 2608.1401.21.0** (`Microsoft.Windows.Photos`, [Store product 9WZDNCRFJBH4](https://apps.microsoft.com/detail/9wzdncrfjbh4)). OneDrive Photos is a separate application.

The measured OpenPhotos executable is 1,522,176 bytes. Its SHA-256 is `bf839e814855acb3dc4ba80eb5d0cd6c243d6c4921f33a54d86bedc4964827e6`. A local build can have a different hash due to linker timestamps and debug identifiers.

## Results

The table shows medians across matched runs and the full observed range of time to first image. Both applications received the same files. CPU usage is a percentage of one logical processor.

| File | Viewer | n | Image visible, ms | Min–max, ms | Resident, MiB | Private, MiB | CPU, % |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| JPEG 1920 × 1080 | OpenPhotos | 7 | 89.18 | 82.08–106.88 | 40.24 | 14.60 | 0.00 |
|  | Microsoft | 7 | 313.88 | 281.77–454.26 | 176.66 | 153.44 | 1.04 |
| JPEG 6000 × 4000 | OpenPhotos | 7 | 102.98 | 85.32–119.96 | 41.03 | 15.39 | 0.00 |
|  | Microsoft | 7 | 284.65 | 268.53–300.89 | 185.09 | 198.16 | 1.04 |
| JPEG 12000 × 9000 | OpenPhotos | 7 | 167.30 | 163.47–184.13 | 43.88 | 16.11 | 0.00 |
|  | Microsoft | 7 | 282.14 | 241.05–350.05 | 197.77 | 339.05 | 0.52 |
| PNG 3840 × 2160 | OpenPhotos | 3 | 196.51 | 195.95–227.74 | 42.25 | 14.88 | 0.00 |
|  | Microsoft | 3 | 283.41 | 254.04–285.55 | 195.68 | 209.01 | 0.52 |

The main run stopped during the PNG test. The raw file retains three complete pairs and an unmatched fourth Microsoft reading. The summary skips the incomplete pair. The main run ended before the video test.

### Video pilot

The [pilot](pilot.json) used a silent 1280 × 720, 30 fps H.264 MP4. One measured run per app followed a warm-up, with a 1 s settling time and a 1.7 s sampling window. Changing color markers confirmed that both viewers advanced through the clip.

| Viewer | First frame, ms | Resident, MiB | Private, MiB | CPU, % | Process cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| OpenPhotos | 444.32 | 109.89 | 110.48 | 2.740 | 350,419,500 |
| Microsoft Photos | 611.25 | 237.50 | 196.00 | 2.755 | 223,785,000 |

**Both processes used 46.875 ms of CPU time.** OpenPhotos recorded more process cycles. Comparing playback efficiency requires longer runs, several repetitions, more codecs, multiple resolutions and audio tracks. The pilot JPEG readings are kept separate from the main run.

## Procedure

1. FFmpeg generates each file in its own folder. The JPEG and PNG files use a [photograph by Luca Bravo](../../assets/CREDITS.md), scaled and cropped with fixed-seed noise. The MP4 uses a test pattern. Two colored panels at the center distinguish rendered content from an empty window. The report includes the FFmpeg version, file sizes and SHA-256 checksums.
2. One warm-up per format and viewer is recorded as `run = 0` and excluded. Subsequent pairs alternate which app goes first. The OS file cache stays warm. All launches happen within one Windows session.
3. A high-resolution timer starts before activation. OpenPhotos uses `--new-window` with an empty temporary profile. Microsoft Photos uses `ShellExecuteEx` with the registered handler for the extension. Windows can reuse its prelaunched viewer. In all reported runs Microsoft reused an existing process and OpenPhotos started a new one. The `Prelaunched` flag records this difference.
4. Both windows are sized to 1260 × 840 physical pixels. An external process calls `PrintWindow` on the target window until it finds both reference colors. Polls are separated by a 6 ms sleep subject to Windows scheduling. `ImageMs` includes application activation and pixel detection overhead. `WindowMs` records when the window was found.
5. After 2 s the tool records the window owner’s working set (`WorkingSet64`) and committed private memory (`PrivateMemorySize64`). The working set includes shared resident pages. Private memory can include pages outside physical memory. These numbers must not be added together. The recorded peak covers the process lifetime, which can begin before the test.
6. The tool measures CPU time over the next 3 s and divides it by elapsed time. A 0.00% reading can hide activity below the counter resolution. The raw data also includes process cycles. For video a second pixel check confirms that the cyan marker changed to green after 1.5 s.

## Limits

- An early preview can satisfy the pixel test before the original is fully decoded. OpenPhotos requests additional detail on zoom.
- Both apps have the same outer window dimensions. Each viewer chooses its own layout, preview quality and image area. Activating a Store package and starting a portable executable follow different paths.
- Measurements cover the process that owns the viewer window. They exclude helper processes, services, video memory, power draw and the OS file cache.
- A photo scaled to 108 MP is only one workload. Camera RAW files, crowded directories and a freshly booted system can behave differently. These numbers describe one machine and these versions.

## Recalculate without launching either app

Run the following PowerShell commands from the repository root. The JSON files are included, so Microsoft Photos does not have to be installed.

```powershell
.\tools\results.ps1 | Format-Table -AutoSize
.\tools\results.ps1 -Path docs\benchmarks\pilot.json -Cases video | Format-Table -AutoSize
```

The warning about the unmatched fourth PNG run is expected. Add `-Exe .\dist\OpenPhotos.exe` to verify the hash of the downloaded binary.

## Run a new comparison

> **Interactive test.** This repeatedly opens and closes viewer windows. It can interrupt other work and add the synthetic files to Microsoft Photos history. Use an idle test desktop at 100% scaling and close Microsoft Photos before starting.

Requirements include Windows PowerShell, FFmpeg with the test filters and `libx264`, and a Microsoft Photos installation for the comparison. The script looks up the registered handler and leaves default associations unchanged.

```powershell
.\tools\build.ps1 -Test
.\tools\benchmark.ps1 -Runs 7 -Cases jpeg2,jpeg24,jpeg108 -OutDir .local\test-jpg
.\tools\benchmark.ps1 -Runs 3 -Cases png8 -OutDir .local\test-png
.\tools\benchmark.ps1 -Runs 1 -Cases video -SettleMs 1000 -SampleMs 1700 -OutDir .local\pilot-video
.\tools\results.ps1 -Path .local\test-jpg\measurements.json | Format-Table
```

Use `-OpenPhotosOnly` to measure just the local executable or `-Capture` to save warm-up screenshots. Choose a new output directory for each run.
