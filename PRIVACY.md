# OpenPhotos privacy policy

**Version 1.0.0 · December 19, 2026 · Published by Ejemplo**

[Español](docs/es-ES/privacy.md)

OpenPhotos is a local viewer for Windows. You can use it offline without an account. It includes no ads, analytics, telemetry or cloud storage. The publisher does not receive your photos, videos, metadata or viewing history.

## Files and clipboard

When you open a file, OpenPhotos reads the contents of its folder so you can browse it. It may read nearby files, thumbnails and metadata to prepare navigation and show photo details. It does not create an online library. Saving changes, renaming files, moving files to the Recycle Bin and changing the desktop wallpaper require user action.

Paste reads the image or file you copied. Copy can place an image, a video frame or a path on the Windows clipboard. Windows clipboard history and sync depend on your system settings.

## Data stored on your PC

OpenPhotos saves your preferences, window position, paths to favorites and, if history is enabled, up to eight recent paths. Paths can contain personal folder names. These settings are saved as plain text in your user profile.

- The installer and portable versions use `%LOCALAPPDATA%\OpenPhotos\openphotos.ini` by default. Setting `OPENPHOTOS_HOME` selects a different directory.
- Windows may redirect local files to package-specific storage for the MSIX version. You can reset the app’s data in Windows Settings.
- You can turn off or clear history on the home screen. To remove a favorite, open it and press **A**. To remove all portable or installer preferences, close the viewer and delete `openphotos.ini`. Your media files are unaffected.
- OpenPhotos keeps a temporary cache in memory. Windows may keep its own thumbnails, recent items and system logs. If you opt into diagnostics by setting `OPENPHOTOS_TRACE`, the local log at the path you supply can include information about opened files.

## Windows integration

Optional file associations apply to the current user. Windows manages the associations for MSIX packages. Windows Settings controls your choice of default apps.

Opening files from a synced folder or network drive, or handing a file to another application using **Open with**, may cause Windows or another provider to access the network. Those services have their own data practices.

## Contact

Reach the OpenPhotos team through the [project issue tracker](https://github.com/ej3mpl0/openPhotos/issues). Reports are public. Please remove private images, personal paths and sensitive information before posting.
