//! Request tabs and editable fields; domain validation stays in model/template.
use super::{PingPong, RequestTab, shortcut};
use crate::{
    model::{self, AuthKind, BodyKind, KeyLocation, Pair},
    theme::*,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, ScrollArea, Sense, Stroke,
    TextEdit, Vec2,
};

const SEND_WIDTH: f32 = 108.0;

impl PingPong {
    pub(super) fn request_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let row_height = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_COMPACT;
        ui.horizontal(|ui| {
            let mut collection = self.workspace.draft.collection_id;
            combo("request_collection")
                .width(110.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .selected_text(text(
                    self.workspace.collection_name(collection),
                    FONT_SMALL,
                    MUTED,
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut collection, None, "Unfiled");
                    for item in &self.workspace.collections {
                        ui.selectable_value(&mut collection, Some(item.id), &item.name);
                    }
                });
            self.workspace.draft.collection_id = collection;
            ui.label(text("/", FONT_SUBTITLE, DIM));
            let title_width = (ui.available_width()
                - if self.workspace.dirty() { 290.0 } else { 196.0 })
            .max(200.0);
            let output = TextEdit::singleline(&mut self.workspace.draft.name)
                .font(FontId::new(18.0, egui::FontFamily::Name("Heading".into())))
                .frame(false)
                .margin(Margin::ZERO)
                .desired_width(title_width)
                .hint_text("Untitled request")
                .show(ui);
            crate::editor::paint_caret(ui, &output, 18.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(
                    ui,
                    Some(Icon::Save),
                    "Save",
                    Tone::Quiet,
                    Vec2::new(86.0, CONTROL_HEIGHT_COMPACT),
                )
                .on_hover_text(shortcut("S"))
                .clicked()
                {
                    self.save_request();
                }
                if button(
                    ui,
                    Some(Icon::Copy),
                    "cURL",
                    Tone::Quiet,
                    Vec2::new(90.0, CONTROL_HEIGHT_COMPACT),
                )
                .on_hover_text("Preview this request as a cURL command")
                .clicked()
                {
                    self.preview_curl(&self.workspace.draft.clone());
                }
                if self.workspace.dirty() {
                    pill(ui, "Unsaved", AMBER);
                }
            });
        });
        ui.add_space(8.0);
        ui.spacing_mut().interact_size.y = 36.0;
        let mut editing_url = false;
        let address = Frame::new()
                .fill(SIDE)
                .corner_radius(12)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::same(5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.scope(|ui| {
                        quiet(ui);
                        combo("http_method")
                            .width(88.0)
                            .selected_text(mono(
                                &self.workspace.draft.method,
                                FONT_BODY,
                                method_color(&self.workspace.draft.method),
                            ))
                            .show_ui(ui, |ui| {
                                for method in model::METHODS {
                                    ui.selectable_value(
                                        &mut self.workspace.draft.method,
                                        method.into(),
                                        mono(method, FONT_BODY, method_color(method)),
                                    );
                                }
                            });
                        });
                        let (divider, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 20.0), Sense::hover());
                        ui.painter().vline(
                            divider.center().x,
                            divider.y_range(),
                            Stroke::new(1.0_f32, BORDER),
                        );
                        let variables = crate::completion::variables(
                            &self.workspace,
                            self.workspace.draft.collection_id,
                        );
                        let id = ui.make_persistent_id("url_input");
                        let url_focused = ui.memory(|memory| memory.has_focus(id));
                        let pasted = ui.input(|input| {
                            if !url_focused { return None; }
                            input.events.iter().find_map(|event| match event {
                                egui::Event::Paste(value) if crate::curl::is_command(value) => Some(value.clone()),
                                _ => None,
                            })
                        });
                        if let Some(command) = pasted {
                            ui.input_mut(|input| input.events.retain(|event| !matches!(event, egui::Event::Paste(value) if value == &command)));
                            match crate::curl::parse(&command) {
                                Ok(mut request) => {
                                    request.id = self.workspace.draft.id;
                                    request.name = self.workspace.draft.name.clone();
                                    request.collection_id = self.workspace.draft.collection_id;
                                    self.workspace.draft = request;
                                    self.request_tab = if self.workspace.draft.body_kind == BodyKind::None { RequestTab::Params } else { RequestTab::Body };
                                    self.notify("cURL imported. Review the request, then Send.");
                                }
                                Err(error) => self.notify(&format!("Could not import cURL: {error}")),
                            }
                        }
                        let completed =
                            crate::completion::before(ui, id, &mut self.workspace.draft.url);
                        let mut output = TextEdit::singleline(&mut self.workspace.draft.url)
                            .id(id)
                            .font(FontId::monospace(FONT_BODY))
                            .frame(false)
                            .margin(Margin::ZERO)
                            .vertical_align(Align::Center)
                            .hint_text("Enter a URL or paste a cURL command")
                            .desired_width((ui.available_width() - SEND_WIDTH - 12.0).max(100.0))
                            .min_size(Vec2::new(0.0, 36.0))
                            .show(ui);
                        crate::completion::after_with_caret_height(
                            ui,
                            &mut self.workspace.draft.url,
                            &mut output,
                            &variables,
                            Some(18.0),
                        );
                        let input = output.response;
                        editing_url = input.has_focus();
                        if self.focus_url {
                            input.request_focus();
                            self.focus_url = false;
                        }
                        if input.changed() || completed {
                            self.workspace.draft.sync_params_from_url();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if self.pending.is_some() { "Sending" } else { "Send" };
                            if button(ui, Some(Icon::Arrow), label, Tone::Primary, Vec2::new(SEND_WIDTH, 36.0))
                                .on_hover_text(shortcut("↵"))
                                .clicked()
                            {
                                self.send(ctx);
                            }
                        });
                    });
                }).response;
        ui.spacing_mut().interact_size.y = row_height;
        if editing_url {
            ui.painter().rect_stroke(
                address.rect,
                12,
                Stroke::new(1.5_f32, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        ui.add_space(4.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let param_count = self
                    .workspace
                    .draft
                    .params
                    .iter()
                    .filter(|p| p.enabled && !p.key.is_empty())
                    .count();
                let header_count = self
                    .workspace
                    .draft
                    .headers
                    .iter()
                    .filter(|p| p.enabled && !p.key.is_empty())
                    .count();
                if tab(
                    ui,
                    "Params",
                    self.request_tab == RequestTab::Params,
                    Some(param_count),
                )
                .clicked()
                {
                    self.request_tab = RequestTab::Params;
                }
                if tab(
                    ui,
                    "Authorization",
                    self.request_tab == RequestTab::Authorization,
                    if self.workspace.draft.auth.kind == AuthKind::None {
                        None
                    } else {
                        Some(1)
                    },
                )
                .clicked()
                {
                    self.request_tab = RequestTab::Authorization;
                }
                if tab(
                    ui,
                    "Headers",
                    self.request_tab == RequestTab::Headers,
                    Some(header_count),
                )
                .clicked()
                {
                    self.request_tab = RequestTab::Headers;
                }
                if tab(ui, "Body", self.request_tab == RequestTab::Body, None).clicked() {
                    self.request_tab = RequestTab::Body;
                }
            });
            line(ui);
        });
        if ui.available_height() < 32.0 {
            return;
        }
        let variables =
            crate::completion::variables(&self.workspace, self.workspace.draft.collection_id);
        fade_content(ui, self.request_tab as u8);
        match self.request_tab {
            RequestTab::Params => {
                if pair_editor(
                    ui,
                    &mut self.workspace.draft.params,
                    true,
                    &variables,
                    &mut self.param_columns,
                ) {
                    self.workspace.draft.sync_url_from_params();
                }
            }
            RequestTab::Authorization => self.authorization_editor(ui),
            RequestTab::Headers => {
                pair_editor(
                    ui,
                    &mut self.workspace.draft.headers,
                    false,
                    &variables,
                    &mut self.header_columns,
                );
            }
            RequestTab::Body => self.body_editor(ui),
        }
    }

    fn authorization_editor(&mut self, ui: &mut egui::Ui) {
        let variables =
            crate::completion::variables(&self.workspace, self.workspace.draft.collection_id);
        ScrollArea::vertical()
            .id_salt("authorization_scroll")
            .max_height(ui.available_height())
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let auth = &mut self.workspace.draft.auth;
                const KINDS: [AuthKind; 4] = [
                    AuthKind::None,
                    AuthKind::Bearer,
                    AuthKind::Basic,
                    AuthKind::ApiKey,
                ];
                let selected = KINDS.iter().position(|kind| *kind == auth.kind);
                if let Some(index) = segmented(
                    ui,
                    "authorization_type",
                    &KINDS.map(auth_label),
                    selected.unwrap_or(0),
                    false,
                ) {
                    auth.kind = KINDS[index];
                }
                ui.add_space(4.0);
                fade_content(ui, auth.kind as u8);
                match auth.kind {
                    AuthKind::None => {
                        ui.label(text(
                            "This request is sent without credentials.",
                            FONT_BODY,
                            TEXT,
                        ));
                        ui.label(text(
                            "Choose a type above if your API requires them.",
                            FONT_BODY,
                            DIM,
                        ));
                    }
                    AuthKind::Bearer => {
                        auth_field(
                            ui,
                            "Bearer token",
                            &mut auth.token,
                            !self.reveal_auth,
                            "Paste a token or use {{access_token}}",
                            &variables,
                        );
                        ui.label(mono("Authorization: Bearer <token>", FONT_SMALL, DIM));
                    }
                    AuthKind::Basic => {
                        ui.columns(2, |columns| {
                            auth_field(
                                &mut columns[0],
                                "Username",
                                &mut auth.username,
                                false,
                                "Username or {{username}}",
                                &variables,
                            );
                            auth_field(
                                &mut columns[1],
                                "Password",
                                &mut auth.password,
                                !self.reveal_auth,
                                "Password or {{password}}",
                                &variables,
                            );
                        });
                        ui.label(text(
                            "Adds a Basic Authorization header to this request.",
                            FONT_SMALL,
                            DIM,
                        ));
                    }
                    AuthKind::ApiKey => {
                        ui.columns(2, |columns| {
                            auth_field(
                                &mut columns[0],
                                "Key name",
                                &mut auth.key,
                                false,
                                "X-API-Key",
                                &variables,
                            );
                            auth_field(
                                &mut columns[1],
                                "Value",
                                &mut auth.value,
                                !self.reveal_auth,
                                "API key or {{api_key}}",
                                &variables,
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.set_min_height(32.0);
                            ui.label(text("Add to", FONT_BODY, MUTED));
                            let query = usize::from(auth.location == KeyLocation::Query);
                            match segmented(
                                ui,
                                "api_key_location",
                                &["Headers", "Query params"],
                                query,
                                false,
                            ) {
                                Some(0) => auth.location = KeyLocation::Header,
                                Some(_) => auth.location = KeyLocation::Query,
                                None => {}
                            }
                        });
                    }
                }
                if auth.kind != AuthKind::None {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        check_box(ui, &mut self.reveal_auth, "Show credentials", true);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(mono("{{name}}", FONT_SMALL, AMBER));
                            ui.label(text("Fields accept variables like", FONT_SMALL, DIM));
                        });
                    });
                }
            });
    }

    fn body_status(&mut self) -> (String, Color32) {
        let body = &self.workspace.draft.body;
        let empty = body.trim().is_empty();
        if self.body_check.as_ref().is_none_or(|(old, _)| old != body) {
            let validation = if empty {
                Ok(())
            } else {
                crate::json::validate(body, true)
            };
            self.body_check = Some((body.clone(), validation));
        }
        match self.body_check.as_ref().map(|(_, result)| result) {
            Some(Err(error)) => (error.to_string(), RED),
            _ if empty => ("No request body".into(), DIM),
            _ if body.contains("{{") => {
                ("Checked again once variables are filled in".into(), AMBER)
            }
            _ => ("Valid JSON".into(), ACCENT),
        }
    }

    fn body_editor(&mut self, ui: &mut egui::Ui) {
        const KINDS: [BodyKind; 3] = [BodyKind::None, BodyKind::Json, BodyKind::Text];
        ui.horizontal(|ui| {
            let kind = self.workspace.draft.body_kind;
            let selected = KINDS.iter().position(|item| *item == kind).unwrap_or(0);
            if let Some(index) =
                segmented(ui, "body_kind", &["None", "JSON", "Text"], selected, false)
            {
                self.workspace.draft.body_kind = KINDS[index];
            }
            if self.workspace.draft.body_kind == BodyKind::None {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                icon_toggle(ui, Icon::Wrap, "Wrap long lines", &mut self.wrap_body);
                if self.workspace.draft.body_kind != BodyKind::Json {
                    return;
                }
                ui.scope(|ui| {
                    quiet(ui);
                    let format = egui::Button::new(text("Format JSON", FONT_BODY, MUTED));
                    let ready = !self.workspace.draft.body.trim().is_empty();
                    if ui.add_enabled(ready, format).clicked() {
                        match crate::json::format(&self.workspace.draft.body, true) {
                            Ok(value) => self.workspace.draft.body = value,
                            Err(error) => self.notify(&format!("Invalid JSON: {error}")),
                        }
                    }
                });
                let (label, color) = self.body_status();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(text(label, FONT_SMALL, color)).truncate());
                });
            });
        });
        if self.workspace.draft.body_kind == BodyKind::None {
            ui.add_space(4.0);
            ui.label(text(
                "This request is sent without a body.",
                FONT_BODY,
                TEXT,
            ));
            ui.label(text(
                "Choose JSON or Text above to add one.",
                FONT_BODY,
                DIM,
            ));
        } else {
            let json = self.workspace.draft.body_kind == BodyKind::Json;
            let variables =
                crate::completion::variables(&self.workspace, self.workspace.draft.collection_id);
            let wrap = self.wrap_body;
            let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, width: f32| {
                let job = code_job(buffer.as_str(), json);
                if wrap {
                    crate::editor::layout_wrapped_code(ui, job, width)
                } else {
                    ui.fonts_mut(|fonts| fonts.layout_job(job))
                }
            };
            let size = ui.available_size();
            Frame::new()
                .fill(SIDE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(10)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_min_size((size - Vec2::splat(26.0)).max(Vec2::ZERO));
                    ScrollArea::new([!wrap, true])
                        .id_salt("body_editor_scroll")
                        .max_height(ui.available_height().max(0.0))
                        .min_scrolled_height(0.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                let (gutter, _) = ui.allocate_exact_size(
                                    Vec2::new(30.0, BODY_LINE_HEIGHT * 5.0),
                                    Sense::hover(),
                                );
                                let id = ui.make_persistent_id("request_body_text");
                                crate::completion::before(ui, id, &mut self.workspace.draft.body);
                                let mut output =
                                    TextEdit::multiline(&mut self.workspace.draft.body)
                                        .id(id)
                                        .font(FontId::monospace(BODY_CODE_SIZE))
                                        .margin(Vec2::ZERO)
                                        .code_editor()
                                        .frame(false)
                                        .hint_text(text(
                                            if json {
                                                "Write JSON here, or leave empty to send no body."
                                            } else {
                                                "Write the request body here."
                                            },
                                            FONT_BODY,
                                            DIM,
                                        ))
                                        .desired_width(ui.available_width())
                                        .desired_rows(5)
                                        .layouter(&mut layouter)
                                        .show(ui);
                                crate::completion::after(
                                    ui,
                                    &mut self.workspace.draft.body,
                                    &mut output,
                                    &variables,
                                );
                                if json {
                                    crate::editor::paint_indent_guides(
                                        ui,
                                        &output.galley,
                                        output.galley_pos,
                                        output.text_clip_rect,
                                    );
                                }
                                let mut line = 1;
                                let mut first_row = true;
                                for row in &output.galley.rows {
                                    if first_row {
                                        let pos = egui::pos2(
                                            gutter.right() - 6.0,
                                            output.galley_pos.y
                                                + row.pos.y
                                                + BODY_LINE_HEIGHT / 2.0,
                                        );
                                        if ui.clip_rect().contains(pos) {
                                            ui.painter().text(
                                                pos,
                                                Align2::RIGHT_CENTER,
                                                line.to_string(),
                                                FontId::monospace(FONT_MICRO),
                                                DIM,
                                            );
                                        }
                                    }
                                    first_row = row.ends_with_newline;
                                    if first_row {
                                        line += 1;
                                    }
                                }
                            });
                        });
                });
        }
    }
}

