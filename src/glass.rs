use super::*;
const INK: Color32 = Color32::from_rgb(5, 28, 69);
const SKY: Color32 = Color32::from_rgb(0, 100, 251);
const WHITE: Color32 = Color32::WHITE;
pub(super) fn glass(p: &Painter, rect: Rect, kind: u8) {
    // Cache the refracted rim and very soft colour fields in device pixels.
    let scale = p.ctx().pixels_per_point();
    let [w, h] = [rect.width(), rect.height()].map(|v| (v * scale).round().max(1.) as usize);
    let key = Id::new(("liquid", kind, w, h, scale.to_bits()));
    let handle = p
        .ctx()
        .data_mut(|d| d.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let mut pixels = Vec::with_capacity(w * h);
            let half = rect.size() * 0.5;
            let radius = if kind == 0 { half.y.min(32.) } else { half.y };
            for y in 0..h {
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let v = (y as f32 + 0.5) / h as f32;
                    let xy = vec2((u - 0.5) * rect.width(), (v - 0.5) * rect.height());
                    let q = xy.abs() - half + Vec2::splat(radius);
                    let d = radius - q.max(Vec2::ZERO).length() - q.x.max(q.y).min(0.);
                    // Local highlights follow the curved edge, even on the mini toolbar.
                    let rim = |n: f32, s: f32| (-((d - n) / s).powi(2)).exp();
                    let spot = |x: f32, y: f32, rx: f32, ry: f32| {
                        (-((u - x) / rx).powi(2) - ((v - y) / ry).powi(2)).exp()
                    };
                    let light = spot(0.21, 0.08, 0.27, 0.28);
                    let (mut rgb, spec, a) = match kind {
                        0 => {
                            let sky = spot(0.72, 0.45, 0.25, 0.76);
                            let blue = spot(0.13, 0.88, 0.23, 0.55);
                            let wave = (u * 13. - v * 3. + (v * 3.).sin() * 0.6).cos();
                            let glow = 0.88 * rim(1.65, 0.72)
                                + 0.46 * rim(3.1, 0.85)
                                + 0.19 * rim(5., 4.)
                                + (0.94 * rim(1.8, 2.6) + 0.28 * rim(4., 9.))
                                    * (spot(0.05, 0., 0.048, 0.19) + spot(0.95, 1., 0.055, 0.22))
                                + 0.12 * (1. - v).powi(5);
                            (
                                [
                                    158. + wave * 12. + sky * 13. - blue * 12.,
                                    195. + sky * 32. - blue * 24. + wave * 6.,
                                    248. + wave * 5.,
                                ],
                                glow,
                                218.,
                            )
                        }
                        1 => {
                            let shine = 0.62 * rim(0.8, 0.7)
                                + 0.38 * rim(3., 0.9) * light
                                + light * (0.68 * rim(5., 2.3) + 0.31 * rim(9., 6.))
                                + spot(0.78, 0.92, 0.28, 0.22) * 0.59 * rim(3., 1.9);
                            (
                                [
                                    247. - 77. * v + 29. * v.powi(9) + 26. * light,
                                    71. - 62. * v + 22. * light,
                                    87. - 45. * v + 15. * light,
                                ],
                                shine,
                                255.,
                            )
                        }
                        2 => (
                            [194. + 24. * v, 216. + 15. * v, 251.],
                            0.8 * rim(0.9, 0.85)
                                + 0.38 * rim(3., 1.2)
                                + 0.34 * (1. - v).powi(4)
                                + 0.22 * v.powi(5)
                                + 0.23 * light,
                            161.,
                        ),
                        3 => (
                            [0., 127. - 32. * v, 255. - 14. * v],
                            0.26 * rim(0.6, 0.7) * (1. - v),
                            255.,
                        ),
                        4 => (
                            [158. - 21. * v, 185. - 20. * v, 219. - 17. * v],
                            0.38 * rim(0.6, 0.8) * (1. - v),
                            210.,
                        ),
                        5 => (
                            [255. - 36. * v * v, 255. - 26. * v * v, 255. - 12. * v * v],
                            0.6 * rim(0.5, 0.6) + light,
                            255.,
                        ),
                        _ => (
                            [187., 201., 225.],
                            0.53 * rim(0.85, 0.8) + 0.16 * (1. - v),
                            148.,
                        ),
                    };
                    let spec = spec.min(1.);
                    for c in &mut rgb {
                        *c += (255. - *c) * spec;
                    }
                    // Keep a cool keyline outside the bright bevel on pale desktops.
                    if kind == 0 {
                        let edge = (1.5 - d * scale.min(1.)).clamp(0., 1.);
                        let weight = edge * (0.72 + 0.15 * v);
                        for (channel, tint) in rgb.iter_mut().zip([49., 98., 162.]) {
                            *channel += (tint - *channel) * weight;
                        }
                    }
                    pixels.push(Color32::from_rgba_unmultiplied(
                        rgb[0] as u8,
                        rgb[1] as u8,
                        rgb[2] as u8,
                        ((a + (255. - a) * spec) * (d * scale + 0.5).clamp(0., 1.)) as u8,
                    ));
                }
            }
            let t = p.ctx().load_texture(
                "glass",
                ColorImage {
                    size: [w, h],
                    pixels,
                },
                TextureOptions::LINEAR,
            );
            p.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
            t
        });
    p.image(
        handle.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        WHITE,
    );
}
fn text(p: &Painter, at: Pos2, t: &str, sz: f32, c: Color32) {
    let t = tr(t);
    let max = match sz {
        16. => 54.,
        21. if t.contains('×') => 114.,
        21. => 91.,
        _ => 150.,
    };
    let width = p
        .layout_no_wrap(t.into(), FontId::proportional(sz), c)
        .size()
        .x;
    p.text(
        at,
        Align2::CENTER_CENTER,
        t,
        FontId::proportional(sz * (max / width).min(1.)),
        c,
    );
}
fn bold(p: &Painter, at: Pos2, t: &str, sz: f32) -> Rect {
    let family = FontFamily::Name("digits".into());
    let f = if p.ctx().fonts(|f| f.families().contains(&family)) {
        family
    } else {
        FontFamily::Proportional
    };
    p.text(at, Align2::CENTER_CENTER, t, FontId::new(sz, f), INK)
}
fn icon(p: &Painter, c: Pos2, name: &str, color: Color32) {
    let s = Stroke::new(1.85_f32, color);
    let path = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            s,
        ))
    };
    let outline = |center: Pos2, w: f32, h: f32, r: u8| {
        p.rect_stroke(
            Rect::from_center_size(center, vec2(w, h)),
            r,
            s,
            StrokeKind::Middle,
        )
    };
    match name {
        "關於 RustCap" => {
            p.circle_stroke(c, 9., s);
            p.circle_filled(c - vec2(0., 4.), 1.3, color);
            path(&[(0., -0.5), (0., 5.)]);
        }
        "logo" => {
            p.circle_filled(c, 5., color);
            for a in [-1., 1.] {
                for b in [-1., 1.] {
                    path(&[(a * 5., b * 10.), (a * 11., b * 10.), (a * 11., b * 5.)]);
                }
            }
        }
        "資料夾" => {
            path(&[
                (-9., 7.),
                (-9., -7.),
                (-3., -7.),
                (0., -4.),
                (9., -4.),
                (9., 7.),
                (-9., 7.),
                (-9., -1.),
                (9., -1.),
            ]);
        }
        "設定" => {
            let pts = (0..=32)
                .map(|i| {
                    let r = if i % 4 == 1 || i % 4 == 2 { 9.6 } else { 7.8 };
                    c + Vec2::angled(i as f32 * std::f32::consts::PI / 16.) * r
                })
                .collect();
            p.add(Shape::line(pts, s));
            p.circle_stroke(c, 3.3, s);
        }
        "最小化" => {
            path(&[(-6., 0.), (6., 0.)]);
        }
        "關閉" => {
            path(&[(-5., -5.), (5., 5.)]);
            path(&[(-5., 5.), (5., -5.)]);
        }
        "截圖" => {
            path(&[
                (-9., 7.),
                (-9., -5.),
                (-5., -5.),
                (-3., -8.),
                (3., -8.),
                (5., -5.),
                (9., -5.),
                (9., 7.),
                (-9., 7.),
            ]);
            p.circle_stroke(c, 3.8, s);
        }
        "暫停" => {
            for x in [-4., 4.] {
                p.rect_filled(
                    Rect::from_center_size(c + vec2(x, 0.), vec2(4., 15.)),
                    2,
                    color,
                );
            }
        }
        "範圍" => {
            outline(c - vec2(0., 1.5), 18., 13., 2);
            path(&[(-5., 8.), (5., 8.)]);
        }
        "系統音" => {
            path(&[
                (-9., -3.),
                (-5., -3.),
                (0., -7.),
                (0., 7.),
                (-5., 3.),
                (-9., 3.),
                (-9., -3.),
            ]);
            for a in [4., 8.] {
                p.add(Shape::line(
                    (-6..=6)
                        .map(|i| c + Vec2::angled(i as f32 * 0.13) * a)
                        .collect(),
                    s,
                ));
            }
        }
        "麥克風" => {
            outline(c - vec2(0., 3.), 7., 13., 4);
            p.add(Shape::line(
                (0..=16)
                    .map(|i| {
                        c + Vec2::angled(i as f32 * std::f32::consts::PI / 16.) * 7. - vec2(0., 1.)
                    })
                    .collect(),
                s,
            ));
            path(&[(0., 6.), (0., 10.)]);
            path(&[(-3., 10.), (3., 10.)]);
        }
        "游標" => {
            path(&[
                (-6., -9.),
                (7., 2.),
                (2., 2.),
                (5., 8.),
                (2., 9.),
                (-1., 3.),
                (-6., 7.),
                (-6., -9.),
            ]);
        }
        _ => {}
    }
}
fn hit(u: &Ui, r: Rect, name: &str) -> Response {
    let a = u
        .interact(r, u.id().with(name), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    a
}
fn drag(u: &Ui, r: Rect) {
    let d = u
        .interact(r, u.id().with("drag"), Sense::drag())
        .on_hover_cursor(CursorIcon::Grab);
    if d.dragged() {
        u.ctx().set_cursor_icon(CursorIcon::Grabbing)
    }
    if d.drag_started_by(PointerButton::Primary) {
        u.ctx().send_viewport_cmd(V::StartDrag)
    }
}
pub(super) fn drag_bar(u: &mut Ui, title: &str, mini: bool) {
    let main = !mini && title == "RustCap";
    let (r, _) = u.allocate_exact_size(
        vec2(u.available_width(), if main { 34. } else { 28. }),
        Sense::hover(),
    );
    let mut area = r;
    if main {
        area.max.x -= 198.
    }
    drag(u, area);
    let p = u.painter();
    let cy = r.center().y;
    let left = pos2(r.left() + if main { 28. } else { 13. }, cy);
    icon(p, left, "logo", SKY);
    if title == "RustCap" {
        let name = bold(
            p,
            left + vec2(if main { 66. } else { 51. }, -1.),
            title,
            if main { TITLE_SIZE } else { 16. },
        );
        if main {
            p.text(
                pos2(name.right() + 10., cy + 1.),
                Align2::LEFT_CENTER,
                concat!("v", env!("CARGO_PKG_VERSION")),
                FontId::proportional(15.),
                Color32::from_rgb(39, 72, 122),
            );
        }
    } else {
        text(p, left + vec2(69., 0.), title, 17., INK)
    }
    let grip = pos2(r.center().x - if mini { -26. } else { 0. }, cy);
    for x in [-6., 0., 6.] {
        for y in [-3., 3.] {
            p.circle_filled(grip + vec2(x, y), 2., Color32::from_rgb(85, 111, 161));
        }
    }
    p.hline(
        r.x_range(),
        r.bottom() + 1.,
        Stroke::new(1_f32, Color32::from_white_alpha(195)),
    );
}
fn pill(p: &Painter, r: Rect, hover: bool) {
    for i in 1..=6 {
        p.rect_filled(
            r.translate(vec2(0., 3.)).expand(i as f32),
            26,
            Color32::from_rgba_unmultiplied(26, 68, 132, 6),
        );
    }
    glass(p, r, 2);
    if hover {
        p.rect_filled(r, 24, Color32::from_white_alpha(83));
    }
}
impl App {
    pub(super) fn toolbar(&mut self, u: &mut Ui) {
        let (r, _) = u.allocate_exact_size(vec2(656., 122.), Sense::hover());
        let at = |x, y| r.min + vec2(x, y);
        let p = u.painter().clone();
        for (x, name) in [
            (476., "資料夾"),
            (512., "關於 RustCap"),
            (545., "設定"),
            (602., "最小化"),
            (635., "關閉"),
        ] {
            let center = at(x, -22.);
            let zone = Rect::from_center_size(center, vec2(32., 30.));
            let a = hit(u, zone, name).on_hover_text(tr(name));
            if a.hovered() {
                p.rect_filled(zone, 12, Color32::from_white_alpha(152));
            }
            icon(
                &p,
                center,
                name,
                if name == "關閉" && a.hovered() {
                    RED
                } else {
                    INK
                },
            );
            if a.clicked() {
                match name {
                    "資料夾" => {
                        let _ = std::fs::create_dir_all(&self.o.root);
                        open(&self.o.root)
                    }
                    "關於 RustCap" => self.about = true,
                    "設定" => self.open_settings(),
                    "最小化" => u.ctx().send_viewport_cmd(V::Minimized(true)),
                    _ => u.ctx().send_viewport_cmd(V::Close),
                }
            }
        }
        for (x, a, b) in [(573., -30., -14.), (224., 10., 109.), (473., 10., 109.)] {
            p.vline(
                x + r.left(),
                a + r.top()..=b + r.top(),
                Stroke::new(1_f32, Color32::from_black_alpha(51)),
            );
            p.vline(
                x + r.left() + 1.,
                a + r.top()..=b + r.top(),
                Stroke::new(1_f32, Color32::from_white_alpha(190)),
            );
        }
        let center = at(61., 61.);
        let a = hit(u, Rect::from_center_size(center, Vec2::splat(101.)), "錄製");
        for i in 1..=12 {
            p.circle_filled(
                center + vec2(0., 6.),
                50. + i as f32,
                Color32::from_rgba_unmultiplied(74, 20, 87, 5),
            );
        }
        let radius = if a.is_pointer_button_down_on() {
            49.
        } else if a.hovered() {
            54.
        } else {
            52.
        };
        glass(
            &p,
            Rect::from_center_size(center, Vec2::splat(radius * 2.)),
            1,
        );
        p.circle_filled(center - vec2(0., 15.), 9.5, WHITE);
        text(
            &p,
            center + vec2(0., 12.),
            if self.mode == AUDIO_ONLY {
                "錄音"
            } else {
                "錄製"
            },
            21.,
            WHITE,
        );
        if a.clicked() {
            self.begin(u.ctx(), false)
        }
        for (y, t) in [(34., "截圖"), (85., "暫停")] {
            let c = at(168., y);
            let rect = Rect::from_center_size(c, vec2(88., 37.));
            let active = t == "截圖" && self.mode != AUDIO_ONLY;
            let color = if active {
                INK
            } else {
                Color32::from_rgb(126, 140, 169)
            };
            if active {
                let resp = hit(u, rect, t);
                pill(&p, rect, resp.hovered());
                if resp.clicked() {
                    self.begin(u.ctx(), true)
                }
            } else {
                glass(&p, rect, 6);
            }
            icon(&p, c - vec2(20., 0.), t, color);
            text(&p, c + vec2(13., 0.), t, 16., color);
        }
        bold(&p, at(348., 33.), "00:00:00", 39.);
        drag_timer(u, Rect::from_center_size(at(348., 34.), vec2(204., 48.)));
        let area = Rect::from_center_size(at(348., 85.), vec2(239., 38.));
        let modes = ["全螢幕", "自訂區域", "指定視窗", "僅錄音"];
        let resp = hit(u, area, "錄影範圍");
        pill(&p, area, resp.hovered());
        if self.mode == 0 && lang::chinese() {
            icon(&p, at(247., 85.), "範圍", INK);
        }
        text(
            &p,
            at(
                if self.mode == 0 && lang::chinese() {
                    293.
                } else {
                    282.
                },
                85.,
            ),
            if self.mode == 2 && self.o.a.page != 0 {
                "網頁內容"
            } else {
                modes[self.mode]
            },
            TITLE_SIZE,
            INK,
        );
        p.add(Shape::line(
            vec![at(330., 83.), at(334., 87.), at(338., 83.)],
            Stroke::new(2_f32, INK),
        ));
        p.vline(
            at(345., 0.).x,
            at(0., 76.).y..=at(0., 94.).y,
            Stroke::new(1_f32, Color32::from_black_alpha(60)),
        );
        text(
            &p,
            at(406., 85.),
            &if self.mode == AUDIO_ONLY {
                "M4A".to_string()
            } else {
                format!("{}×{}", self.o.a.w, self.o.a.h)
            },
            TITLE_SIZE,
            INK,
        );
        let id = u.id().with("scope");
        if std::env::var_os("RUSTCAP_UI_CHECK").is_some()
            && std::env::var_os("RUSTCAP_SCOPE_CHECK").is_some()
        {
            u.memory_mut(|m| m.open_popup(id));
        }
        if resp.clicked() {
            u.memory_mut(|m| m.toggle_popup(id))
        }
        egui::popup_above_or_below_widget(
            u,
            id,
            &resp,
            AboveOrBelow::Above,
            PopupCloseBehavior::CloseOnClick,
            |u| {
                u.spacing_mut().item_spacing.y = 1.;
                u.spacing_mut().button_padding.y = 0.;
                for (i, v) in modes.iter().enumerate() {
                    if u.selectable_label(
                        self.mode == i,
                        RichText::new(tr(v)).size(TITLE_SIZE).color(INK),
                    )
                    .clicked()
                    {
                        self.old_mode = self.mode;
                        self.mode = i;
                        self.warning = false;
                        self.saved = None;
                        if i == AUDIO_ONLY {
                            self.status.clear();
                        } else if i == 0 {
                            self.o.a = full();
                            self.status.clear()
                        } else {
                            self.pick = 1;
                            self.status = if i == 1 {
                                "拖曳選取範圍，Esc 取消"
                            } else {
                                "點選目標視窗，Esc 取消"
                            }
                            .into()
                        }
                    }
                }
            },
        );
        for (i, (label, on)) in [
            ("系統音", &mut self.o.system),
            ("麥克風", &mut self.o.mic),
            ("游標", &mut self.o.cursor),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 24. + i as f32 * 36.;
            if i == 2 && self.mode == AUDIO_ONLY {
                text(&p, at(566., y), "AAC · 48 kHz", 15., INK);
                continue;
            }
            let a = hit(
                u,
                Rect::from_center_size(at(562., y), vec2(154., 33.)),
                label,
            );
            if a.clicked() {
                *on = !*on
            }
            icon(&p, at(504., y), label, INK);
            p.text(
                at(525., y),
                Align2::LEFT_CENTER,
                tr(label),
                FontId::proportional(16.),
                INK,
            );
            let slide = u.ctx().animate_bool(a.id, *on);
            let c = at(621., y);
            let track = Rect::from_center_size(c, vec2(41., 23.));
            if *on {
                for i in 1..=4 {
                    p.rect_filled(
                        track.translate(vec2(0., 2.)).expand(i as f32),
                        16,
                        Color32::from_rgba_unmultiplied(0, 64, 158, 10),
                    );
                }
            }
            glass(&p, track, if *on { 3 } else { 4 });
            if a.hovered() {
                p.rect_stroke(
                    track.expand(2.),
                    15,
                    Stroke::new(1_f32, WHITE),
                    StrokeKind::Outside,
                );
            }
            let dot = c + vec2(18. * slide - 9., 0.);
            p.circle_filled(dot + vec2(0., 1.), 9.7, Color32::from_black_alpha(30));
            glass(&p, Rect::from_center_size(dot, Vec2::splat(18.)), 5);
        }
    }
}
fn drag_timer(u: &Ui, r: Rect) {
    let d = u
        .interact(r, u.id().with("timer"), Sense::drag())
        .on_hover_cursor(CursorIcon::Grab);
    if d.drag_started_by(PointerButton::Primary) {
        u.ctx().send_viewport_cmd(V::StartDrag)
    }
}
pub(super) fn background(u: &Ui) {
    glass(u.painter(), u.max_rect().expand(12.), 0);
}
