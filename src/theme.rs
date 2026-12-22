use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(22, 24, 23);
pub const SIDE: Color32 = Color32::from_rgb(17, 19, 18);
pub const SURFACE: Color32 = Color32::from_rgb(28, 31, 29);
pub const HOVER: Color32 = Color32::from_rgb(36, 40, 37);
pub const BORDER: Color32 = Color32::from_rgb(47, 51, 47);
pub const TEXT: Color32 = Color32::from_rgb(234, 236, 229);
pub const MUTED: Color32 = Color32::from_rgb(141, 149, 140);
pub const DIM: Color32 = Color32::from_rgb(111, 120, 111);
pub const ACCENT: Color32 = Color32::from_rgb(211, 233, 155);
pub const ACCENT_BG: Color32 = Color32::from_rgb(38, 46, 29);
pub const RED: Color32 = Color32::from_rgb(234, 147, 139);
pub const BLUE: Color32 = Color32::from_rgb(146, 186, 221);
pub const AMBER: Color32 = Color32::from_rgb(225, 193, 137);
pub const FONT_MICRO: f32 = 10.0;
pub const FONT_SMALL: f32 = 11.0;
pub const FONT_BODY: f32 = 12.0;
pub const FONT_CONTROL: f32 = 13.0;
pub const FONT_SUBTITLE: f32 = 14.0;
pub const FONT_TITLE: f32 = 20.0;
pub const BODY_CODE_SIZE: f32 = 12.0;
pub const BODY_LINE_HEIGHT: f32 = 21.0;
pub const RESPONSE_CODE_SIZE: f32 = 11.5;
pub const RESPONSE_LINE_HEIGHT: f32 = 19.0;
pub const CONTROL_HEIGHT: f32 = 34.0;
pub const CONTROL_HEIGHT_COMPACT: f32 = 32.0;
pub const MODAL_BUTTON_HEIGHT: f32 = 36.0;

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Geomini".into(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/Geomini/static/Geomini-Regular.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "Space Mono".into(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/Space_Mono/SpaceMono-Regular.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "Geomini Medium".into(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/Geomini/static/Geomini-Medium.ttf"
        ))
        .into(),
    );
    fonts.families.insert(
        FontFamily::Name("Heading".into()),
        vec!["Geomini Medium".into()],
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Geomini".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "Space Mono".into());
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.14;
    style.scroll_animation =
        egui::style::ScrollAnimation::new(1600.0, egui::emath::Rangef::new(0.08, 0.18));
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(FONT_SMALL)),
        (TextStyle::Body, FontId::proportional(FONT_BODY)),
        (TextStyle::Button, FontId::proportional(FONT_BODY)),
        (
            TextStyle::Heading,
            FontId::new(FONT_TITLE, FontFamily::Name("Heading".into())),
        ),
        (TextStyle::Monospace, FontId::monospace(BODY_CODE_SIZE)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.icon_spacing = 6.0;
    style.spacing.combo_height = 240.0;
    style.spacing.interact_size = Vec2::new(28.0, 28.0);
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.window_margin = egui::Margin::same(20);
    style.visuals = egui::Visuals::dark();
    style.visuals.text_cursor.stroke = Stroke::NONE;
    style.visuals.text_cursor.blink = false;
    style.visuals.text_cursor.preview = false;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = SURFACE;
    style.visuals.extreme_bg_color = SIDE;
    style.visuals.faint_bg_color = SURFACE;
    style.visuals.code_bg_color = SIDE;
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.window_corner_radius = 12.into();
    style.visuals.selection.bg_fill = Color32::from_rgb(67, 79, 44);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
    ] {
        widget.bg_fill = SURFACE;
        widget.weak_bg_fill = SURFACE;
        widget.bg_stroke = Stroke::new(1.0_f32, BORDER);
        widget.fg_stroke = Stroke::new(1.0_f32, MUTED);
        widget.corner_radius = 6.into();
    }
    style.visuals.widgets.hovered.bg_fill = HOVER;
    style.visuals.widgets.hovered.corner_radius = 6.into();
    style.visuals.widgets.active.corner_radius = 6.into();
    style.visuals.widgets.hovered.weak_bg_fill = HOVER;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, DIM);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.active.bg_fill = ACCENT_BG;
    style.visuals.widgets.active.weak_bg_fill = ACCENT_BG;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.hyperlink_color = ACCENT;
    ctx.set_style(style);
}

pub fn text(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(value).size(size).color(color)
}

pub fn mono(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    text(value, size, color).monospace()
}

pub fn motion(ui: &egui::Ui, response: &egui::Response, channel: &str, target: bool) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(
        response.id.with(channel),
        target,
        ui.style().animation_time,
        egui::emath::easing::quadratic_out,
    )
}

#[derive(Clone)]
struct ContentTransition {
    key: egui::Id,
    started: f64,
}

