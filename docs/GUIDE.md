# OpenPhotos user guide

[Spanish user guide](https://github.com/ej3mpl0/openPhotos/blob/main/docs/es-ES/guide.md) · [Download OpenPhotos](https://github.com/ej3mpl0/openPhotos/releases/latest)

Press **Ctrl+E** to edit a photo or trim a video. Both editors save a separate copy. During video playback, press **V** to choose a speed or **Shift+V** to return to 1×.

Choose **Open file** or **Open folder** on the home screen. You can also drag a file or folder onto the window, or paste a screenshot with **Ctrl+V**.

## Browse your photos

Use **←** and **→** to browse the current folder. Press **G** for the gallery. Search by name, change the sort order, or filter by photos, videos or favorites. The mouse wheel zooms around the pointer. Drag to pan. If you choose wheel navigation in preferences, **Ctrl+wheel** still zooms.

Click the house in the top left to go home. **F1** displays the shortcuts and **Esc** leaves the current mode or closes the viewer.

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
| Full screen | F11 or the full-screen button. Double-click also works on photos. |
| Switch between dark, white and checkerboard backgrounds | B |
| Compare photos | C |
| Rotate clockwise or counterclockwise | R, Shift+R |
| Edit a still photo or trim a video | Ctrl+E |
| Open the crop or trim controls directly | X |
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

## Edit a photo

Choose **Edit** or press **Ctrl+E** on a still photo. You can switch between **Draw** and **Crop** without losing your marks.

- **Draw** (**D**). Pick a pen (**B**), highlighter (**M**), arrow (**A**), rectangle or ellipse. Choose a color and stroke width, then drag on the photo. The eraser (**E**) removes a whole stroke. Use the wheel to zoom, **H** to pan and **F** to fit the image.
- **Crop** (**X**). Drag to draw a selection, move it by dragging inside, or resize it by an edge or corner. Keys **1–5** select free, square, 4:3, 3:2 and 16:9 crops. **R** swaps width and height in rectangular presets. **0** resets the crop. The circular arrow rotates the photo and its marks together.
- **Undo** with **Ctrl+Z** and redo with **Ctrl+Y** or **Ctrl+Shift+Z**.
- Choose **Copy to clipboard** (**Ctrl+C**) to paste the edited image into another app and keep drawing. In a narrow window the button says **Copy**.
- Choose **Save a copy** (**Ctrl+S** or **Enter**) to create a PNG or JPEG and open it in the viewer. Both options include the marks, rotation and crop at source resolution.

If you press **Esc** or close the window with pending edits, choose whether to save, copy, discard or keep editing. Cancelling the file dialog or encountering a busy clipboard leaves your changes in the editor.

Zoom has no effect on the exported area. Keep the original for its metadata. Outside the editor, **Ctrl+S** can replace a rotated JPEG, PNG, BMP or single-page TIFF after confirmation. Re-encoding may reduce JPEG quality. Saving a frame from an animation produces a still image.

## Video playback

Press **F11** or **Enter** to switch between the window and full screen. Even a low-resolution video expands to the largest size that shows the whole frame. If its shape differs from the screen, you may see bars above and below or on the sides.

Full screen opens with just the video. Move the pointer to bring up the floating playback controls. The bar and pointer hide again after about two seconds of inactivity. You can take your time dragging a slider or choosing a playback speed. Press **Tab** to show the bar and focus Play or Pause, or **Shift+Tab** to start at Exit full screen. Press **Esc** to return to the window.

Zoom in with the wheel and drag to inspect a detail. Press **F** or **0** to fit the video again, or **1** to see it at actual size. The whole frame comes back when you switch in or out of full screen, resize the window or restore it after minimizing. Moving the window without resizing it keeps your zoom.

| Action | Shortcut |
| --- | --- |
| Play or pause | Space or click the video. Two quick clicks pause and resume. |
| Skip five seconds | Ctrl+→, Ctrl+← |
| Adjust volume | Ctrl+↑, Ctrl+↓ |
| Toggle mute | M |
| Choose a speed from 0.5× to 2× | V, then ↑ or ↓ and Enter |
| Return to normal speed (1×) | Shift+V |
| Loop playback | L |

The buttons flanking Play jump back or forward **10 seconds**. Use the side arrows or filmstrip to change files. Drag the timeline to seek. Click the speed button and choose **1× Normal** to reset playback in one step. **Ctrl+C** copies a frame and **Ctrl+Shift+S** saves it as an image. A slideshow waits for a video to finish.

You can move and resize the window while a video plays. By default, minimizing pauses playback and restoring the window resumes it at your chosen speed. To keep listening while minimized, open **Settings** and turn off **Pause videos when minimized**. The player remembers your volume and mute settings. A video you paused stays paused. Trim previews always pause when minimized.

## Trim a video

1. Select **Trim** or press **Ctrl+E**. Drag either end of the highlighted interval. You can also move the playhead and press **I** to set the start or **O** to set the end.
2. The **−** and **+** buttons next to each time adjust it by 0.1 seconds. **Space** previews the selection. **0** resets the trim and audio choice.
3. Clear **Keep audio** to save a silent clip. The player's volume, mute and speed settings do not change the exported file.
4. Choose **Save a copy** or press **Enter**. Windows re-encodes the selection as an H.264 MP4 with optional AAC audio. Available codecs determine which files can be exported. Press **Esc** during export to cancel it and keep editing.

## Settings and removal

OpenPhotos keeps settings, favorite paths and up to eight recent paths in `%LOCALAPPDATA%\OpenPhotos\openphotos.ini`. Select **Clear history** on the home screen, or turn off **Remember recent files** in Settings. Both actions preserve your favorites and media. **Settings → Privacy policy** opens the [privacy policy](https://github.com/ej3mpl0/openPhotos/blob/main/PRIVACY.md) in your browser.

Version 1.0.2 and later encrypt saved paths with Windows Data Protection for your account. Paths from earlier versions migrate on the next successful save. Avoid sharing one settings file with older versions, which cannot read the encrypted list and may replace it.

If Windows cannot unlock the list, OpenPhotos leaves the original settings file untouched. Use the original Windows account and PC to recover the list. To start fresh in the desktop edition, close OpenPhotos and move `openphotos.ini` to a safe place before opening the app again.

**Settings → Default apps** opens Windows Settings so you can choose file associations. For a portable copy, keep the executable in a stable directory. To remove its optional registration, run `OpenPhotos.exe --unregister` before removing the file. The installer and Store versions can be uninstalled through Windows Settings.

Playback uses Media Foundation. Some HEIC, AVIF or RAW images and HEVC, MKV or WebM videos may require additional Windows codecs. **More options → Open with…** hands an unsupported file to another viewer.
