# OpenPhotos Privacy Policy
Published by Ejemplo · December 25, 2026

OpenPhotos is a local photo and video viewer for Windows. It works offline without an account. It has no ads, analytics or tracking. OpenPhotos does not upload your files, sell your information or send your viewing history to the publisher.

## What the app accesses

When you open a file or folder, OpenPhotos reads the folder contents, nearby media and thumbnails to support browsing and playback. File names, images and videos may identify people. File information can include dates, authors, camera details and GPS coordinates embedded in a file. OpenPhotos does not request your device's location.

When you paste, the app reads the relevant image, file or text from the Windows clipboard. When you copy, it places the selected image, video frame, path or text on the clipboard.

## What stays on your device

The photo editor and video trimmer process media on your PC. When you save a copy, OpenPhotos writes a temporary file in the destination folder and moves it to the name you chose once the export finishes. A video clip includes audio if the source has audio and you leave **Keep audio** selected. Outside the editor, replacing a rotated photo requires confirmation.

OpenPhotos stores preferences, window position, favorite file paths and up to eight recent paths in `openphotos.ini`. Recent history is on by default. You can see recent items on the home screen and favorites with **Ctrl+L**. In-memory previews are released when the app closes.

File paths can include personal names. Starting with version 1.0.2, OpenPhotos encrypts saved paths with Windows Data Protection (DPAPI) for your Windows account. Other settings, such as volume and window size, remain in plain text. Apps running under your Windows account may also be able to read the paths. Versions 1.0.0 and 1.0.1 stored paths in plain text. The new version protects existing paths the next time it successfully saves settings.

## Your controls

Use **Clear history** on the home screen or turn off **Remember recent files** in Settings. Press **A** to remove a favorite. Settings and saved paths remain until you change, clear or reset them. You can reset the Store app in Windows Settings or close the desktop version and delete its settings file. Clearing these records leaves your media intact.

For the installer and portable editions, the default path is `%LOCALAPPDATA%\OpenPhotos\openphotos.ini`. You can set `OPENPHOTOS_HOME` to use a different directory. Windows may redirect the Store edition's settings to local package storage. If you enable `OPENPHOTOS_TRACE`, a local log with technical details such as playback times, image dimensions and errors remains at the path you choose until you delete it.

## Other services

Windows may keep thumbnails, recent items and clipboard history. Synced folders, network drives, clipboard sync and files you open in another app are subject to the settings and policies of those services. A link in Settings opens this policy on GitHub in your browser. GitHub handles that visit under its own privacy policy.

## Contact

For questions, visit [the OpenPhotos issue tracker](https://github.com/ej3mpl0/openPhotos/issues). Reports are public. Please leave out private media, personal paths and sensitive information.

[Español](https://github.com/ej3mpl0/openPhotos/blob/main/docs/es-ES/privacy.md)