pub fn fade_content(ui: &mut egui::Ui, key: impl std::hash::Hash) {
    let duration = ui.style().animation_time as f64;
    if duration <= 0.0 {
        return;
    }
    let id = ui.id().with("content_transition");
    let key = egui::Id::new(key);
    let now = ui.input(|input| input.time);
    let previous = ui
        .ctx()
        .data_mut(|data| data.get_temp::<ContentTransition>(id));
    let state = match previous {
        Some(state) if state.key == key => state,
        Some(_) => ContentTransition { key, started: now },
        None => ContentTransition {
            key,
            started: now - duration,
        },
    };
    let progress = ((now - state.started) / duration).clamp(0.0, 1.0) as f32;
    if progress < 1.0 {
        ui.multiply_opacity(0.78 + 0.22 * egui::emath::easing::quadratic_out(progress));
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, state));
}

pub fn heading(value: impl Into<String>, size: f32) -> RichText {
    text(value, size, TEXT).font(FontId::new(size, FontFamily::Name("Heading".into())))
}

pub fn method_color(method: &str) -> Color32 {
    match method {
        "GET" | "HEAD" => ACCENT,
        "POST" => AMBER,
        "PUT" | "PATCH" => BLUE,
        "DELETE" => RED,
        _ => MUTED,
    }
}

pub fn line(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, BORDER),
    );
}

pub fn pill(ui: &mut egui::Ui, value: &str, color: Color32, fill: Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(mono(value, FONT_MICRO, color));
        });
}

/// Aligns a ComboBox trigger height with adjacent inputs while keeping menu items compact.
pub fn dropdown_scope<R>(
    ui: &mut egui::Ui,
    height: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = height;
        add(ui)
    })
    .inner
}

#[derive(Clone, Copy)]
pub enum Icon {
    Plus,
    Arrow,
    Save,
    Copy,
    Search,
    Trash,
    Clock,
    Folder,
    Close,
    ChevronUp,
    ChevronDown,
    Variables,
    Sidebar,
}

pub fn draw_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.32;
    let stroke = Stroke::new(1.4_f32, color);
    let p = |x: f32, y: f32| c + Vec2::new(x * s, y * s);
    let seg = |a: [f32; 2], b: [f32; 2]| {
        painter.line_segment([p(a[0], a[1]), p(b[0], b[1])], stroke);
    };
    match icon {
        Icon::Sidebar => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-1.0, -0.9), p(1.0, 0.9)),
                2,
                stroke,
                egui::StrokeKind::Inside,
            );
            seg([-0.35, -0.9], [-0.35, 0.9]);
        }
        Icon::Variables => {
            seg([-0.3, -1.0], [-0.8, -1.0]);
            seg([-0.8, -1.0], [-0.8, -0.2]);
            seg([-0.8, -0.2], [-1.0, 0.0]);
            seg([-1.0, 0.0], [-0.8, 0.2]);
            seg([-0.8, 0.2], [-0.8, 1.0]);
            seg([-0.8, 1.0], [-0.3, 1.0]);
            seg([0.3, -1.0], [0.8, -1.0]);
            seg([0.8, -1.0], [0.8, -0.2]);
            seg([0.8, -0.2], [1.0, 0.0]);
            seg([1.0, 0.0], [0.8, 0.2]);
            seg([0.8, 0.2], [0.8, 1.0]);
            seg([0.8, 1.0], [0.3, 1.0]);
        }
        Icon::ChevronUp => {
            seg([-0.7, 0.3], [0.0, -0.4]);
            seg([0.0, -0.4], [0.7, 0.3]);
        }
        Icon::ChevronDown => {
            seg([-0.7, -0.3], [0.0, 0.4]);
            seg([0.0, 0.4], [0.7, -0.3]);
        }
        Icon::Plus => {
            seg([-1.0, 0.0], [1.0, 0.0]);
            seg([0.0, -1.0], [0.0, 1.0]);
        }
        Icon::Arrow => {
            seg([-1.0, 0.0], [1.0, 0.0]);
            seg([0.2, -0.8], [1.0, 0.0]);
            seg([0.2, 0.8], [1.0, 0.0]);
        }
        Icon::Close => {
            seg([-0.7, -0.7], [0.7, 0.7]);
            seg([0.7, -0.7], [-0.7, 0.7]);
        }
        Icon::Copy => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-0.35, -0.4), p(0.9, 1.0)),
                1,
                stroke,
                egui::StrokeKind::Inside,
            );
            seg([-0.8, 0.4], [-0.8, -0.9]);
            seg([-0.8, -0.9], [0.4, -0.9]);
        }
        Icon::Save => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-0.9, -0.9), p(0.9, 0.9)),
                1,
                stroke,
                egui::StrokeKind::Inside,
            );
            seg([-0.4, -0.9], [-0.4, -0.1]);
            seg([-0.4, -0.1], [0.4, -0.1]);
            seg([0.4, -0.1], [0.4, -0.9]);
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-0.45, 0.3), p(0.45, 0.9)),
                0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Search => {
            painter.circle_stroke(p(-0.2, -0.2), s * 0.65, stroke);
            seg([0.3, 0.3], [0.95, 0.95]);
        }
        Icon::Trash => {
            seg([-1.0, -0.6], [1.0, -0.6]);
            seg([-0.4, -0.9], [0.4, -0.9]);
            seg([-0.7, -0.5], [-0.6, 0.9]);
            seg([-0.6, 0.9], [0.6, 0.9]);
            seg([0.6, 0.9], [0.7, -0.5]);
        }
        Icon::Clock => {
            painter.circle_stroke(c, s, stroke);
            seg([0.0, -0.6], [0.0, 0.0]);
            seg([0.0, 0.0], [0.5, 0.3]);
        }
        Icon::Folder => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(-1.0, -0.5), p(1.0, 0.9)),
                2,
                stroke,
                egui::StrokeKind::Inside,
            );
            seg([-1.0, -0.5], [-1.0, -0.9]);
            seg([-1.0, -0.9], [-0.2, -0.9]);
            seg([-0.2, -0.9], [0.2, -0.5]);
        }
    }
}

pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
    });
    let hover = motion(ui, &response, "hover", response.hovered());
    ui.painter()
        .rect_filled(rect, 5, Color32::TRANSPARENT.lerp_to_gamma(HOVER, hover));
    draw_icon(
        ui.painter(),
        rect.shrink(5.0),
        icon,
        MUTED.lerp_to_gamma(TEXT, hover),
    );
    response.on_hover_text(tooltip)
}

pub fn action_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    primary: bool,
    width: f32,
) -> egui::Response {
    action_button_sized(ui, icon, label, primary, Vec2::new(width, CONTROL_HEIGHT))
}

pub fn action_button_sized(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    primary: bool,
    size: Vec2,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let focused = response.has_focus();
    let hover = motion(ui, &response, "hover", response.hovered());
    let pressed = motion(
        ui,
        &response,
        "pressed",
        response.is_pointer_button_down_on(),
    );
    let fill = if primary {
        ACCENT
            .lerp_to_gamma(Color32::from_rgb(223, 241, 178), hover)
            .lerp_to_gamma(Color32::from_rgb(192, 214, 139), pressed * 0.45)
    } else {
        SURFACE
            .lerp_to_gamma(HOVER, hover)
            .lerp_to_gamma(ACCENT_BG, pressed * 0.5)
    };
    let color = if primary { SIDE } else { TEXT };
    ui.painter().rect(
        rect,
        7,
        fill,
        Stroke::new(1.0_f32, if primary || focused { ACCENT } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        egui::Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        icon,
        color,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 36.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_CONTROL),
        color,
    );
    response
}

pub fn tab(ui: &mut egui::Ui, label: &str, active: bool, count: Option<usize>) -> egui::Response {
    let width = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(FONT_CONTROL), TEXT)
        .size()
        .x
        + 24.0
        + if count.is_some() { 22.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let hover = motion(ui, &response, "hover", response.hovered());
    let selected = motion(ui, &response, "selected", active);
    ui.painter().rect_filled(
        rect.shrink2(Vec2::new(0.0, 4.0)),
        5,
        Color32::TRANSPARENT.lerp_to_gamma(SURFACE, hover),
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_CONTROL),
        MUTED.lerp_to_gamma(TEXT, selected),
    );
    if let Some(count) = count {
        ui.painter().text(
            rect.right_center() - Vec2::new(12.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::monospace(FONT_MICRO),
            DIM.lerp_to_gamma(ACCENT, selected),
        );
    }
    if selected > 0.0 {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(2.0_f32, ACCENT.gamma_multiply(selected)),
        );
    }
    response
}

pub fn brand(painter: &egui::Painter, rect: egui::Rect) {
    let c = rect.center();
    painter.rect_filled(rect, 9, ACCENT_BG);
    painter.circle_filled(c + Vec2::new(-2.0, -2.0), 8.0, ACCENT);
    painter.line_segment(
        [c + Vec2::new(3.0, 4.0), c + Vec2::new(8.0, 10.0)],
        Stroke::new(4.0_f32, ACCENT),
    );
    painter.circle_filled(c + Vec2::new(10.0, -10.0), 3.0, TEXT);
}

pub fn code_job(code: &str, json: bool) -> egui::text::LayoutJob {
    code_job_sized(code, json, BODY_CODE_SIZE, BODY_LINE_HEIGHT)
}

pub fn code_job_sized(code: &str, json: bool, size: f32, height: f32) -> egui::text::LayoutJob {
    use crate::json::Kind;
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    let fmt = |color| TextFormat {
        font_id: FontId::monospace(size),
        color,
        line_height: Some(height),
        ..Default::default()
    };
    if !json {
        job.append(code, 0.0, fmt(TEXT));
        return job;
    }
    let tokens = crate::json::tokens(code);
    for token in tokens {
        let color = match token.kind {
            Kind::String => {
                if code[token.range.end..].trim_start().starts_with(':') {
                    BLUE
                } else {
                    ACCENT
                }
            }
            Kind::Number => AMBER,
            Kind::Literal => Color32::from_rgb(194, 163, 218),
            Kind::Template => AMBER,
            Kind::Invalid => RED,
            _ => MUTED,
        };
        job.append(&code[token.range], 0.0, fmt(color));
    }
    job
}
