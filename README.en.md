# RustCap

A compact Windows 11 x64 screen recorder by HTMLExamShop. Record a screen, region or window to MP4, or save a PNG and copy it to the clipboard.

[Download RustCap.exe · v0.1.0 Beta 3](https://github.com/HTMLExamShop/RustCap/releases/download/v0.1.0-beta.3/RustCap.exe) · [繁體中文](README.md) · [Third-party components](THIRD_PARTY.md)

![RustCap toolbar](docs/v0.1.0-beta.3/english.png)

## Audio only

Choose Audio below the timer and enable system audio, microphone or both. Record without capturing the screen. Ctrl+F10 pauses or resumes and Ctrl+F9 stops. Stereo AAC recordings at 48 kHz are saved as M4A files in the 錄音 subfolder. The About panel links to the GitHub project.

## Smart window selection

In Window mode, hover over a Chrome page to select the visible page, or hover over the tab strip or address bar to select the whole window. Hold Shift while clicking to force the whole window. Check the highlight before clicking. If the renderer is unavailable the entire window is selected. The page crop excludes one pixel on each side. Moving the window is supported. Switching tabs, resizing or minimizing may require selecting it again.

## Quick start

Download the standalone executable from [Releases](https://github.com/HTMLExamShop/RustCap/releases). The beta is unsigned. Check the SHA-256 digest with PowerShell using `Get-FileHash .\RustCap.exe` and compare it with SHA256SUMS.txt.

1. Choose the main screen, drag a region, or click a window. Esc cancels selection.
2. Toggle system audio, microphone and cursor independently.
3. Press Record, then Stop. Files go to the RustCap folder under Videos by default.

| Shortcut | Action |
| --- | --- |
| Ctrl+F9 | Record or stop |
| Ctrl+F10 | Pause or resume |
| Ctrl+F11 | Capture a screenshot while idle |
| Ctrl+F12 | Show or hide the controls |

Drag the six-dot grip to move the toolbar. The tray menu can also stop recording. Settings offers ten languages and follows the Windows display language by default. Unsupported languages fall back to English. Press OK to save or Esc to discard changes. Preferences are stored in `%LOCALAPPDATA%\RustCap\settings.json`.

## Inventory and notices

[SBOM](licenses/RustCap.cdx.json) · [License checks and notices](licenses/README.md). The main branch checks dependencies automatically in build.ps1. The original beta tag retains its initial build script.

## Build

Install Rust stable for x64 MSVC, Visual Studio 2022 C++ Build Tools with vcpkg and the Windows SDK, Git, Python 3.11+ and PowerShell 7. Run `./build.ps1` from the project root. The first build downloads dependencies. The output is `target/release/RustCap.exe`. Run `RustCap.exe --self-test sample.mp4` with an unused filename to generate a synthetic clip without capturing your desktop.

## Beta limitations

Window capture can be blank with protected or hardware-accelerated content. Minimizing, resizing or closing the target window stops recording. Audio uses default WASAPI float devices. Test a short clip first. Long sessions, device changes and clean Windows installations need more testing.

RustCap is distributed under [GPLv3](LICENSE).
