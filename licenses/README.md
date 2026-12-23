# RustCap dependency review

## Public beta

The Windows x64 [release](https://github.com/HTMLExamShop/RustCap/releases/tag/v0.1.0-beta.1) was built from e78e54a09f1672b252aa74e450294367cacc6f78. The audit supplements are separate from the original executable and source archives.

- [RustCap.cdx.json](RustCap.cdx.json) is the CycloneDX 1.6 inventory. Its root is RustCap. It covers the target-specific Cargo graph including transitive and build dependencies, vcpkg target ports, host tools and embedded assets. Build tools use excluded scope. File hashes describe input assets or crate archives, not individual pieces of machine code in the EXE.
- [RustCap-notices.zip](https://github.com/HTMLExamShop/RustCap/releases/download/v0.1.0-beta.1/RustCap-notices.zip) includes the app license, notices by package and the inventory. Keep the notices with redistributed builds. See [third-party details](../THIRD_PARTY.md).
- [RustCap-dependencies.zip](https://github.com/HTMLExamShop/RustCap/releases/download/v0.1.0-beta.1/RustCap-dependencies.zip) contains the original crate archives, three native source archives and vcpkg recipes. The separate notices supplement adds the upstream texts missing from the original notices directory.
- The inventory does not enumerate installed Windows libraries, fonts read from the operating system, device drivers, system compilers, or Python development tools. A transitive dependency can be present in the graph without contributing code to the final program.

## Additional upstream notices

Each source link refers to the revision recorded by the crate in .cargo_vcs_info.json. The matching git blob IDs were checked when retrieving the files.

| Packages | Upstream texts |
| --- | --- |
| clipboard-win 5.5.0 | [Boost 1.0](upstream/clipboard-win-a71229f8ea/) |
| dasp_sample 0.11.0 | [RustAudio](upstream/dasp-97c3bb9b23/) |
| ecolor, eframe, egui, egui-winit, egui_glow, emath, epaint, epaint_default_fonts 0.31.1 | [egui](upstream/egui-1669e52a7c/) |
| gl_generator 0.14.0 | [gl-rs](upstream/gl-rs-ea503e8d5f/) |
| khronos_api 3.1.0 | [gl-rs](upstream/gl-rs-f150967b1c/) |
| profiling 1.0.18 | [profiling](upstream/profiling-8271551172/) |

The notices archive also includes the Hack, Noto Emoji, Ubuntu and emoji icon font texts from epaint_default_fonts. The font terms apply to those fonts. LicenseRef-Flagpedia-Public-Domain identifies Flagpedia's public domain declaration. LicenseRef-pkgconf-see-copyright refers to the combined pkgconf and bundled getopt notices in vcpkg/pkgconf/copyright. The NVIDIA header notice concerns headers only.

## Checks for maintainers

Run ./build.ps1 in PowerShell 7 with Python 3.11+ and the build prerequisites in the README. The script runs tools/license_check.py after vcpkg installation and before Rust tests and compilation. The standalone check also regenerates target/RustCap-notices.zip. Direct cargo commands do not run this check.

1. Run python -B tools/test_license_check.py for policy tests.
2. Run python -B tools/license_check.py for the Windows target. It rejects unreviewed license expressions, non-registry sources, missing notices, unreviewed native dependencies and deviations from the committed inventory. The lockfile is used with --locked. The audit compares vcpkg features, port versions and recipes. It checks the actual FFmpeg GPL, nonfree, x264 and NVENC configure flags when config.h is available. With binary caching the configuration header may be absent. For a release build use a clean clone with VCPKG_BINARY_SOURCES set to clear.
3. For an intentional upgrade review upstream licenses, copyrights, assets and recipes. Collect missing notices from the exact crate revision under upstream/. Run python -B tools/license_check.py --update only to propose a new baseline. Review the diff and rerun the normal check before committing. Never run --update as part of the automatic check.
4. For release assets run python tools/verify_sources.py target/RustCap-dependencies.zip to match all Cargo archives and native source hashes to the inventory.

The checks are a change detector. Human review is still needed for new licensing terms, embedded code, patents and distribution obligations.
