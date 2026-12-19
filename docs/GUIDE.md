# OpenPhotos user guide

[Spanish user guide](https://github.com/ej3mpl0/openPhotos/blob/main/docs/es-ES/guide.md) · [Download OpenPhotos](https://github.com/ej3mpl0/openPhotos/releases/latest)

Choose **Open file** or **Open folder** on the home screen. You can also drag a file or folder onto the window, or paste a screenshot with **Ctrl+V**.

## Browse your photos

Use **←** and **→** to browse the current folder. Press **G** for the gallery. Search by name, change the sort order, or filter by photos, videos or favorites. The mouse wheel zooms around the pointer. Drag to pan. If you choose wheel navigation in preferences, **Ctrl+wheel** still zooms.

Click the OpenPhotos logo to go home. **F1** displays the shortcuts and **Esc** leaves the current mode or closes the viewer.

| Action | Shortcut |
| --- | --- |
| Open a file or folder | Ctrl+O or Ctrl+Shift+O |
| First or last item | Home, End |
| Search the current folder | Ctrl+F |
| Change thumbnail size in the gallery | Ctrl+wheel, +, − |
| Show or hide the filmstrip | T |
| Toggle favorite | A |
| Show favorites from all folders | Ctrl+L |
| Show file and camera details | I |
| Fit to the window | F or 0 |
| View at 100% | 1 |
| Switch between fit and actual pixels | Middle click |
| Zoom in or out | +, − |
| Full screen | Double-click or F11 |
| Switch between dark, white and checkerboard backgrounds | B |
| Compare photos | C |
| Rotate clockwise or counterclockwise | R, Shift+R |
| Crop | X |
| Copy an image, selection or frame | Ctrl+C |
| Save a PNG or JPEG copy | Ctrl+Shift+S |
| Save a rotation to the original after confirmation | Ctrl+S |
| Copy the path | Ctrl+Shift+C |
| Show in Explorer | E |
| Rename and keep the extension | F2 |
| Send to the Recycle Bin after confirmation | Delete |
| Restore the last item recycled during this session | Ctrl+Z |
| Set as wallpaper after confirmation | D |
| Start or stop a slideshow | F5 |
| Change the slideshow interval | +, − |
| Close the window | Ctrl+W |

## Compare two photos

Press **C**. The left photo stays pinned as you browse on the right. Zoom and pan move both photos together. Press **C** or **Esc** to return to a single image.

## Crop and save

Press **X**. Drag inside the selection to move it, drag an edge to resize it, or drag outside to draw a new selection. Keys **1–5** select free, square, 4:3, 3:2 and 16:9 crops. **R** swaps width and height in rectangular presets. **0** resets the selection. **Enter** saves a copy and **Esc** cancels.

Use **Save a copy** to keep the original file and metadata intact. The copy includes rotation and cropping. Zoom alone does not affect the exported area. **Ctrl+S** can replace a rotated JPEG, PNG, BMP or single-page TIFF after confirmation. Re-encoding may reduce JPEG quality. Video and animation exports are still images.

## Video playback

| Action | Shortcut |
| --- | --- |
| Play or pause | Space or click the video |
| Skip five seconds | Ctrl+→, Ctrl+← |
| Adjust volume | Ctrl+↑, Ctrl+↓ |
| Toggle mute | M |
| Change playback speed | V |
| Loop playback | L |

Drag the timeline to seek. You can zoom in on a frame, copy it or save it. A slideshow waits for a video to finish before advancing. Minimizing pauses video and animation. Restoring resumes playback if it was active before minimizing.

## Settings and removal

OpenPhotos keeps settings, favorite paths and up to eight recent paths in `%LOCALAPPDATA%\OpenPhotos\openphotos.ini`. Select **Clear history** on the home screen, or turn off **Remember recent files** in Settings. Both actions preserve your favorites and media. **Settings → Privacy policy** opens the [privacy policy](https://github.com/ej3mpl0/openPhotos/blob/main/PRIVACY.md) in your browser.

Version 1.0.2 and later encrypt saved paths with Windows Data Protection for your account. Paths from earlier versions migrate on the next successful save. Avoid sharing one settings file with older versions, which cannot read the encrypted list and may replace it.

If Windows cannot unlock the list, OpenPhotos leaves the original settings file untouched. Use the original Windows account and PC to recover the list. To start fresh in the desktop edition, close OpenPhotos and move `openphotos.ini` to a safe place before opening the app again.

**Settings → Default apps** opens Windows Settings so you can choose file associations. For a portable copy, keep the executable in a stable directory. To remove its optional registration, run `OpenPhotos.exe --unregister` before removing the file. The installer and Store versions can be uninstalled through Windows Settings.

Playback uses Media Foundation. Some HEIC, AVIF or RAW images and HEVC, MKV or WebM videos may require additional Windows codecs. **More options → Open with…** hands an unsupported file to another viewer.
