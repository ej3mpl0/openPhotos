# OpenPhotos

A local photo and video viewer written in Rust for Windows x64. The interface is currently in Spanish. Open a file and step through its folder without importing a library.

[Windows installer](https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-Setup-1.0.0-x64.exe) · [Portable ZIP](https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-1.0.0-windows-x64.zip) · [Español](../README.md)

![OpenPhotos displaying a photo and a filmstrip of the current folder](images/01-visor.jpg)

## Getting started

The installer runs per user. Desktop shortcuts and file registration are optional. To use the portable release, extract the ZIP and open `OpenPhotos.exe`. GitHub binaries are unsigned. The [release](https://github.com/ej3mpl0/openPhotos/releases/tag/v1.0.0) includes SHA-256 checksums. The target is Windows 10 version 2004 or later. Testing was performed on Windows 11.

| Action | Shortcut |
| --- | --- |
| Open a file or folder | Ctrl+O or Ctrl+Shift+O |
| Previous or next file | Left or Right |
| Gallery and search | G and Ctrl+F |
| Mark a favorite or view all favorites | A or Ctrl+L |
| Compare side by side with linked zoom and pan | C |
| Fit or actual pixels | F or 1 |
| Crop, rotate, save a copy | X, R, Ctrl+Shift+S |
| Pause or resume video | Space |
| Copy an image or the current video frame | Ctrl+C |
| Paste a screenshot | Ctrl+V |
| Full screen or slideshow | F11 or F5 |

Video playback uses Media Foundation. Some formats, including HEVC and RAW images, require optional Windows codecs. OpenPhotos keeps settings, favorite paths and up to eight recent paths locally. You can turn off history. [Privacy details in Spanish](../PRIVACY.md).

## Measured performance

On a Ryzen 7 7700X with 32 GiB RAM and an RTX 3060 running Windows 11 build 26300, the median time to the first recognizable pixels of a 24 MP JPEG was **103 ms** in OpenPhotos and **285 ms** in Microsoft Photos 2608.1401.21.0. The viewer processes used **41 MiB** and **185 MiB** of resident memory two seconds later. Each viewer was measured seven times after warm-up. Microsoft Photos reused a prelaunched process. OpenPhotos started a new process each time.

These are results from one machine. A preview can appear before full-resolution detail. See the [methodology](benchmarks/README.md), [raw data](benchmarks/windows-11.json) and [test code](../tools/benchmark.ps1).

## Build

Use stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools, and a Windows SDK. Run `cargo build --release --locked` or `.\tools\build.ps1 -Test` in PowerShell. FFmpeg is only needed to generate media for tests and benchmarks.

The code and icon use the [MIT license](../LICENSE). [Home photos](../assets/CREDITOS.md) and [screenshot photography](../store/CREDITOS.md) are licensed separately.
