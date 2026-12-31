#![windows_subsystem = "windows"]
mod border;
mod capture;
mod picker;
mod tray;
mod worker;
use capture::*;
use eframe::egui::{self, ViewportCommand as V, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use worker::{Cmd, Options, record, verify};
const TITLE_SIZE: f32 = 21.;
const AUDIO_ONLY: usize = 3;
const UI_SCALE: f32 = 0.70;
const SETTINGS_SCALE: f32 = UI_SCALE * 1.5;
const BLUE: Color32 = Color32::from_rgb(19, 95, 195);
const RED: Color32 = Color32::from_rgb(223, 39, 66);
const DARK: Color32 = Color32::from_rgb(23, 40, 63);
mod flags;
mod glass;
mod lang;
use glass::drag_bar;
use lang::tr;
struct Recording {
    tx: Sender<Cmd>,
    ready: Receiver<()>,
    job: JoinHandle<Result<PathBuf, String>>,
    started: bool,
    paused: bool,
    since: Instant,
    acc: Duration,
    stopping: bool,
}
impl Recording {
    fn elapsed(&self) -> Duration {
        self.acc
            + if self.started && !self.paused {
                self.since.elapsed()
            } else {
                Duration::ZERO
            }
    }
    fn pause(&mut self) {
        if self.started && !self.stopping {
            self.acc = self.elapsed();
            self.since = Instant::now();
            self.paused = !self.paused;
            let _ = self.tx.send(Cmd::Pause(self.paused));
        }
    }
    fn stop(&mut self) {
        self.stopping = true;
        let _ = self.tx.send(Cmd::Stop);
    }
}
fn clock(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn open(path: &std::path::Path) {
    use std::ptr::null;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let s: Vec<u16> = path.to_string_lossy().encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), null(), s.as_ptr(), null(), null(), 1);
    }
}
fn button(u: &mut Ui, s: &str, w: f32, c: Color32) -> bool {
    sized_button(u, s, w, c, 14.)
}
fn sized_button(u: &mut Ui, s: &str, w: f32, c: Color32, font_size: f32) -> bool {
    let (r, a) = u.allocate_exact_size(vec2(w, 20. + font_size), Sense::click());
    let a = a.on_hover_cursor(CursorIcon::PointingHand);
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, s));
    let p = u.painter();
    let active = c == BLUE || c == RED;
    glass::glass(
        p,
        r,
        if c == RED {
            1
        } else if active {
            3
        } else {
            2
        },
    );
    if a.hovered() {
        p.rect_filled(r, 17, Color32::from_white_alpha(28));
    }
    let label = tr(s);
    let width = p
        .layout_no_wrap(label.into(), FontId::proportional(font_size), c)
        .size()
        .x;
    let font_size = font_size * ((w - 9.) / width).min(1.);
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(font_size),
        if active { Color32::WHITE } else { DARK },
    );
    a.clicked()
}
struct SettingsBackup {
    options: Options,
    keys: [u32; 4],
    language: String,
    root: String,
}
struct App {
    o: Options,
    mode: usize,
    tray: tray::Tray,
    keys: [u32; 4],
    status: String,
    language: String,
    settings: Option<SettingsBackup>,
    about: bool,
    brand: Option<TextureHandle>,
    tab: usize,
    rec: Option<Recording>,
    saved: Option<PathBuf>,
    notice: Instant,
    hidden: Option<Pos2>,
    overlay: Option<Overlay>,
    picker: Option<picker::Picker>,
    border: Option<border::Border>,
    old_mode: usize,
    pick: usize,
    anchor: Option<(i32, i32)>,
    pending: Option<(bool, Instant)>,
    root: String,
    warning: bool,
}
fn config() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RustCap")
        .join("settings.json")
}
impl App {
    fn persist(&self) -> std::io::Result<()> {
        let p = config();
        std::fs::create_dir_all(p.parent().unwrap())?;
        let o = &self.o;
        std::fs::write(
            p,
            serde_json::to_vec(&serde_json::json!({"language":self.language,"options":(
                &self.root, self.keys, o.fps, o.height, o.q, o.gpu, o.system, o.mic, o.cursor,
            )}))
            .unwrap(),
        )
    }
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.options_mut(|options| options.zoom_factor = UI_SCALE);
        let mut theme = Visuals::light();
        theme.override_text_color = Some(DARK);
        theme.selection.bg_fill = Color32::from_rgb(169, 210, 255);
        theme.widgets.inactive.weak_bg_fill = Color32::from_rgb(206, 225, 251);
        ctx.set_visuals(theme);
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "labels".into(),
            FontData::from_static(include_bytes!("../design/Labels.ttf")).into(),
        );
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "labels".into());
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msjh.ttc") {
            fonts
                .font_data
                .insert("tc".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "tc".into());
            if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
                fonts
                    .font_data
                    .insert("bold".into(), FontData::from_owned(bytes).into());
                fonts
                    .families
                    .insert(FontFamily::Name("digits".into()), vec!["bold".into()]);
            }
        }
        ctx.set_fonts(fonts);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(6., 5.);
            s.spacing.interact_size.y = 28.;
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
        });
        let RawWindowHandle::Win32(handle) = cc.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let tray = tray::Tray::new(handle.hwnd.get());
        let mut keys = [9, 10, 11, 12];
        let mut o = Options::default();
        let (values, mut language) = std::fs::read(config())
            .ok()
            .and_then(|b| lang::decode(&b))
            .unwrap_or((serde_json::Value::Null, "auto".into()));
        if std::env::var_os("RUSTCAP_UI_CHECK").is_some()
            && let Ok(code) = std::env::var("RUSTCAP_LANG_CHECK")
        {
            language = code;
        }
        lang::apply(&language);
        if let Ok((root, k, f, h, q, g, s, m, c)) =
            serde_json::from_value::<(String, [u32; 4], i32, i32, i32, bool, bool, bool, bool)>(
                values,
            )
            && [15, 24, 30, 60].contains(&f)
            && [0, 720, 1080].contains(&h)
            && [30, 25, 20, 16].contains(&q)
            && k.iter().all(|n| (1..=12).contains(n))
        {
            keys = k;
            o.root = root.into();
            o.fps = f;
            o.height = h;
            o.q = q;
            o.gpu = g;
            o.system = s;
            o.mic = m;
            o.cursor = c;
        }
        let status = tray.register(keys);
        let root = o.root.to_string_lossy().to_string();
        let mut app = Self {
            o,
            mode: if std::env::var_os("RUSTCAP_UI_CHECK").is_some()
                && std::env::var_os("RUSTCAP_AUDIO_CHECK").is_some()
            {
                AUDIO_ONLY
            } else {
                0
            },
            tray,
            keys,
            status,
            tab: std::env::var("RUSTCAP_SETTINGS_CHECK")
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0)
                .min(2),
            about: std::env::var_os("RUSTCAP_ABOUT_CHECK").is_some(),
            brand: None,
            language,
            settings: None,
            rec: None,
            saved: None,
            notice: Instant::now(),
            hidden: None,
            overlay: None,
            picker: None,
            border: None,
            old_mode: 0,
            pick: 0,
            anchor: None,
            pending: None,
            root,
            warning: false,
        };
        if std::env::var_os("RUSTCAP_SETTINGS_CHECK").is_some() {
            app.open_settings();
        }
        app
    }
    fn open_settings(&mut self) {
        self.settings = Some(SettingsBackup {
            options: self.o.clone(),
            keys: self.keys,
            language: self.language.clone(),
            root: self.root.clone(),
        });
    }
    fn hide(&mut self, ctx: &Context, hide: bool) {
        if hide && self.hidden.is_none() && self.tray.ok {
            self.hidden =
                Some(ctx.input(|i| i.viewport().outer_rect.map_or(pos2(80., 80.), |r| r.min)));
            ctx.send_viewport_cmd(V::OuterPosition(pos2(-30000., -30000.)));
        }
        if !hide && let Some(p) = self.hidden.take() {
            ctx.send_viewport_cmd(V::OuterPosition(p));
            ctx.send_viewport_cmd(V::Minimized(false));
            ctx.send_viewport_cmd(V::Focus)
        }
    }
    fn begin(&mut self, ctx: &Context, pic: bool) {
        if self.rec.is_some() || self.pick != 0 || self.pending.is_some() || self.overlay.is_some()
        {
            return;
        }
        self.settings = None;
        self.saved = None;
        self.status.clear();
        if self.mode == AUDIO_ONLY {
            self.warning = false;
            if pic {
                return;
            }
            if !self.o.system && !self.o.mic {
                self.status = "請開啟系統音或麥克風".into();
                return;
            }
            self.start();
            return;
        }
        self.tray.set_capture_exclusion(true);
        if !self.tray.exclude && !self.tray.ok {
            self.status = "無法排除工具列且系統匣不可用".into();
            return;
        }
        if !self.tray.exclude && !pic && !self.warning {
            self.warning = true;
            return;
        }
        self.warning = false;
        if !self.tray.exclude || pic {
            self.hide(ctx, true);
            self.pending = Some((pic, Instant::now() + Duration::from_millis(250)));
            return;
        }
        self.start()
    }
    fn start(&mut self) {
        if self.mode == 1 && self.border.is_none() {
            self.border = border::Border::show(self.o.a);
        }
        let _ = self.persist();
        let (tx, rx) = mpsc::channel();
        let (send, ready) = mpsc::channel();
        let o = self.o.clone();
        let audio_only = self.mode == AUDIO_ONLY;
        let job = std::thread::spawn(move || record(o, audio_only, rx, send));
        self.rec = Some(Recording {
            tx,
            ready,
            job,
            started: false,
            paused: false,
            since: Instant::now(),
            acc: Duration::ZERO,
            stopping: false,
        });
    }
    fn choose(&mut self) {
        if pressed(27) {
            self.mode = self.old_mode;
            self.picker = None;
            self.overlay = None;
            self.pick = 0;
            self.anchor = None;
            self.status.clear();
            return;
        }
        let down = pressed(1);
        if self.mode == 2 {
            if self.pick == 1 {
                if down {
                    return;
                }
                self.picker = picker::Picker::new();
                self.pick = 2;
            }
            match self
                .picker
                .as_mut()
                .ok_or(())
                .and_then(picker::Picker::poll)
            {
                Ok(None) => return,
                Ok(Some(target)) => {
                    self.o.a = target;
                    self.status.clear();
                }
                Err(()) => {
                    self.mode = self.old_mode;
                    self.status = "無法啟用選取遮罩".into();
                }
            }
            self.picker = None;
            self.pick = 0;
            return;
        }
        let (x, y) = point();
        if self.pick == 1 && !down {
            self.overlay = Overlay::show();
            if self.overlay.is_none() {
                self.mode = self.old_mode;
                self.picker = None;
                self.status = "無法啟用選取遮罩".into();
                self.pick = 0;
                return;
            }
            self.pick = 2;
            return;
        }
        if self.pick == 2 && down {
            self.anchor = Some((x, y));
            self.pick = 3
        }
        if self.pick == 3 {
            let (a, b) = self.anchor.unwrap();
            let area = capture::Area {
                x: a.min(x),
                y: b.min(y),
                w: (a - x).abs(),
                h: (b - y).abs(),
                ..Default::default()
            };
            if self.mode == 1 {
                if let Some(o) = &self.overlay {
                    o.mark(area)
                }
                self.status = format!("{} × {} {}", area.w, area.h, tr("放開完成，Esc 取消"));
            }
            if !down {
                self.overlay = None;
                let target = Some(area);
                if let Some(v) = target.filter(|v| v.w >= 16 && v.h >= 16) {
                    self.o.a = v;
                    self.status.clear();
                    self.pick = 0
                } else {
                    self.status = "請重新選取範圍，Esc 取消".into();
                    self.pick = 1
                }
            }
        }
    }
    fn about_ui(&mut self, u: &mut Ui) {
        let brand = self.brand.get_or_insert_with(|| {
            let icon =
                eframe::icon_data::from_png_bytes(include_bytes!("../design/HTMLExamShop.png"))
                    .unwrap();
            u.ctx().load_texture(
                "HTMLExamShop",
                ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                TextureOptions::LINEAR,
            )
        });
        u.vertical_centered(|u| {
            u.add_space(7.);
            u.add(egui::Image::new((brand.id(), Vec2::splat(136.))).corner_radius(68));
            u.label(
                RichText::new(concat!("RustCap  v", env!("CARGO_PKG_VERSION")))
                    .size(20.)
                    .color(DARK),
            );
            u.label(
                RichText::new("HTML 考題小舖  ·  HTMLExamShop")
                    .size(15.)
                    .color(DARK),
            );
            u.add_space(7.);
            u.hyperlink_to(
                RichText::new("github.com/HTMLExamShop/RustCap")
                    .color(Color32::from_rgb(0, 49, 130))
                    .underline(),
                "https://github.com/HTMLExamShop/RustCap",
            );
            u.add_space(6.);
            if button(u, "返回", 100., BLUE) || u.input(|i| i.key_pressed(Key::Escape)) {
                self.about = false;
            }
        });
    }
    fn settings_ui(&mut self, u: &mut Ui) {
        u.add_space(5.);
        u.horizontal(|u| {
            for (i, t) in ["錄影", "快捷鍵", "儲存位置"].iter().enumerate() {
                if button(
                    u,
                    t,
                    129.,
                    if self.tab == i {
                        BLUE
                    } else {
                        Color32::from_rgb(76, 107, 164)
                    },
                ) {
                    self.tab = i;
                }
            }
        });
        u.add_space(5.);
        egui::Frame::new()
            .fill(Color32::from_rgb(231, 241, 255))
            .corner_radius(18)
            .inner_margin(10)
            .show(u, |u| {
                u.set_min_size(vec2(380., 155.));
                match self.tab {
                    0 => {
                        for (label, val, opts) in [
                            (
                                "畫質",
                                &mut self.o.q,
                                vec![
                                    (30, "省空間"),
                                    (25, "標準"),
                                    (20, "高畫質"),
                                    (16, "極高畫質"),
                                ],
                            ),
                            (
                                "影格率",
                                &mut self.o.fps,
                                vec![
                                    (15, "15 FPS"),
                                    (24, "24 FPS"),
                                    (30, "30 FPS"),
                                    (60, "60 FPS"),
                                ],
                            ),
                            (
                                "解析度",
                                &mut self.o.height,
                                vec![(0, "原始尺寸"), (1080, "1080p"), (720, "720p")],
                            ),
                        ] {
                            u.horizontal(|u| {
                                u.add_sized([78., 29.], Label::new(tr(label)));
                                for (n, s) in opts {
                                    u.selectable_value(val, n, tr(s));
                                }
                            });
                            u.separator();
                        }
                        u.checkbox(&mut self.o.gpu, tr("優先使用 NVIDIA 硬體加速"));
                    }
                    1 => {
                        for (i, k) in self.keys.iter_mut().enumerate() {
                            u.horizontal(|u| {
                                u.add_sized(
                                    [154., 30.],
                                    Label::new(
                                        [
                                            tr("錄製／停止"),
                                            tr("暫停／繼續"),
                                            tr("截圖"),
                                            tr("顯示／隱藏"),
                                        ][i],
                                    ),
                                );
                                ComboBox::from_id_salt(i)
                                    .selected_text(format!("Ctrl + F{k}"))
                                    .show_ui(u, |u| {
                                        for n in 1..=12 {
                                            u.selectable_value(k, n, format!("Ctrl + F{n}"));
                                        }
                                    });
                            });
                        }
                    }
                    _ => {
                        u.label(tr("儲存資料夾"));
                        u.add_space(6.);
                        u.horizontal(|u| {
                            u.add(TextEdit::singleline(&mut self.root).desired_width(292.));
                            if u.button(tr("瀏覽…")).clicked()
                                && let Some(p) = rfd::FileDialog::new()
                                    .set_directory(&self.root)
                                    .pick_folder()
                            {
                                self.root = p.display().to_string();
                            }
                        });
                        u.add_space(10.);
                        u.label(tr("自動建立「錄影」、「錄音」與「截圖」子資料夾。"));
                        u.label(tr("檔名使用錄製日期與時間。"));
                    }
                }
            });
        u.add_space(11.);
        u.horizontal(|u| {
            u.label(if tr("語言") == "Language" {
                "Language".to_string()
            } else {
                format!("{} / Language", tr("語言"))
            });
            let label = lang::CODES
                .iter()
                .position(|s| *s == self.language)
                .map(lang::name)
                .unwrap_or_else(|| tr("跟隨系統"));
            if std::env::var_os("RUSTCAP_UI_CHECK").is_some()
                && std::env::var_os("RUSTCAP_LIST_CHECK").is_some()
            {
                u.memory_mut(|m| {
                    m.open_popup(u.make_persistent_id(Id::new("language")).with("popup"))
                });
            }
            let combo = ComboBox::from_id_salt("language")
                .width(170.)
                .height(255.)
                .selected_text(flags::padded(u, label))
                .show_ui(u, |u| {
                    u.spacing_mut().item_spacing.y = 5.;
                    u.set_width(238.);
                    flags::choice(u, &mut self.language, "auto", tr("跟隨系統"));
                    u.separator();
                    egui::Grid::new("languages")
                        .num_columns(2)
                        .min_col_width(98.)
                        .spacing(vec2(8., 5.))
                        .show(u, |u| {
                            for (i, code) in lang::CODES.iter().enumerate() {
                                flags::choice(u, &mut self.language, code, lang::name(i));
                                if i % 2 == 1 {
                                    u.end_row();
                                }
                            }
                        });
                });
            flags::paint(u, combo.response.rect, &self.language);
        });
        lang::apply(&self.language);
        u.add_space(9.);
        let duplicate = self
            .keys
            .iter()
            .enumerate()
            .any(|(i, k)| self.keys[..i].contains(k));
        let valid = PathBuf::from(&self.root).is_absolute() && !self.root.contains('\0');
        u.horizontal(|u| {
            if button(u, "恢復預設", 92., DARK) {
                self.language = "auto".into();
                lang::apply("auto");
                self.keys = [9, 10, 11, 12];
                let a = self.o.a;
                self.o = Options {
                    a,
                    ..Options::default()
                };
                self.root = self.o.root.display().to_string()
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                if button(u, "確定", 80., BLUE) && valid && !duplicate {
                    self.settings = None;
                    self.o.root = self.root.clone().into();
                    self.status = self.tray.register(self.keys);
                    if self.persist().is_err() {
                        self.status = tr("儲存設定失敗").into();
                    }
                }
                if duplicate {
                    u.colored_label(RED, tr("快捷鍵不可重複"));
                } else if !valid {
                    u.colored_label(RED, tr("請選擇完整路徑"));
                }
            });
        });
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(Key::Escape))
            && let Some(previous) = self.settings.take()
        {
            ctx.memory_mut(|m| {
                m.close_popup();
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            self.o = previous.options;
            self.root = previous.root;
            self.keys = previous.keys;
            self.language = previous.language;
            lang::apply(&self.language);
        }
        if std::env::var_os("RUSTCAP_UI_CHECK").is_some() {
            if std::env::var_os("RUSTCAP_SAVED_CHECK").is_some() {
                self.status = "錄影完成".into();
                self.saved = Some(self.o.root.join("20261222_203201.mp4"));
            }
            if ctx.cumulative_pass_nr() == 12 {
                ctx.send_viewport_cmd(V::Screenshot(Default::default()));
            }
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let mut en = png::Encoder::new(
                    std::fs::File::create("target/toolbar.png").unwrap(),
                    image.width() as u32,
                    image.height() as u32,
                );
                en.set_color(png::ColorType::Rgba);
                en.write_header()
                    .unwrap()
                    .write_image_data(
                        &image
                            .pixels
                            .iter()
                            .flat_map(|v| v.to_array())
                            .collect::<Vec<_>>(),
                    )
                    .unwrap();
                ctx.send_viewport_cmd(V::Close);
            }
            if ctx.cumulative_pass_nr() > 45 {
                ctx.send_viewport_cmd(V::Close);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(if self.pick != 0 { 16 } else { 90 }));
        if let Some(r) = self.rec.as_mut()
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(V::CancelClose);
            r.stop()
        }
        if self.pick != 0 {
            self.border = None;
            self.choose();
            if self.pick == 0 && self.mode == 1 {
                self.border = border::Border::show(self.o.a);
                if self.border.is_none() {
                    self.status = "無法顯示錄影範圍框線".into();
                }
            }
            if self.pick != 0 && self.mode == 1 {
                ctx.request_repaint();
            }
        }
        if self.mode != 1 {
            self.border = None;
        }
        if let Some((pic, t)) = self.pending
            && Instant::now() >= t
        {
            self.pending = None;
            if pic {
                let snapshot = self.o.snap();
                self.tray.set_capture_exclusion(false);
                self.status = match snapshot {
                    Ok((p, c)) => {
                        self.saved = Some(p);
                        self.notice = Instant::now();
                        if c {
                            "已儲存 PNG 並複製到剪貼簿"
                        } else {
                            "PNG 已儲存，剪貼簿忙碌"
                        }
                        .into()
                    }
                    Err(e) => e,
                };
                self.hide(ctx, false)
            } else {
                self.start()
            }
        }
        let mut action = tray::event();
        if (self.pending.is_some() || self.pick != 0)
            || ((self.settings.is_some() || self.about) && self.rec.is_none() && action != 4)
        {
            action = 0;
        }
        match action {
            1 | 5 => {
                if let Some(r) = self.rec.as_mut() {
                    r.stop()
                } else if action == 1 {
                    self.begin(ctx, false)
                }
            }
            2 => {
                if let Some(r) = self.rec.as_mut() {
                    r.pause()
                }
            }
            3 => self.begin(ctx, true),
            4 => {
                if self.mode == AUDIO_ONLY || self.tray.exclude || self.rec.is_none() {
                    self.hide(ctx, self.hidden.is_none());
                }
                ctx.send_viewport_cmd(V::Minimized(false))
            }
            _ => {}
        }
        if let Some(r) = self.rec.as_mut() {
            if r.ready.try_recv().is_ok() {
                r.started = true;
                r.since = Instant::now()
            }
            if r.stopping {
                self.border = None;
            }
            if r.job.is_finished() {
                self.tray.set_capture_exclusion(false);
                self.border = None;
                let r = self.rec.take().unwrap();
                self.hide(ctx, false);
                self.status = match r.job.join() {
                    Ok(Ok(p)) => {
                        self.notice = Instant::now();
                        self.saved = Some(p);
                        if self.mode == AUDIO_ONLY {
                            "錄音完成"
                        } else {
                            "錄影完成"
                        }
                        .into()
                    }
                    Ok(Err(e)) => e,
                    Err(_) => "錄影程序意外中止".into(),
                };
            }
        }
        if self.saved.is_some() && self.notice.elapsed().as_secs() >= 7 {
            self.saved = None;
            self.status.clear()
        }
        let recording = self.rec.is_some();
        let status_line = (!recording
            && !self.about
            && self.settings.is_none()
            && !self.warning
            && !self.status.is_empty())
        .then(|| {
            ctx.fonts(|fonts| {
                fonts.layout(
                    tr(&self.status).to_string(),
                    FontId::proportional(if self.saved.is_some() {
                        TITLE_SIZE
                    } else {
                        18.
                    }),
                    DARK,
                    656.,
                )
            })
        });
        let size = if recording {
            vec2(323., 96.)
        } else if self.about {
            vec2(354., 342.)
        } else if self.settings.is_some() {
            vec2(430., 372.)
        } else {
            vec2(
                680.,
                if self.warning || self.saved.is_some() {
                    274.
                } else if let Some(line) = &status_line {
                    186. + line.size().y
                } else {
                    188.
                },
            )
        };
        if (ctx.screen_rect().size() - size).length() > 1.0 {
            ctx.send_viewport_cmd(V::InnerSize(size))
        }
        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(12),
            )
            .show(ctx, |u| {
                glass::background(u);
                drag_bar(
                    u,
                    if self.about {
                        tr("關於 RustCap")
                    } else if self.settings.is_some() && !recording {
                        tr("RustCap 設定")
                    } else {
                        "RustCap"
                    },
                    recording,
                );
                if let Some(r) = self.rec.as_mut() {
                    u.horizontal_centered(|u| {
                        let text = if r.stopping {
                            tr("儲存中").into()
                        } else if !r.started {
                            tr("準備中").into()
                        } else {
                            clock(r.elapsed().as_secs())
                        };
                        u.colored_label(if r.paused { Color32::GOLD } else { RED }, "●");
                        if u.add(
                            Label::new(RichText::new(text).size(18.).color(DARK))
                                .sense(Sense::drag()),
                        )
                        .drag_started()
                        {
                            ctx.send_viewport_cmd(V::StartDrag)
                        }
                        if button(u, if r.paused { "繼續" } else { "暫停" }, 64., BLUE) {
                            r.pause()
                        }
                        if button(u, "停止", 64., RED) {
                            r.stop()
                        }
                    });
                    return;
                }
                if self.about {
                    self.about_ui(u);
                    return;
                }
                if self.settings.is_some() {
                    self.settings_ui(u);
                    return;
                }
                self.toolbar(u);
                if self.warning {
                    u.label(format!(
                        "{} Ctrl+F{}",
                        if lang::chinese() {
                            "工具列將隱藏，按以下快捷鍵或用系統匣停止"
                        } else {
                            tr("工具列將隱藏")
                        },
                        self.keys[0]
                    ));
                    u.horizontal(|u| {
                        if u.button(tr("開始錄影")).clicked() {
                            self.begin(ctx, false)
                        }
                        if u.button(tr("取消")).clicked() {
                            self.warning = false
                        }
                    });
                } else if let Some(line) = status_line {
                    u.label(line);
                    if let Some(p) = &self.saved {
                        u.horizontal(|u| {
                            let action = if p.extension().is_some_and(|v| v == "m4a") {
                                "播放錄音"
                            } else if p.extension().is_some_and(|v| v == "mp4") {
                                "播放影片"
                            } else {
                                "開啟圖片"
                            };
                            u.spacing_mut().item_spacing.x = 12.;
                            if sized_button(u, action, 124., BLUE, TITLE_SIZE) {
                                open(p)
                            }
                            if sized_button(u, "開啟資料夾", 144., DARK, TITLE_SIZE) {
                                open(p.parent().unwrap())
                            }
                            let filename = p.file_name().unwrap().to_string_lossy();
                            u.add(
                                Label::new(
                                    RichText::new(filename.as_ref())
                                        .size(TITLE_SIZE)
                                        .color(DARK),
                                )
                                .truncate(),
                            )
                            .on_hover_text(filename.as_ref());
                        });
                    }
                }
            });
        ctx.set_zoom_factor(
            if (self.settings.is_some() || self.about) && self.rec.is_none() {
                SETTINGS_SCALE
            } else {
                UI_SCALE
            },
        );
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut r) = self.rec.take() {
            r.stop();
            let _ = r.job.join();
        }
    }
}
fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--self-test") {
        let Some(path) = args.get(2) else {
            std::process::exit(2)
        };
        let p = PathBuf::from(path);
        if p.exists() || verify(p, args.len() > 3).is_err() {
            std::process::exit(1)
        }
        return Ok(());
    }
    eframe::run_native(
        "RustCap",
        eframe::NativeOptions {
            centered: true,
            viewport: ViewportBuilder::default()
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!("../design/RustCap-128.png"))
                        .unwrap(),
                )
                .with_inner_size(vec2(680., 188.) * UI_SCALE)
                .with_transparent(true)
                .with_decorations(false)
                .with_resizable(false)
                .with_always_on_top(),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