fn auth_label(kind: AuthKind) -> &'static str {
    match kind {
        AuthKind::None => "None",
        AuthKind::Bearer => "Bearer token",
        AuthKind::Basic => "Basic",
        AuthKind::ApiKey => "API key",
    }
}

fn auth_field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    secret: bool,
    hint: &str,
    variables: &[crate::completion::Variable],
) {
    ui.label(text(label, FONT_BODY, MUTED));
    let id = ui.make_persistent_id(("auth_field", label));
    crate::completion::before(ui, id, value);
    let mut output = TextEdit::singleline(value)
        .id(id)
        .password(secret)
        .font(FontId::monospace(BODY_CODE_SIZE))
        .margin(Margin::symmetric(10, 7))
        .desired_width(ui.available_width())
        .min_size(Vec2::new(0.0, CONTROL_HEIGHT_COMPACT))
        .hint_text(text(hint, FONT_BODY, DIM))
        .show(ui);
    crate::completion::after(ui, value, &mut output, variables);
}

fn table_column_dividers(
    ui: &mut egui::Ui,
    header: egui::Rect,
    columns: &mut [f32; 2],
    params: bool,
) -> ([f32; 2], [bool; 2]) {
    let width = header.width().max(1.0);
    let scale = (width / 380.0).min(1.0);
    let minimum = [140.0 * scale, 100.0 * scale, 140.0 * scale];
    if columns.iter().any(|value| !value.is_finite()) {
        *columns = [0.38, 0.76];
    }
    let mut first = (width * columns[0]).clamp(minimum[0], width - minimum[1] - minimum[2]);
    let mut second = (width * columns[1]).clamp(first + minimum[1], width - minimum[2]);
    let mut active = [false; 2];
    for (index, is_active) in active.iter_mut().enumerate() {
        let at = header.left() + if index == 0 { first } else { second };
        let handle = egui::Rect::from_center_size(
            egui::pos2(at, header.center().y),
            Vec2::new(10.0, header.height()),
        );
        let response = ui
            .interact(
                handle,
                ui.id().with(("table_column", params, index)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to resize columns · Double-click to reset");
        let label = if index == 0 {
            "Resize Key and Value columns"
        } else {
            "Resize Value and Description columns"
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::DragValue, ui.is_enabled(), label)
        });
        if response.double_clicked() {
            *columns = [0.38, 0.76];
            first = (width * columns[0]).clamp(minimum[0], width - minimum[1] - minimum[2]);
            second = (width * columns[1]).clamp(first + minimum[1], width - minimum[2]);
        } else if response.dragged() {
            if index == 0 {
                first = (first + response.drag_delta().x).clamp(minimum[0], second - minimum[1]);
            } else {
                second = (second + response.drag_delta().x)
                    .clamp(first + minimum[1], width - minimum[2]);
            }
            *columns = [first / width, second / width];
        }
        if response.has_focus() {
            let direction = ui.input(|input| {
                i32::from(input.key_pressed(egui::Key::ArrowRight))
                    - i32::from(input.key_pressed(egui::Key::ArrowLeft))
            });
            if direction != 0 {
                let delta = direction as f32
                    * ui.input(|input| if input.modifiers.shift { 30.0 } else { 10.0 });
                if index == 0 {
                    first = (first + delta).clamp(minimum[0], second - minimum[1]);
                } else {
                    second = (second + delta).clamp(first + minimum[1], width - minimum[2]);
                }
                *columns = [first / width, second / width];
            }
        }
        *is_active = response.hovered() || response.dragged() || response.has_focus();
    }
    ([header.left() + first, header.left() + second], active)
}

