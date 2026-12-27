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
pub const SELECTED: Color32 = Color32::from_rgb(38, 46, 29);
pub const RED: Color32 = Color32::from_rgb(234, 147, 139);
pub const BLUE: Color32 = Color32::from_rgb(146, 186, 221);
pub const AMBER: Color32 = Color32::from_rgb(225, 193, 137);
pub const VIOLET: Color32 = Color32::from_rgb(194, 163, 218);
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
    style.visuals.menu_corner_radius = 10.into();
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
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
    style.visuals.widgets.active.bg_fill = SELECTED;
    style.visuals.widgets.active.weak_bg_fill = SELECTED;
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

pub fn pill(ui: &mut egui::Ui, value: &str, color: Color32) {
    let font = FontId::new(FONT_SMALL, FontFamily::Name("Heading".into()));
    let galley = ui.painter().layout_no_wrap(value.into(), font, color);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + Vec2::new(18.0, 9.0), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, value));
    ui.painter()
        .rect_filled(rect, 8, color.gamma_multiply(0.14));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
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

/// Single-line text that ends with an ellipsis instead of leaving its column.
pub fn truncated(
    ui: &egui::Ui,
    left_center: egui::Pos2,
    value: &str,
    font: FontId,
    color: Color32,
    width: f32,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(value.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    ui.painter().galley(
        left_center - Vec2::new(0.0, galley.size().y / 2.0),
        galley,
        color,
    );
}

/// Drop the resting fill and border so a control sits inside another surface.
pub fn quiet(ui: &mut egui::Ui) {
    let widget = &mut ui.visuals_mut().widgets.inactive;
    widget.weak_bg_fill = Color32::TRANSPARENT;
    widget.bg_stroke = Stroke::NONE;
    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
}

pub fn combo(id: impl std::hash::Hash) -> egui::ComboBox {
    egui::ComboBox::from_id_salt(id).icon(|ui, rect, visuals, _open| {
        draw_icon(
            ui.painter(),
            egui::Rect::from_center_size(rect.center(), Vec2::splat(13.0)),
            Icon::ChevronDown,
            visuals.fg_stroke.color,
        );
    })
}

/// Mutually exclusive choices on one track. Returns the index that was clicked.
pub fn segmented(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    labels: &[&str],
    selected: usize,
    full_width: bool,
) -> Option<usize> {
    let font = FontId::proportional(FONT_BODY);
    let mut widths: Vec<f32> = labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap((*label).into(), font.clone(), TEXT)
                .size()
                .x
                + 24.0
        })
        .collect();
    if full_width {
        widths.fill((ui.available_width() - 6.0) / labels.len() as f32);
    }
    let size = Vec2::new(widths.iter().sum::<f32>() + 6.0, CONTROL_HEIGHT_COMPACT);
    let (track, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        track,
        8,
        SIDE,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    let id = ui.id().with(id);
    let mut clicked = None;
    let mut left = track.left() + 3.0;
    for (index, (label, width)) in labels.iter().zip(widths).enumerate() {
        let rect = egui::Rect::from_min_size(
            egui::pos2(left, track.top() + 3.0),
            Vec2::new(width, track.height() - 6.0),
        );
        left += width;
        let response = ui.interact(rect, id.with(index), egui::Sense::click());
        let active = index == selected;
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                ui.is_enabled(),
                active,
                *label,
            )
        });
        let chosen = motion(ui, &response, "selected", active);
        let hover = motion(ui, &response, "hover", response.hovered());
        ui.painter()
            .rect_filled(rect, 6, Color32::TRANSPARENT.lerp_to_gamma(HOVER, chosen));
        focus_ring(ui, &response, rect, 6);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            MUTED.lerp_to_gamma(TEXT, chosen.max(hover)),
        );
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

fn focus_ring(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5_f32, ACCENT),
            egui::StrokeKind::Inside,
        );
    }
}

