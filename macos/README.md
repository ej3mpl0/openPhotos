# OpenPhotos for macOS

Apple Silicon build of the OpenPhotos viewer. The window, photo decoding, and video playback use AppKit, Image I/O, and AVFoundation. Layout and zoom come from `openphotos-core`.

```bash
./tools/build-macos.sh arm64
open dist/macos/arm64/OpenPhotos.app --args "$PWD/assets/braies.jpg"
```

Use `./tools/build-macos.sh x86_64` on an Intel Mac. The shared core tests run as part of the script:

```bash
cargo test --locked -p openphotos-core
```

This build opens a file or folder, browses with the arrow keys, zooms, rotates, shows the filmstrip and gallery, and plays a video. `⌘E` opens photo markup or video trim, `X` opens crop, and `C` compares two photos. Save a copy writes a new file and leaves the original unchanged.
