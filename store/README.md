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

   Windows computes the package family name and checks the optional SID. The script reads the executable version, reserves the fourth component for the Store, gets file associations from [catalog.rs](../src/catalog.rs) and builds `dist\store\OpenPhotos-1.0.0.0-x64.msix` using [MakeAppx](https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool). It then extracts the package and verifies each file hash. Store certification is a separate step.

4. Upload the `.msix` file under your reserved product. [Microsoft signs MSIX packages during Store distribution](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options). This build is unsigned for local sideloading. To try the app directly, use the installer or portable ZIP.

The manifest declares `runFullTrust` to run the Win32 desktop process with the current user’s permissions. Windows manages the packaged file associations. The [Spanish Store listing](listing.es-ES.json) includes a capability justification and certification notes in English, along with the localized description, keywords and captions. This JSON is an editable source for the listing text. Partner Center uses its own import format.

## GitHub installer and ZIP

Install Inno Setup 6.7 or later with Spanish language support. Run `.\tools\installer.ps1` after `build.ps1`. The script compiles the installer and updates `dist\SHA256SUMS.txt`. The installer targets the current user. The desktop shortcut and file type registration are optional.

## Screenshots and promotional material

The screenshot test draws the actual interface into a graphics buffer. Provide a sample folder with several photos and a compatible video. The photo after `-Compare` in natural order is used as the second shot. Keep private media out of your sample folder.

```powershell
.\tools\screenshots.ps1 -Cover "C:\Photos\Lake.jpg" -Compare "C:\Photos\Valley.jpg" -Crop "C:\Photos\Boat.jpg" -Video "C:\Photos\Coast.mp4" -OutDir .local\screens
npm ci --prefix store/art --ignore-scripts
node store/art/render.mjs .local/screens dist/store/gallery
```

An optional third argument specifies the output directory for the README images. Node.js and the fonts are only used by this publishing tool. The [background art](art/backgrounds) is included in the repository.

- `01-Studio` shows six viewer features with Spanish headlines and full windows in a photography studio.
- `02-Night` uses a dark backdrop, closer framing and a serif headline.
- `03-No-headlines` places the viewer in the studio scene without promotional text. All three sets are 2560 × 1440 PNGs.
- `04-Screenshots` retains the six original 1920 × 1080 screenshots.
- The hero artwork is a text-free 1920 × 1080 PNG. The app tile is 300 × 300.

[Microsoft advises against adding marketing messages to screenshots](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images). The third and fourth sets follow this guidance. See the [photography credits](CREDITS.md).

Review the current [listing fields](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info), [additional information](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-additional-information) and [package requirements](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements). Complete the age rating, market selection, pricing and publication options in your developer account.
