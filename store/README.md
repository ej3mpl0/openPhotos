# Packaging OpenPhotos for Windows

![Promotional cover artwork for OpenPhotos](../docs/images/cover.jpg)

The Microsoft Store distribution uses an x64 MSIX package. GitHub releases provide a per-user installer and a portable ZIP. To build a package under your own developer account, use your Partner Center identity.

## Build the MSIX

1. Install a Windows 10 or 11 SDK and build the project from the repository root.

   ```powershell
   .\tools\build.ps1 -Test
   ```

2. In Partner Center, open the reserved product and copy the values from **Product identity** into `.local\store-identity.json`. The `.local` directory is excluded from Git. Preserve the exact capitalization of the reserved display name. The `sid` field is optional.

   ```json
   {
     "name": "Package/Identity/Name",
     "publisher": "CN=your Package/Identity/Publisher value",
     "publisherDisplayName": "Package/Properties/PublisherDisplayName",
     "displayName": "Your reserved product name",
     "familyName": "Package Family Name",
     "sid": "Package SID"
   }
   ```

3. Run the package builder. Use `-Identity` to supply a different JSON file.

   ```powershell
   .\tools\store.ps1
   ```

   Windows computes the package family name and checks the optional SID. The script reads the executable version, reserves the fourth component for the Store, gets file associations from [catalog.rs](../src/catalog.rs) and builds `dist\store\OpenPhotos-1.1.0.0-x64.msix` using [MakeAppx](https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool). It then extracts the package and verifies each file hash. Store certification is a separate step.

4. Upload the `.msix` file under your reserved product. [Microsoft signs MSIX packages during Store distribution](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options). This build is unsigned for local sideloading. To try the app directly, use the installer or portable ZIP.

The manifest declares `runFullTrust` to run the Win32 desktop process with the current user’s permissions. Windows manages the packaged file associations. The package declares English (United States). Use the [English Store listing](listing.en-US.json) for the description, feature list, keywords, captions, capability justification and certification notes. A [Spanish translation](listing.es-ES.json) is also available for localized listing copy. These JSON files are editable sources. Partner Center uses its own import format.

## Partner Center properties

Choose **Photo + video** with no subcategory. See [Microsoft's MSIX category list](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/categories-and-subcategories).

For personal information, select **Yes, my product uses personal information**. OpenPhotos reads local media and metadata, including possible embedded coordinates. It stores paths to favorites and recent files in the user's profile, encrypted with Windows Data Protection for that user. The publisher does not receive those files or paths. Use the public [privacy policy](https://github.com/ej3mpl0/openPhotos/blob/main/PRIVACY.md) for this release. If publishing a fork, review the [Microsoft Store privacy requirements](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies#105-personal-information) and provide a policy that reflects your own build and publisher.

The [hardware fields](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/system-requirements) are optional. The following recommendations target large photos and video playback. The published benchmarks did not establish minimum RAM, GPU feature level or dedicated VRAM requirements.

| Hardware | Minimum | Recommended |
| --- | --- | --- |
| Memory | Not specified | 8 GB |
| DirectX | Not specified | DirectX 11 |
| Video memory | Not specified | Not specified |
| Processor | x64 processor | Quad-core x64 processor |
| Graphics | Leave blank | Integrated or dedicated graphics with hardware video decoding |

## GitHub installer and ZIP

Install Inno Setup 6.7 or later. Run `.\tools\installer.ps1` after `build.ps1`. The script compiles the installer and updates `dist\SHA256SUMS.txt`. The installer targets the current user. The desktop shortcut and file type registration are optional.

## Screenshots and promotional material

The screenshot test draws the actual interface into a graphics buffer. Provide a sample folder with several photos and a compatible video. The photo after `-Compare` in natural order is used as the second shot. Keep private media out of your sample folder.

```powershell
.\tools\screenshots.ps1 -Cover "C:\Photos\Lake.jpg" -Compare "C:\Photos\Valley.jpg" -Crop "C:\Photos\Boat.jpg" -Video "C:\Photos\Coast.mp4" -OutDir .local\screens
npm ci --prefix store/art --ignore-scripts
node store/art/render.mjs .local/screens dist/store/gallery
```

An optional third argument specifies the output directory for the README images, including the photo and video editors. Node.js and the fonts are only used by this publishing tool. The [background art](art/backgrounds) is included in the repository. The off-screen renderer also saves the Settings, keyboard shortcuts and playback speed panels. Pass `-CheckLayouts` to check button positions across window sizes and DPI settings. The nine gallery files are numbered in the same order as the captions in both listing files. The first four show the viewer, photo editor, video player and trimmer.

- `01-Studio` shows nine views of the app with English headlines and full windows in a photography studio.
- `02-Night` uses a dark backdrop, closer framing and a serif headline.
- `03-No-headlines` places the viewer in the studio scene without promotional text. All three sets are 2560 × 1440 PNGs.
- `04-Screenshots` contains nine unmodified 1920 × 1080 screenshots for Partner Center.
- The hero artwork is a text-free 1920 × 1080 PNG. The app tile is 300 × 300.

[Microsoft advises against adding marketing messages to screenshots](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images). Use the fourth set for the Store. The alternative layouts are also suitable for sharing on the project page. See the [photography credits](CREDITS.md).

Review the current [listing fields](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info), [additional information](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-additional-information) and [package requirements](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements). Complete the age rating, market selection, pricing and publication options in your developer account.
