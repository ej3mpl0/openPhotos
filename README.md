<p align="center">
  <img src="docs/images/openphotos.png" alt="" width="92">
</p>

<h1 align="center">OpenPhotos</h1>

<p align="center">
  A lightweight photo and video viewer. Available for Windows, with macOS in development.<br>
  Browse a folder, compare shots, mark up a photo or trim a video. No library import required.
</p>

<p align="center">
  <a href="https://github.com/ej3mpl0/openPhotos/releases/download/v1.1.3/OpenPhotos-Setup-1.1.3-x64.exe"><strong>Download for Windows x64</strong></a>
  · <a href="https://github.com/ej3mpl0/openPhotos/releases/download/v1.1.3/OpenPhotos-1.1.3-windows-x64.zip">Portable ZIP</a>
  · <a href="docs/GUIDE.md">Keyboard shortcuts</a>
  · <a href="docs/benchmarks/README.md">Benchmarks</a>
  · <a href="#platforms">macOS development</a>
  · <a href="https://github.com/ej3mpl0/openPhotos/releases">Releases</a>
</p>

![OpenPhotos displaying Lake Braies with a filmstrip of the current folder](docs/images/01-viewer.jpg)

**[New in 1.1.3](docs/releases/1.1.3.md)** · Press **F11** to see just the video. Move your mouse to bring up the floating playback controls.

## Platforms