#[test]
fn verify_clock() {
    assert_eq!(clock(3750), "01:02:30")
}
#[test]
fn drag_bar_hit_area() {
    for (width, dark) in [(680., false), (323., true), (430., false)] {
        for (x, y, expected) in [
            (16., 22., true),
            (width / 2., 22., true),
            (
                if width == 680. {
                    width - 230.
                } else {
                    width - 16.
                },
                22.,
                true,
            ),
            (28., 62., false),
            (524., 22., false),
            (width - 32., 22., width != 680.),
        ] {
            let ctx = Context::default();
            let at = pos2(x, y);
            let draw = |events| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 140.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default()
                            .frame(egui::Frame::new().inner_margin(12))
                            .show(ctx, |ui| {
                                drag_bar(
                                    ui,
                                    if width == 430. {
                                        tr("RustCap 設定")
                                    } else {
                                        "RustCap"
                                    },
                                    dark,
                                );
                                let _ = ui.button("test");
                            });
                    },
                )
            };
            let _ = draw(vec![Event::PointerMoved(at)]);
            let output = draw(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let drag = output.viewport_output[&ViewportId::ROOT]
                .commands
                .iter()
                .any(|v| matches!(v, V::StartDrag));
            assert_eq!(drag, expected, "width={width} x={x} y={y}");
        }
    }
}