/// `label` always names the control for assistive tech; `show_label` paints it.
pub fn check_box(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    show_label: bool,
) -> egui::Response {
    const BOX: f32 = 16.0;
    let galley = show_label.then(|| {
        ui.painter()
            .layout_no_wrap(label.into(), FontId::proportional(FONT_BODY), MUTED)
    });
    let width = BOX + galley.as_ref().map_or(0.0, |galley| galley.size().x + 8.0);
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });
    let on = motion(ui, &response, "on", *value);
    let hover = motion(ui, &response, "hover", response.hovered());
    let mark = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - BOX / 2.0),
        Vec2::splat(BOX),
    );
    ui.painter().rect(
        mark,
        4,
        SIDE.lerp_to_gamma(BORDER, on),
        Stroke::new(1.0_f32, BORDER.lerp_to_gamma(DIM, hover.max(on * 0.6))),
        egui::StrokeKind::Inside,
    );
    focus_ring(ui, &response, mark, 4);
    if on > 0.0 {
        ui.painter().line(
            vec![
                mark.min + Vec2::new(4.2, 8.2),
                mark.min + Vec2::new(7.0, 11.0),
                mark.min + Vec2::new(11.8, 5.4),
            ],
            Stroke::new(1.6_f32, TEXT.gamma_multiply(on)),
        );
    }
    if let Some(galley) = galley {
        let position = egui::pos2(mark.right() + 8.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(position, galley, MUTED);
    }
    response
}

#[derive(Clone, Copy)]
pub enum Icon {
    Plus,
    Arrow,
    Save,
    Copy,
    Search,
    Trash,
    Close,
    ChevronUp,
    ChevronDown,
    ChevronRight,
    Sidebar,
    NewFolder,
    Import,
    FoldAll,
    UnfoldAll,
    Wrap,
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
        Icon::NewFolder => {
            painter.line(
                vec![
                    p(0.2, 0.8),
                    p(-1.0, 0.8),
                    p(-1.0, -0.8),
                    p(-0.3, -0.8),
                    p(0.05, -0.4),
                    p(1.0, -0.4),
                    p(1.0, 0.0),
                ],
                stroke,
            );
            seg([0.75, 0.3], [0.75, 1.2]);
            seg([0.3, 0.75], [1.2, 0.75]);
        }
        Icon::Import => {
            seg([0.0, -1.0], [0.0, 0.35]);
            seg([-0.5, -0.15], [0.0, 0.35]);
            seg([0.5, -0.15], [0.0, 0.35]);
            painter.line(
                vec![p(-1.0, 0.3), p(-1.0, 0.95), p(1.0, 0.95), p(1.0, 0.3)],
                stroke,
            );
        }
        Icon::FoldAll => {
            painter.line(vec![p(-0.6, -1.0), p(0.0, -0.4), p(0.6, -1.0)], stroke);
            painter.line(vec![p(-0.6, 1.0), p(0.0, 0.4), p(0.6, 1.0)], stroke);
        }
        Icon::UnfoldAll => {
            painter.line(vec![p(-0.6, -0.4), p(0.0, -1.0), p(0.6, -0.4)], stroke);
            painter.line(vec![p(-0.6, 0.4), p(0.0, 1.0), p(0.6, 0.4)], stroke);
        }
        Icon::Wrap => {
            seg([-1.0, -0.8], [1.0, -0.8]);
            painter.line(
                vec![
                    p(-1.0, 0.0),
                    p(0.7, 0.0),
                    p(1.0, 0.3),
                    p(0.7, 0.7),
                    p(0.0, 0.7),
                ],
                stroke,
            );
            seg([0.35, 0.35], [0.0, 0.7]);
            seg([0.35, 1.05], [0.0, 0.7]);
            seg([-1.0, 0.7], [-0.5, 0.7]);
        }
        Icon::ChevronUp => {
            seg([-0.7, 0.3], [0.0, -0.4]);
            seg([0.0, -0.4], [0.7, 0.3]);
        }
        Icon::ChevronRight => {
            seg([-0.3, -0.7], [0.4, 0.0]);
            seg([0.4, 0.0], [-0.3, 0.7]);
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
    }
}

pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    icon_control(ui, icon, tooltip, None)
}

pub fn icon_toggle(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    value: &mut bool,
) -> egui::Response {
    let response = icon_control(ui, icon, tooltip, Some(*value));
    if response.clicked() {
        *value = !*value;
    }
    response
}

