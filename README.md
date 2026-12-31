# RustCap

Windows 11 x64 螢幕錄影、錄音與截圖工具。由 HTML 考題小舖開發，採用 Rust、FFmpeg 與 GPLv3 授權。

[下載 RustCap.exe（v0.1.0 Beta 3）](https://github.com/HTMLExamShop/RustCap/releases/download/v0.1.0-beta.3/RustCap.exe) · [English](README.en.md) · [第三方元件](THIRD_PARTY.md)

![RustCap 工具列](docs/v0.1.0-beta.3/toolbar.png)

下載單一 EXE 即可執行，無需安裝 FFmpeg。版本尚未簽章。請從本專案的 Releases 下載，並使用 Get-FileHash 核對 SHA256SUMS.txt。

1. 選擇全螢幕、自訂區域或指定視窗。
2. 選擇是否錄下系統音、麥克風與游標。
3. 按紅色錄製鍵開始，再按停止即可儲存 MP4。

## 僅錄音

在計時器下方選「僅錄音」，開啟系統音、麥克風或兩者，按「錄音」開始。可用 Ctrl+F10 暫停或繼續、Ctrl+F9 停止。音訊以 M4A（AAC，48 kHz，雙聲道）存入共用位置下的「錄音」資料夾。此模式不擷取畫面，截圖與游標控制停用。按右上角的 ⓘ 可前往 GitHub 專案。

## 智慧選取視窗

選擇「指定視窗」，將滑鼠移到 Chrome 網頁內即可只選可見內容。移到分頁列、網址列或標題列，或按住 Shift 再點選，即可選取整個視窗。藍框與提示會顯示目前範圍，Esc 取消。錄影與截圖共用選取結果。

若瀏覽器沒有提供可辨識的網頁區域，會選取整窗。網頁內容邊緣內縮一像素，避免擷取瀏覽器細框。移動視窗會跟隨，切換分頁、改變尺寸或最小化可能中止錄影，請重新選取。

## 操作

- 從計時器下方選擇主螢幕、自訂區域或指定視窗。自訂區域可拖曳框選，放開後保留藍白框線。框線位於選區外側，不攔截點擊。停止錄影後框線自動消失，保留選區，下次錄影時重新顯示。指定視窗時，游標下的視窗會保持原亮度並顯示藍框，其餘區域變暗。按一下選取，Esc 取消。按住頂端六點握把附近的空白區域的任一位置，即可移動工具列或設定視窗。待機及錄影時也可拖曳計時器。
- 系統聲音、麥克風與游標可獨立開關。游標設定同時適用於 PNG 和影片。截圖會取代剪貼簿內容。
- 預設儲存至 Windows「影片」下的 RustCap，分為「錄影」、「錄音」與「截圖」。設定可填入其他絕對路徑。設定檔在 %LOCALAPPDATA%\RustCap\settings.json。
- Ctrl+F9 開始或停止，Ctrl+F10 暫停與繼續，Ctrl+F11 待機截圖，Ctrl+F12 顯示或隱藏。可改 F1 到 F12。右鍵點系統匣圖示可以停止。
- 先錄短片檢查聲音與畫面。硬體加速優先嘗試 NVIDIA NVENC，初始化失敗改用 x264。沒有啟用收音時不建立音軌。

## 授權與相依套件

[軟體物料清單（SBOM）](licenses/RustCap.cdx.json) · [第三方授權包](https://github.com/HTMLExamShop/RustCap/releases/download/v0.1.0-beta.3/RustCap-notices.zip) · [驗證流程](licenses/README.md)

執行 build.ps1 時會自動檢查授權及相依套件清單，未通過就停止建置。舊版標籤保留原始建置方式，請使用 main 分支取得檢查工具。

## 建置

在 Windows 11 安裝 Rust stable MSVC、Visual Studio 2022 C++ Build Tools（含 vcpkg）、Windows SDK、Python 3.11 以上版本和 Git。以 PowerShell 7 執行 `./build.ps1`。首次建置會下載並編譯原生相依套件，需較長時間。輸出位於 `target/release/RustCap.exe`。

版本由 Cargo.lock 和 vcpkg.json 的基準鎖定，FFmpeg 及 x264 靜態連結，使用靜態 MSVC 執行階段。執行時不呼叫外部 ffmpeg.exe。
用 `RustCap.exe --self-test 新檔名.mp4` 可在不擷取桌面與音訊裝置的情況下產生兩秒測試影片。

## 尚待驗證

- GDI 擷取與 PrintWindow 在硬體加速、受保護及特殊視窗可能黑屏。關閉、最小化或調整指定視窗大小會中止錄影。全螢幕預設為主螢幕。
- 收音使用預設 WASAPI 浮點裝置，長時間同步、音量、裝置切換、各種 DPI、快捷鍵衝突及排除工具列效果仍需實機驗證。
- 尚未在全新 Windows 11 安裝環境完成驗證。

## 介面語言

![語言選單](docs/languages.png)

按 Esc 取消未儲存的設定並回到主畫面。

在設定下方的「語言 / Language」選擇語言，按「確定」儲存。預設跟隨 Windows 使用者顯示語言，啟動時判斷，不支援時使用英文。所有中文語系使用繁體中文。語言切換不會搬移既有錄影與截圖。

設定檔位於 %LOCALAPPDATA%\RustCap\settings.json。舊格式可直接讀取，儲存時改用包含 language 與 options 的 JSON 物件。language 可用 auto、zh、en、hi、es、ar、fr、bn、pt、id、ur。

翻譯來源在 src/languages.txt。修改後在專案根目錄以安裝 fonttools 和 uharfbuzz 的 Python 執行 python design/build_labels.py，產生 src/display.txt 與 design/Labels.ttf。此字型使用 Noto Sans Arabic、Bengali、Devanagari 的字形，授權見 design/*-OFL.txt。一般建置可直接使用已產生的檔案。
語言選單的國旗圖檔取自 [Flagpedia](https://flagpedia.net/download/api)，存放於 design/flags，執行時無須連網。

