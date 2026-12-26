# Third-party components

The [beta release](https://github.com/HTMLExamShop/RustCap/releases/tag/v0.1.0-beta.2) includes RustCap-dependencies.zip alongside the source tag. It contains the following materials.

- Native sources and vcpkg port recipes for FFmpeg 9.1, x264 0.165.3222 and nv-codec-headers 13.1.15.0. See native/, ports/ and notices/ in the archive. FFmpeg is built with GPL features and x264. The NVIDIA driver is supplied by the user.
- Rust dependencies for the Windows x64 target, as original .crate source archives. See crates.txt, notices/ and each archive for licensing. Cargo.lock records versions and checksums.
- Build instructions are in [README.en.md](README.en.md). The vcpkg baseline and features are in vcpkg.json. Use build.ps1 for a normal build. For the published copy, Rust compiler flags include --remap-path-prefix for the home and project directories and tools/public_copy.py replaces the absolute project directory in native diagnostic strings with a fixed-width placeholder. Run it from the project root with the input and output executable paths as arguments.

## Assets

- Labels.ttf is derived from the Noto Project fonts. See [Arabic](design/Arabic-OFL.txt), [Bengali](design/Bengali-OFL.txt) and [Devanagari](design/Devanagari-OFL.txt) for SIL Open Font License notices. The font also embeds the notices. The generator is in design/build_labels.py.
- Country flags are from [Flagpedia / FlagCDN](https://flagpedia.net/download/api). Flags are visual shortcuts for languages.
- RustCap and HTMLExamShop artwork is included by the project author.

## Supplement for v0.1.0-beta.2

See [the dependency inventory and additional notices](licenses/README.md). The supplementary archive includes licenses for all 137 Windows-target Cargo packages, vcpkg notices, and the bundled font notices. The original dependencies archive remains available unchanged.
