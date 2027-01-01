# OpenPhotos website

Open `index.html` locally or serve the entire directory from a static web server. The English page, images, fonts, screenshot gallery, benchmark data and interactive demo run offline. The Microsoft Store, GitHub links and Windows downloads require an internet connection.

## Trying the website

- Click **photo** or the front photograph to view the current image. Click **folder** to open its gallery. The two views share the selection, which carries back to the carousel.
- Move through images with the arrow keys, the filmstrip or a swipe. Press **G** to switch views, **A** to mark a favorite and **T** to toggle the filmstrip. In the gallery, search by name, filter files, change the sort order or resize thumbnails.
- Use the wheel to zoom around the pointer. Press **1** for actual size, **F** to fit, **I** for file information and **C** to compare two shots. Press **F5** for a slideshow or **F11** to hide the demo window controls.
- Choose **Edit** or press **Ctrl+E** on a photo. Try the pen, highlighter, arrow, rectangle, ellipse, eraser and color palette. Drag to draw, use **Ctrl+Z** and **Ctrl+Y** to undo and redo, and press **X** for cropping. **Save a copy** exports a PNG. **Esc** returns to the previous view.
- The web demo uses a browser implementation of the OpenPhotos 1.1.0 interface. It starts with 20 sample photographs. Use the menu to try your own supported images or videos. Files stay on the device. Opening a local file creates a temporary object URL, which is released when the demo closes or a different collection is opened. No server, analytics, login or persistent storage is used. Sample favorites last until the page reloads. Removing a file affects only the demo.
- **Inside OpenPhotos** shows all nine official 1.1.0 screenshots. Enlarge any example and use the on-screen arrows, arrow keys or a swipe to see the rest. The screenshots illustrate the Windows app, including its MP4 trimming and playback tools. In the browser, local video playback depends on browser codecs. Video export is a desktop feature.

## Maintaining the page

The source for [openphotos.dev](https://openphotos.dev/) lives in [web/public](https://github.com/ej3mpl0/openPhotos/tree/main/web/public). See the [publishing guide](https://github.com/ej3mpl0/openPhotos/tree/main/web#publish-from-github) for local checks, deployment and rollback. A [Spanish publishing guide](https://github.com/ej3mpl0/openPhotos/blob/main/web/README.es.md) is also available.

`index.html` contains the page, links, feature panels, and initial benchmark figures. `styles.css` controls layout and motion. `app.js` runs the carousel, viewer, editor, screenshots, feature tabs and charts. `assets/` contains local media and typefaces. Keep `releases.js` alongside `app.js` when publishing. There are no package or build dependencies.

## Automatic Windows downloads

The Microsoft Store link keeps product `9P1VHW30T3HL` and its original `cid=DevShareMCLPCS` parameter. Direct downloads and the release notes follow the [latest stable GitHub release](https://github.com/ej3mpl0/openPhotos/releases/latest).

At page load, `releases.js` reads the public [latest release endpoint](https://api.github.com/repos/ej3mpl0/openPhotos/releases/latest) without sending credentials or a referrer. It checks the release tag and the exact Windows x64 asset URLs. An open page checks for updates again when the visitor returns or uses a download link after one minute. No database, scheduled job, API token or rebuild is required.

Publish the release on GitHub as the latest stable version. Continue naming the Windows files `OpenPhotos-Setup-{version}-x64.exe`, `OpenPhotos-{version}-windows-x64.zip` and `SHA256SUMS.txt`. The executable `OpenPhotos.exe` is a different product artifact. If a file is missing, its link leads to GitHub’s current release page. The same fallback applies when the API fails. Preview images and benchmark labels stay tied to the version shown or measured.

The [Windows 11 benchmark](https://github.com/ej3mpl0/openPhotos/blob/v1.1.0/docs/benchmarks/windows-11.json) compares OpenPhotos 1.0.0 with Microsoft Photos 2608.1401.21.0. The version label describes the measured binary. When new measurements are available, update the fixtures in `app.js` and the default 24 MP figures, versions and test conditions in `index.html`. The percentage reductions use Microsoft Photos as the baseline.

See `NOTICE.txt`, `OPENPHOTOS-LICENSE.txt`, `assets/app/CREDITS.txt`, `assets/app/HOME-CREDITS.txt` and `assets/type/OFL.txt` for credits and licensing.