| Platform | Status | Where to start |
| --- | --- | --- |
| Windows x64 | Stable · 1.1.3 | [Release and downloads](https://github.com/ej3mpl0/openPhotos/releases/tag/v1.1.3) · [Build on Windows](#build-and-contribute) |
| macOS · Apple Silicon | In development · arm64 | [Mac port](https://github.com/ej3mpl0/openPhotos/pull/1) · `./tools/build-macos.sh arm64` |
| macOS · Intel | In development · x86_64 | [Mac port](https://github.com/ej3mpl0/openPhotos/pull/1) · `./tools/build-macos.sh x86_64` |

Both Mac builds use the same source. The Mac commands apply to a checkout containing the port. [Development guide](AGENTS.md) · [macOS specification in Spanish](docs/es-ES/macos.md) · [Desktop checks](https://github.com/ej3mpl0/openPhotos/actions/workflows/desktop.yml)

The screenshots, shortcuts, benchmarks and installation instructions below describe the Windows release.

## Start with a photo

Open a file from Explorer or drag a folder onto the window. Press **←** and **→** to browse. When you find two similar shots, press **C**. The first stays on the left while you browse on the right. Zoom in on a detail and both views move together.

| | |
| --- | --- |
| [![A folder of travel photos in gallery view](docs/images/02-gallery.jpg)](docs/images/02-gallery.jpg) | [![Comparing two shots of Monument Valley](docs/images/03-compare.jpg)](docs/images/03-compare.jpg) |
| **Gallery · G** Search by name or filter photos, videos and favorites. Press **A** to mark a favorite and **Ctrl+L** to see favorites from all folders. | **Compare · C** Check the same detail in two images with linked zoom and pan. **1** shows actual pixels and **F** fits the image to the window. |
| [![A widescreen crop with a rule-of-thirds overlay](docs/images/04-crop.jpg)](docs/images/04-crop.jpg) | [![Video playback with a timeline and filmstrip](docs/images/05-video.jpg)](docs/images/05-video.jpg) |
| **Crop · X** Use a free selection or choose 1:1, 4:3, 3:2 or 16:9. Press **Enter** to save a copy. | **Video · Space** Jump back or forward 10 seconds beside Play. Pause and press **Ctrl+Shift+S** to save a still frame. |
| [![Highlighting a detail with a yellow arrow and ellipse](docs/images/11-draw.jpg)](docs/images/11-draw.jpg) | [![Choosing the start and end of a clip on the thumbnail timeline](docs/images/10-trim.jpg)](docs/images/10-trim.jpg) |
| **Edit photo · Ctrl+E** Draw, highlight, add arrows or shapes, and undo strokes. Choose **Copy to clipboard** or **Save a copy** to keep your edits. | **Trim video · Ctrl+E** Drag the handles or press **I** and **O**. Preview the selection with **Space**, then save a new MP4 with or without sound. |
| [![Choosing a playback speed from the menu](docs/images/09-speed.jpg)](docs/images/09-speed.jpg) | [![Home screen with options to open a file or folder](docs/images/06-home.jpg)](docs/images/06-home.jpg) |
| **Playback speed · V** Choose a speed from 0.5× to 2× or press **Shift+V** for 1×. Click the video to pause or resume. Press **F11** for full screen and move the pointer to show the controls. | **Home** Open a file with **Ctrl+O**, choose a folder with **Ctrl+Shift+O** or paste a screenshot with **Ctrl+V**. |

Inspect camera metadata, play animated GIFs and WebPs, rotate photos, start a slideshow with **F5**, or restore the last file you sent to the Recycle Bin with **Ctrl+Z**. Press **F1** for help.

## Performance vs. Microsoft Photos

On our test PC, a **24 MP JPEG** appeared in **103 ms** in OpenPhotos 1.0.0 and **285 ms** in Microsoft Photos. The viewer processes used **41 MiB** and **185 MiB** of resident memory respectively. These are medians from seven launches per viewer.

![Time to first visible image and resident memory on Windows 11](docs/benchmarks/results.svg)

| File | Runs per app | OpenPhotos, ms | Microsoft, ms | OpenPhotos, MiB | Microsoft, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| JPEG · 1920 × 1080 | 7 | 89.18 | 313.88 | 40.24 | 176.66 |
| JPEG · 6000 × 4000 | 7 | 102.98 | 284.65 | 41.03 | 185.09 |
| JPEG · 12000 × 9000 | 7 | 167.30 | 282.14 | 43.88 | 197.77 |
| PNG · 3840 × 2160 | 3 | 196.51 | 283.41 | 42.25 | 195.68 |

**Setup.** Windows 11 Pro build 26300, Ryzen 7 7700X, 32 GiB RAM and an RTX 3060. OpenPhotos 1.0.0 x64 and Microsoft Photos 2608.1401.21.0. An external tool detected recognizable pixels in each 1260 × 840 window and read the viewer process’s working set two seconds later. Each app had one warm-up per format, then the order alternated. Microsoft Photos reused a prelaunched process. OpenPhotos started a new process each time.

The first image can be a preview. Results depend on the machine, file and cache state. The PNG series was interrupted, so only complete pairs are included. With the 24 MP image idle, median CPU time over three seconds was 0.00% vs. 1.04% of one logical processor. Small readings are limited by the timer’s resolution.

**Video.** In one 720p H.264 pilot run, the first frame appeared in 444 ms in OpenPhotos and 611 ms in Microsoft Photos. Both processes used 46.875 ms of CPU time over about 1.7 seconds. A single sample is too little to draw conclusions about video efficiency.

[Methodology and limitations](docs/benchmarks/README.md) · [Raw JSON](docs/benchmarks/windows-11.json) · [Pilot data](docs/benchmarks/pilot.json) · [Test harness](tools/benchmark.ps1)

## Installation

OpenPhotos runs on x64 PCs with Windows 10 version 2004 or later. The viewer, keyboard help, setup wizard and bundled [user guide](docs/GUIDE.md) are in English. On Windows 11 the viewer uses [native rounded corners](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-rounded-corners) in a restored window.

- **[Per-user installer](https://github.com/ej3mpl0/openPhotos/releases/download/v1.1.3/OpenPhotos-Setup-1.1.3-x64.exe)** installs in your Windows profile. The desktop shortcut and file type registration are optional.
- **[Portable ZIP](https://github.com/ej3mpl0/openPhotos/releases/download/v1.1.3/OpenPhotos-1.1.3-windows-x64.zip)** includes the executable, a guide, credits and license notices. Extract it and run `OpenPhotos.exe`.

The GitHub binaries are unsigned. Windows may show an unknown publisher warning. Compare `Get-FileHash .\OpenPhotos.exe -Algorithm SHA256` with the [published checksums](https://github.com/ej3mpl0/openPhotos/releases/download/v1.1.3/SHA256SUMS.txt) or build from source.

To choose which files OpenPhotos should open, go to **Settings → Default apps**. Windows keeps your current defaults until you change them.

### Format support

- **Photos.** JPEG, PNG, BMP, TIFF, GIF, WebP, ICO and SVG, among others. HEIC, AVIF and camera RAW support depends on installed decoders. Complex SVGs may use features unsupported by Direct2D.
- **Video.** Media Foundation uses Windows codecs. Playback tests cover landscape and portrait H.264/AAC MP4 files and WMV. MOV, MKV, WebM and HEVC support depends on the streams and installed components.
- **Export.** Save an annotated photo, crop or video frame as a JPEG or PNG. The video editor re-encodes clips as H.264 MP4 with optional AAC audio using Windows codecs. Both editors save separate copies. In the viewer, overwriting a rotated original requires confirmation and can recompress the file. Keep the original if you need its metadata.

## Under the hood

OpenPhotos uses Win32, Direct2D and DirectWrite. It starts with a WARP software device so a photo can appear before the dedicated GPU driver starts up. Opening a video initializes a hardware Direct3D 11 device and Media Foundation in the same window.

- The requested photo starts decoding while Direct3D initializes. It takes priority over neighboring files. Obsolete requests are dropped as you navigate.
- Drawings and undo history share stroke data in original image coordinates. The video thumbnail strip and encoder run on demand away from the window thread.
- Photos are decoded for the current display size. Zooming in requests more detail for the visible region. The photo and thumbnail caches have soft budgets of 56 and 36 MiB. Active views and video resources can exceed these budgets.
- The viewer waits for events when idle. Minimizing pauses videos by default. To keep listening in the background, turn off **Pause videos when minimized** in **Settings**.
- Settings stay on your PC. OpenPhotos uses Windows Data Protection to encrypt favorites and up to eight recent file paths for your account. You can clear or disable history. [Privacy policy](PRIVACY.md).

## Build and contribute

Install stable Rust with the `x86_64-pc-windows-msvc` target, Visual Studio Build Tools with the C++ workload, and a Windows 10 or 11 SDK. The published executable was built with Rust 1.97.1.

```powershell
git clone https://github.com/ej3mpl0/openPhotos.git
cd openPhotos
cargo build --release --locked
.\target\release\openphotos.exe "C:\Photos\Trip"
```

| Task | PowerShell command |
| --- | --- |
| Run formatting checks, Clippy and tests, then create the ZIP | `.\tools\build.ps1 -Test` |
| Include video and Recycle Bin tests using temporary files | `.\tools\build.ps1 -DesktopTests` |
| Compile the installer with Inno Setup 6.7 or later | `.\tools\installer.ps1` |
| Recalculate the published medians | `.\tools\results.ps1` |
| Build an MSIX with your own Partner Center identity | [Packaging guide](store/README.md) |

Run `build.ps1` before packaging. The desktop tests require a Windows session and FFmpeg to generate synthetic clips. The distributed viewer uses Windows components and runs without FFmpeg, Node.js or a background service.

Found a bug? [Open an issue](https://github.com/ej3mpl0/openPhotos/issues) with your operating system, CPU architecture, app version, file format and steps to reproduce it. Please leave out private photos and personal paths.

## License and credits

The code and icon use the [MIT license](LICENSE). The [home photographs](assets/CREDITS.md) and [screenshot photography](store/CREDITS.md) have separate licenses. The distribution includes notices for the Rust dependencies.
