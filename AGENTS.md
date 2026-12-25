# OpenPhotos repository guide

One repository serves Windows and macOS. Keep `main` usable on Windows while the Mac port is in development. Work on the existing task branch when there is an open PR. Bring in current `origin/main` before updating that PR. Avoid parallel copies of the viewer, rebasing someone else's branch or force-pushing.

## Change boundaries

| Area | Source and entry points | Expectations |
| --- | --- | --- |
| Windows x64 | `src/`, `build.rs`, `.cargo/`, `tools/*.ps1`, `installer/`, `store/` | Preserve the root Windows package, its default Cargo target, file associations and Microsoft Store identity. |
| macOS, both CPUs | `macos/`, `tools/build-macos.sh`, `crates/openphotos-ffi/` | One Swift/AppKit implementation for arm64 and x86_64. Isolate generated libraries and bundles by architecture. Never place AppKit or macOS build steps in the Windows build. |
| Shared | `crates/openphotos-core/`, workspace configuration, `Cargo.lock`, shared artwork | Keep the core independent of OS APIs. Add a regression test for behavior moved here. A change to the shared layout must be checked on both systems. |

A platform task normally stays within its own area. Explain any cross-platform change in the PR and keep it easy to review separately. Preserve unrelated edits. Run Cargo on Mac with explicit package names so it never tries to compile Win32. Keep the root `openphotos` package as the default workspace member.

## Verification

- Windows from the repository root runs `./tools/build.ps1 -Test`. This checks formatting, Clippy, tests, release packaging and dependency notices. `-DesktopTests` also needs an interactive Windows session and FFmpeg.
- On a branch containing the Mac port, run `cargo test --locked -p openphotos-core`, `./tools/build-macos.sh arm64` and `./tools/build-macos.sh x86_64`. Test launch on each native architecture. Use a separate output directory for each build under `dist/macos/`.
- Run `cargo fmt --all -- --check` before pushing shared changes. The [desktop workflow](.github/workflows/desktop.yml) checks the merged revision. If the Mac sources are absent the Mac jobs are skipped. A skipped job provides no evidence of macOS support.
- Use [Windows 1.1.0](docs/releases/1.1.0.md) and the [macOS specification](docs/es-ES/macos.md) for visual and interaction parity. Include screenshots of the affected states in UI reviews. Test Save a copy on disposable media, including cancellation, failure and a destination resolving to the original. Check that the original stays byte-for-byte unchanged.

## Distribution

- Preserve the existing Windows `vX.Y.Z` tags and download URLs. Use `macos-vX.Y.Z` for a Mac-only release with distinct Apple Silicon and Intel assets. The two Mac builds must have the same app version. A platform-only change does not require bumping the other platform.
- Keep generated apps, packages, signing material, provisioning profiles, store identities and private test media outside Git. Keep Windows outputs under `dist/` and `dist/store/` and Mac outputs under `dist/macos/<arch>/`. Package a named set of files, never all of `dist/`.
- A PR is for review. Only merge, tag, publish, submit to a store or change repository permissions when the maintainer requests it. State which commands ran, which native machines were used and what remains untested.