fn pair_editor(
    ui: &mut egui::Ui,
    pairs: &mut Vec<Pair>,
    params: bool,
    variables: &[crate::completion::Variable],
    columns: &mut [f32; 2],
) -> bool {
    let previous_spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let width = ui.available_width();
    let x = ui.next_widget_position().x;
    let (header, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let ([key_end, value_end], active_dividers) =
        table_column_dividers(ui, header, columns, params);
    let rule = Stroke::new(1.0_f32, BORDER);
    ui.painter()
        .hline(header.x_range(), header.bottom() - 0.5, rule);
    for (left, label) in [
        (x + 43.0, "Key"),
        (key_end + 12.0, "Value"),
        (value_end + 12.0, "Description"),
    ] {
        ui.painter().text(
            egui::pos2(left, header.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(FONT_SMALL),
            DIM,
        );
    }
    for (index, at) in [key_end, value_end].into_iter().enumerate() {
        ui.painter().vline(
            at,
            header.top() + 8.0..=header.bottom() - 8.0,
            Stroke::new(
                if active_dividers[index] {
                    2.0_f32
                } else {
                    1.0_f32
                },
                if active_dividers[index] {
                    ACCENT
                } else {
                    BORDER
                },
            ),
        );
    }
    let mut changed = false;
    let mut remove = None;
    if pairs.is_empty() {
        pairs.push(Pair::default());
    }
    let scroll_height = ui.available_height().max(0.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical()
            .id_salt(if params { "params" } else { "headers" })
            .max_height(scroll_height)
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let last = pairs.len() - 1;
                for (index, pair) in pairs.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
                        let hovered = ui.rect_contains_pointer(row);
                        let blank = index == last
                            && pair.key.is_empty()
                            && pair.value.is_empty()
                            && pair.description.is_empty();
                        if hovered {
                            ui.painter()
                                .rect_filled(row, 0, SURFACE.gamma_multiply(0.45));
                        }
                        ui.painter().hline(row.x_range(), row.bottom() - 0.5, rule);
                        let check = egui::Rect::from_center_size(
                            row.left_center() + Vec2::new(19.0, 0.0),
                            Vec2::splat(22.0),
                        );
                        if !blank {
                            let mut check_ui = ui.new_child(
                                egui::UiBuilder::new().max_rect(check.shrink2(Vec2::new(3.0, 0.0))),
                            );
                            changed |=
                                check_box(&mut check_ui, &mut pair.enabled, "Send this row", false)
                                    .changed();
                        }
                        let bounds = [
                            (row.left() + 43.0, key_end - 12.0),
                            (key_end + 12.0, value_end - 12.0),
                            (value_end + 12.0, row.right() - 38.0),
                        ];
                        let fields = [
                            (&mut pair.key, "Key"),
                            (&mut pair.value, "Value"),
                            (&mut pair.description, "Description"),
                        ];
                        for (column, ((left, right), (value, hint))) in
                            bounds.into_iter().zip(fields).enumerate()
                        {
                            let rect = egui::Rect::from_min_max(
                                egui::pos2(left, row.top() + 4.0),
                                egui::pos2(right, row.bottom() - 4.0),
                            );
                            let id = ui.make_persistent_id(("pair_field", column));
                            let completed = if column < 2 {
                                crate::completion::before(ui, id, value)
                            } else {
                                false
                            };
                            let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                            let mut output = TextEdit::singleline(value)
                                .id(id)
                                .font(FontId::monospace(BODY_CODE_SIZE))
                                .text_color(if pair.enabled { TEXT } else { DIM })
                                .frame(false)
                                .margin(Margin::ZERO)
                                .vertical_align(Align::Center)
                                .desired_width(rect.width())
                                .min_size(rect.size())
                                .hint_text(text(hint, FONT_BODY, DIM))
                                .show(&mut field_ui);
                            if column < 2 {
                                crate::completion::after(ui, value, &mut output, variables);
                            } else {
                                crate::editor::paint_caret(ui, &output, FONT_BODY);
                            }
                            let edited = output.response.changed() || completed;
                            if column < 2 {
                                changed |= edited;
                            }
                        }
                        if blank {
                            return;
                        }
                        let close_rect = egui::Rect::from_center_size(
                            row.right_center() - Vec2::new(19.0, 0.0),
                            Vec2::splat(28.0),
                        );
                        let mut close_ui =
                            ui.new_child(egui::UiBuilder::new().max_rect(close_rect));
                        close_ui.set_opacity(if hovered { 1.0 } else { 0.4 });
                        if icon_button(&mut close_ui, Icon::Close, "Remove row").clicked() {
                            remove = Some(index);
                        }
                    });
                }
            });
    });
    if let Some(index) = remove {
        pairs.remove(index);
        changed = true;
    }
    if pairs
        .last()
        .is_none_or(|p| !p.key.is_empty() || !p.value.is_empty() || !p.description.is_empty())
    {
        pairs.push(Pair::default());
    }
    ui.spacing_mut().item_spacing.y = previous_spacing;
    changed
}