fn icon_control(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    toggled: Option<bool>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
    response.widget_info(|| match toggled {
        Some(value) => {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), value, tooltip)
        }
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip),
    });
    let hover = motion(ui, &response, "hover", response.hovered());
    let on = motion(ui, &response, "on", toggled.unwrap_or(false));
    ui.painter().rect_filled(
        rect,
        7,
        Color32::TRANSPARENT.lerp_to_gamma(HOVER, hover.max(on)),
    );
    focus_ring(ui, &response, rect, 7);
    draw_icon(
        ui.painter(),
        rect.shrink(5.0),
        icon,
        MUTED.lerp_to_gamma(TEXT, hover.max(on)),
    );
    response.on_hover_text(tooltip)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Primary,
    Quiet,
    Danger,
    DangerQuiet,
}

pub fn button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    tone: Tone,
    min_size: Vec2,
) -> egui::Response {
    const ICON: f32 = 17.0;
    let (fill, color) = match tone {
        Tone::Primary => (ACCENT, SIDE),
        Tone::Danger => (RED, SIDE),
        Tone::Quiet => (SURFACE, TEXT),
        Tone::DangerQuiet => (SURFACE, RED),
    };
    let solid = matches!(tone, Tone::Primary | Tone::Danger);
    let galley = ui.painter().layout_no_wrap(
        label.into(),
        FontId::new(FONT_CONTROL, FontFamily::Name("Heading".into())),
        color,
    );
    let lead = if icon.is_some() { ICON + 7.0 } else { 0.0 };
    let content = lead + galley.size().x;
    let size = Vec2::new(min_size.x.max(content + 28.0), min_size.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let hover = motion(ui, &response, "hover", response.hovered());
    let held = response.is_pointer_button_down_on();
    let pressed = motion(ui, &response, "pressed", held);
    let lifted = if solid {
        fill.lerp_to_gamma(Color32::WHITE, 0.22)
    } else {
        HOVER
    };
    ui.painter().rect(
        rect,
        8,
        fill.lerp_to_gamma(lifted, hover)
            .lerp_to_gamma(SIDE, pressed * 0.18),
        if solid {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, BORDER)
        },
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.0),
            6,
            Stroke::new(1.5_f32, if solid { SIDE } else { ACCENT }),
            egui::StrokeKind::Inside,
        );
    }
    let left = rect.center().x - content / 2.0;
    if let Some(icon) = icon {
        draw_icon(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(left + ICON / 2.0, rect.center().y),
                Vec2::splat(ICON),
            ),
            icon,
            color,
        );
    }
    let position = egui::pos2(left + lead, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(position, galley, color);
    response
}

pub fn tab(ui: &mut egui::Ui, label: &str, active: bool, count: Option<usize>) -> egui::Response {
    let font = FontId::proportional(FONT_CONTROL);
    let label_width = ui
        .painter()
        .layout_no_wrap(label.into(), font.clone(), TEXT)
        .size()
        .x;
    let count = count.filter(|count| *count > 0).map(|c| c.to_string());
    let badge = count
        .as_ref()
        .map_or(0.0, |count| 12.0 + count.len() as f32 * 6.0);
    let width = label_width + 20.0 + if badge > 0.0 { badge + 6.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    let hover = motion(ui, &response, "hover", response.hovered());
    let selected = motion(ui, &response, "selected", active);
    let color = MUTED.lerp_to_gamma(TEXT, selected.max(hover));
    focus_ring(ui, &response, rect.shrink2(Vec2::new(0.0, 5.0)), 6);
    ui.painter().text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    if let Some(count) = count {
        let area = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 10.0 - badge / 2.0, rect.center().y),
            Vec2::new(badge, 17.0),
        );
        ui.painter().rect_filled(area, 8, HOVER);
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            count,
            FontId::proportional(FONT_MICRO),
            color,
        );
    }
    if selected > 0.0 {
        let half = (rect.width() / 2.0 - 10.0) * selected;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.center().x - half, rect.bottom() - 2.0),
                egui::pos2(rect.center().x + half, rect.bottom() + 1.0),
            ),
            1,
            ACCENT,
        );
    }
    response
}

fn paddle(painter: &egui::Painter, center: egui::Pos2, radius: f32, handle: Vec2) {
    let handle = handle.normalized();
    painter.line_segment(
        [
            center + handle * radius * 0.8,
            center + handle * radius * 1.95,
        ],
        Stroke::new(radius * 0.52, ACCENT),
    );
    painter.circle_filled(center, radius, ACCENT);
}

