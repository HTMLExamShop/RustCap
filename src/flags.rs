use eframe::egui::*;

pub fn paint(ui: &Ui, rect: Rect, code: &str) {
    let p = ui.painter();
    let c = rect.left_center() + vec2(14., 0.);
    let data: &[u8] = match code {
        "zh" => include_bytes!("../design/flags/tw.png"),
        "en" => include_bytes!("../design/flags/us.png"),
        "hi" => include_bytes!("../design/flags/in.png"),
        "es" => include_bytes!("../design/flags/es.png"),
        "ar" => include_bytes!("../design/flags/sa.png"),
        "fr" => include_bytes!("../design/flags/fr.png"),
        "bn" => include_bytes!("../design/flags/bd.png"),
        "pt" => include_bytes!("../design/flags/br.png"),
        "id" => include_bytes!("../design/flags/id.png"),
        "ur" => include_bytes!("../design/flags/pk.png"),
        _ => {
            let stroke = Stroke::new(1_f32, super::BLUE);
            p.circle_stroke(c, 6., stroke);
            p.add(Shape::ellipse_stroke(c, vec2(2.6, 6.), stroke));
            p.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], stroke);
            return;
        }
    };
    let id = Id::new(("flag", code));
    let texture = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let icon = eframe::icon_data::from_png_bytes(data).expect("embedded flag");
            let image = ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            let handle = ui.ctx().load_texture(code, image, TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, handle.clone()));
            handle
        });
    let area = Rect::from_center_size(c, vec2(19., 19. / texture.aspect_ratio()));
    p.image(
        texture.id(),
        area,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    p.rect_stroke(
        area,
        0,
        Stroke::new(0.5_f32, Color32::from_black_alpha(48)),
        StrokeKind::Inside,
    );
}
pub fn choice(ui: &mut Ui, current: &mut String, code: &str, label: &str) {
    let r = ui.selectable_label(current == code, padded(ui, label));
    paint(ui, r.rect, code);
    if r.clicked() {
        *current = code.to_owned();
    }
}
pub fn padded(ui: &Ui, label: &str) -> text::LayoutJob {
    let mut job = text::LayoutJob::default();
    job.append(
        label,
        26.,
        TextFormat::simple(TextStyle::Button.resolve(ui.style()), super::DARK),
    );
    job
}