pub fn brand(painter: &egui::Painter, rect: egui::Rect) {
    let unit = rect.width() / 36.0;
    let c = rect.center();
    paddle(
        painter,
        c + Vec2::new(-3.0, -2.0) * unit,
        10.5 * unit,
        Vec2::new(0.75, 0.85),
    );
    painter.circle_filled(c + Vec2::new(12.0, -10.0) * unit, 3.5 * unit, TEXT);
}

/// The splitter between request and response, drawn as the table's net.
pub fn net(painter: &egui::Painter, rect: egui::Rect, grip: f32) {
    let mesh = Stroke::new(1.0_f32, TEXT.gamma_multiply(0.09));
    let tape = rect.top() + 3.0;
    let mut x = rect.left() + 5.0;
    while x < rect.right() {
        painter.vline(x, tape..=rect.bottom(), mesh);
        x += 5.0;
    }
    for y in [tape + 4.0, tape + 8.0] {
        painter.hline(rect.x_range(), y, mesh);
    }
    painter.hline(
        rect.x_range(),
        tape,
        Stroke::new(2.0_f32, TEXT.gamma_multiply(0.38)),
    );
    for x in [rect.left(), rect.right()] {
        painter.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(x, rect.center().y),
                Vec2::new(4.0, rect.height() + 2.0),
            ),
            2,
            MUTED,
        );
    }
    painter.rect_filled(
        egui::Rect::from_center_size(egui::pos2(rect.center().x, tape), Vec2::new(40.0, 6.0)),
        3,
        MUTED.lerp_to_gamma(ACCENT, grip),
    );
}

#[derive(Clone, Copy)]
pub enum Rally {
    /// Ball at rest beside the paddle, waiting for a serve.
    Ready,
    /// Seconds since the request was sent.
    Playing(f32),
    /// The ball stopped at the net.
    Failed,
}

/// Height of a shot travelling 0..1 across the table: over the net, one bounce.
fn shot_height(at: f32) -> f32 {
    const BOUNCE: f32 = 0.74;
    const PADDLE: f32 = 0.42;
    if at < BOUNCE {
        let s = at / BOUNCE;
        PADDLE * (1.0 - s) + 2.4 * s * (1.0 - s)
    } else {
        let s = (at - BOUNCE) / (1.0 - BOUNCE);
        PADDLE * s + 0.7 * s * (1.0 - s)
    }
}

pub fn rally(ui: &mut egui::Ui, state: Rally) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(260.0, 78.0), egui::Sense::hover());
    let painter = ui.painter();
    let table = rect.bottom() - 10.0;
    let (left, right) = (rect.left() + 26.0, rect.right() - 26.0);
    let spot = |at: f32, height: f32| {
        egui::pos2(
            egui::lerp(left + 12.0..=right - 12.0, at),
            table - 5.0 - height * 52.0,
        )
    };
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(left, table), egui::pos2(right, table + 4.0)),
        1,
        TEXT.gamma_multiply(0.8),
    );
    painter.vline(
        rect.center().x,
        table - 17.0..=table,
        Stroke::new(2.0_f32, MUTED),
    );
    for (x, lean) in [(left - 8.0, -0.4), (right + 8.0, 0.4)] {
        paddle(
            painter,
            egui::pos2(x, table - 28.0),
            10.0,
            Vec2::new(lean, 1.0),
        );
    }
    const SHOT_SECONDS: f32 = 0.85;
    let shot = match state {
        Rally::Playing(seconds) => seconds / SHOT_SECONDS,
        Rally::Ready | Rally::Failed => 0.0,
    };
    let returning = shot as u64 % 2 == 1;
    let along = |at: f32| spot(if returning { 1.0 - at } else { at }, shot_height(at));
    let (ball, color) = if matches!(state, Rally::Failed) {
        (egui::pos2(rect.center().x - 8.0, table - 5.0), RED)
    } else {
        for step in 1..26 {
            painter.circle_filled(along(step as f32 / 26.0), 1.0, DIM.gamma_multiply(0.7));
        }
        (along(shot.fract()), TEXT)
    };
    painter.circle_filled(ball, 5.0, color);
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
            Kind::Literal => VIOLET,
            Kind::Template => AMBER,
            // The fold marker stands in for hidden lines; it is not an error.
            Kind::Invalid if &code[token.range.clone()] == "…" => DIM,
            Kind::Invalid => RED,
            _ => MUTED,
        };
        job.append(&code[token.range], 0.0, fmt(color));
    }
    job
}
