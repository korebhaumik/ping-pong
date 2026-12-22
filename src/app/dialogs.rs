//! Dialog drafts and submit/cancel behavior; edits stay temporary until confirmed.
use super::{Action, PingPong, shortcut};
use crate::{
    model::{Collection, Pair, Request, Workspace},
    theme::*,
};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use std::time::Duration;

pub(super) enum Dialog {
    Transfer(Box<super::collection_io::Transfer>),
    Collection {
        id: Option<u64>,
        name: String,
        error: Option<String>,
        fresh: bool,
    },
    SaveRequest {
        name: String,
        collection: Option<u64>,
        error: Option<String>,
        fresh: bool,
    },
    Variables(VariableDraft),
    DeleteCollection(u64),
    DeleteRequest(u64),
    ClearHistory,
    About,
    Curl {
        command: Result<String, String>,
        wrap: bool,
    },
}

impl Dialog {
    pub(super) fn save_request(request: &Request) -> Self {
        Self::SaveRequest {
            name: request.name.clone(),
            collection: request.collection_id,
            error: None,
            fresh: true,
        }
    }
    pub(super) fn collection(id: Option<u64>, name: &str) -> Self {
        Self::Collection {
            id,
            name: name.into(),
            error: None,
            fresh: true,
        }
    }
}

pub(super) struct VariableDraft {
    pub scope: Option<u64>,
    pub global: Vec<Pair>,
    pub collections: Vec<Collection>,
    error: Option<String>,
}

impl VariableDraft {
    pub fn new(workspace: &Workspace, scope: Option<u64>) -> Self {
        Self {
            scope,
            global: workspace.variables.clone(),
            collections: workspace.collections.clone(),
            error: None,
        }
    }

    fn validate(&self) -> Result<(), String> {
        crate::template::validate(&self.global).map_err(|e| format!("Workspace: {e}"))?;
        for collection in &self.collections {
            crate::template::validate(&collection.variables)
                .map_err(|e| format!("{}: {e}", collection.name))?;
        }
        Ok(())
    }

    fn commit(&self, workspace: &mut Workspace) {
        let clean = |rows: &[Pair]| {
            rows.iter()
                .filter(|p| !p.key.trim().is_empty())
                .cloned()
                .map(|mut p| {
                    p.key = p.key.trim().to_string();
                    p
                })
                .collect()
        };
        workspace.variables = clean(&self.global);
        for collection in &mut workspace.collections {
            if let Some(draft) = self.collections.iter().find(|c| c.id == collection.id) {
                collection.variables = clean(&draft.variables);
            }
        }
    }
}

impl PingPong {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.action.is_some() {
            let mut choice = 0;
            egui::Modal::new(egui::Id::new("unsaved_changes"))
                .frame(modal_frame())
                .backdrop_color(Color32::from_black_alpha(170))
                .show(ctx, |ui| {
                    ui.set_width(420.0);
                    if intro(
                        ui,
                        Icon::Save,
                        "Keep your changes?",
                        "Save this request before moving on, or discard your latest edits.",
                    ) {
                        choice = 1;
                    }
                    Frame::new()
                        .fill(SIDE)
                        .corner_radius(7)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                pill(
                                    ui,
                                    &self.workspace.draft.method,
                                    method_color(&self.workspace.draft.method),
                                    ACCENT_BG,
                                );
                                ui.label(text(&self.workspace.draft.name, FONT_BODY, TEXT));
                            });
                        });
                    footer_rule(ui);
                    ui.horizontal(|ui| {
                        if modal_button(ui, "Cancel", false, false).clicked() {
                            choice = 1;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if modal_button(ui, "Save & continue", true, false).clicked() {
                                choice = 2;
                            }
                            if modal_button(ui, "Discard", false, true).clicked() {
                                choice = 3;
                            }
                        });
                    });
                });
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                choice = 1;
            }
            if choice == 0
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
            {
                choice = 2;
            }
            match choice {
                1 => self.action = None,
                2 | 3 => {
                    if choice == 2 {
                        self.workspace.save_draft();
                    }
                    let action = self.action.take().unwrap();
                    self.apply_action(action);
                }
                _ => {}
            }
        } else if let Some(mut dialog) = self.dialog.take() {
            let mut close = false;
            let popup_was_open = egui::Popup::is_any_open(ctx);
            let kind = match &dialog {
                Dialog::Transfer(_) => "collection_transfer",
                Dialog::Collection { .. } => "collection",
                Dialog::SaveRequest { .. } => "save_request",
                Dialog::Variables(_) => "variables",
                Dialog::DeleteCollection(_) => "delete_collection",
                Dialog::DeleteRequest(_) => "delete_request",
                Dialog::ClearHistory => "history",
                Dialog::About => "about",
                Dialog::Curl { .. } => "curl",
            };
            egui::Modal::new(egui::Id::new("workspace_dialog").with(kind)).frame(modal_frame())
                .backdrop_color(Color32::from_black_alpha(170)).show(ctx, |ui| {
                ui.set_width(if matches!(dialog, Dialog::Curl { .. }) { (ctx.content_rect().width() - 100.0).min(760.0) } else if matches!(dialog, Dialog::Variables(_) | Dialog::Transfer(_)) { (ctx.content_rect().width()-100.0).min(680.0) } else { 420.0 });
                match &mut dialog {
                    Dialog::Transfer(draft) => {
                        close |= intro(ui, Icon::Folder, if draft.is_import() { "Import collection" } else { "Export collection" }, "Move collections between PingPong and Postman using JSON files.");
                        let (done, message) = draft.show(ui, &mut self.workspace);
                        close |= done;
                        if let Some(message) = message { self.notify(&message); }
                    }
                    Dialog::Curl { command, wrap } => {
                        close |= intro(ui, Icon::Copy, "cURL preview", "Review the command, then copy it when you're ready.");
                        match command {
                            Ok(command) => {
                                ui.horizontal(|ui| { ui.label(text("SHELL", FONT_MICRO, DIM)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.toggle_value(wrap, text("Wrap", FONT_SMALL, MUTED)); }); });
                                Frame::new().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(7).inner_margin(14).show(ui, |ui| {
                                    ScrollArea::new([!*wrap, true]).max_height((ctx.content_rect().height() - 280.0).clamp(100.0, 380.0)).auto_shrink([false, true]).show(ui, |ui| {
                                        let label = egui::Label::new(mono(command.as_str(), RESPONSE_CODE_SIZE, TEXT)).selectable(true);
                                        ui.add(if *wrap { label.wrap() } else { label.extend() });
                                    });
                                });
                            }
                            Err(error) => { ui.label(text(error.as_str(), FONT_BODY, RED)); }
                        }
                        footer_rule(ui);
                        ui.horizontal(|ui| {
                            if modal_button(ui, "Close", false, false).clicked() { close = true; }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let clicked = ui
                                    .add_enabled_ui(command.is_ok(), |ui| {
                                        modal_button(ui, "Copy cURL", true, false)
                                    })
                                    .inner
                                    .clicked();
                                if clicked && let Ok(command) = command {
                                    ctx.copy_text(command.clone());
                                    self.notify("Request copied as cURL");
                                }
                            });
                        });
                    }
                    Dialog::Collection { id, name, error, fresh } => {
                        close |= intro(ui, Icon::Folder, if id.is_some() { "Rename collection" } else { "New collection" }, "Give related requests a place of their own.");
                        ui.label(text("Collection name", FONT_BODY, MUTED));
                        let output = TextEdit::singleline(name)
                            .font(FontId::proportional(FONT_BODY))
                            .desired_width(ui.available_width())
                            .min_size(Vec2::new(0.0, MODAL_BUTTON_HEIGHT))
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(12, 8))
                            .hint_text(text("e.g. Payments API", FONT_BODY, DIM))
                            .show(ui);
                        crate::editor::paint_caret(ui, &output, FONT_BODY);
                        let field = output.response;
                        if *fresh { field.request_focus(); *fresh = false; }
                        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        inline_error(ui, error.as_deref());
                        let (cancel, save) = footer(ui, if id.is_some() { "Save changes" } else { "Create collection" }, false);
                        close |= cancel;
                        if save || enter {
                            match self.workspace.save_collection(*id, name) {
                                Ok(_) => { close = true; self.notify(if id.is_some() { "Collection renamed" } else { "Collection created" }); },
                                Err(message) => *error = Some(message),
                            }
                        }
                    }
                    Dialog::SaveRequest { name, collection, error, fresh } => {
                        close |= intro(ui, Icon::Save, "Save your request", "A name and a collection make it easy to find again.");
                        ui.label(text("Request name", FONT_BODY, MUTED));
                        let output = TextEdit::singleline(name)
                            .font(FontId::proportional(FONT_BODY))
                            .desired_width(ui.available_width())
                            .min_size(Vec2::new(0.0, MODAL_BUTTON_HEIGHT))
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(12, 8))
                            .show(ui);
                        crate::editor::paint_caret(ui, &output, FONT_BODY);
                        let field = output.response;
                        if *fresh { field.request_focus(); *fresh = false; }
                        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.add_space(6.0);
                        ui.label(text("Collection", FONT_BODY, MUTED));
                        collection_picker(ui, "save_collection", &self.workspace, collection);
                        inline_error(ui, error.as_deref());
                        let (cancel, save) = footer(ui, "Save request", false);
                        close |= cancel;
                        if save || enter {
                            if name.trim().is_empty() { *error = Some("Give your request a name.".into()); return; }
                            self.workspace.draft.name = name.trim().to_string();
                            self.workspace.draft.collection_id = *collection;
                            self.workspace.save_draft();
                            self.notify("Request saved"); close = true;
                        }
                    }
                    Dialog::Variables(draft) => {
                        close |= intro(ui, Icon::Variables, if draft.scope.is_some() { "Collection variables" } else { "Workspace variables" }, "Define a value once. Use {{name}} in your requests.");
                        ui.horizontal(|ui| {
                            ui.label(text("Scope", FONT_BODY, MUTED));
                            let label = draft.scope.and_then(|id| draft.collections.iter().find(|c| c.id == id)).map_or("Workspace", |c| c.name.as_str());
                            dropdown_scope(ui, MODAL_BUTTON_HEIGHT, |ui| {
                                egui::ComboBox::from_id_salt("variable_scope")
                                    .width(240.0)
                                    .wrap_mode(egui::TextWrapMode::Truncate)
                                    .selected_text(text(label, FONT_BODY, TEXT))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut draft.scope, None, "Workspace");
                                        for collection in &draft.collections {
                                            ui.selectable_value(&mut draft.scope, Some(collection.id), &collection.name);
                                        }
                                    });
                            });
                        });
                        ui.label(text(if draft.scope.is_some() { "Values here override workspace variables for this collection." } else { "Available to every request. Collection values take precedence." }, FONT_SMALL, DIM));
                        ui.add_space(8.0);
                        let variables = crate::completion::variables_from_rows(&draft.global, draft.scope.and_then(|id| draft.collections.iter().find(|c|c.id==id)).map(|c|(c.name.as_str(),c.variables.as_slice())));
                        let rows = if let Some(collection) = draft.scope.and_then(|id| draft.collections.iter_mut().find(|c| c.id == id)) { &mut collection.variables } else { &mut draft.global };
                        variable_table(ui, rows, &variables);
                        inline_error(ui, draft.error.as_deref());
                        let (cancel, save) = footer(ui, "Save variables", false);
                        close |= cancel;
                        if save {
                            match draft.validate() {
                                Ok(()) => { draft.commit(&mut self.workspace); self.notify("Variables saved"); close = true; },
                                Err(message) => draft.error = Some(message),
                            }
                        }
                    }
                    Dialog::DeleteCollection(id) => {
                        let name = self.workspace.collection_name(Some(*id)).to_string();
                        close |= intro(ui, Icon::Trash, "Delete collection?", &format!("Remove \"{name}\" and its collection variables. Requests will move to Unfiled."));
                        let (cancel, delete) = footer(ui, "Delete collection", true);
                        close |= cancel;
                        if delete { self.workspace.remove_collection(*id); self.notify("Collection removed. Requests moved to Unfiled."); close = true; }
                    }
                    Dialog::DeleteRequest(id) => {
                        let name = self.workspace.requests.iter().find(|r| r.id == *id).map_or("this request", |r| r.name.as_str());
                        close |= intro(ui, Icon::Trash, "Delete request?", &format!("Remove \"{name}\" from your saved requests."));
                        let (cancel, delete) = footer(ui, "Delete request", true);
                        close |= cancel;
                        if delete { self.apply_action(Action::Delete(*id)); close = true; }
                    }
                    Dialog::ClearHistory => {
                        close |= intro(ui, Icon::Clock, "Clear request history?", "Remove the recent activity on this device. Your saved requests will stay in their collections.");
                        let (cancel, delete) = footer(ui, "Clear history", true);
                        close |= cancel;
                        if delete { self.workspace.history.clear(); self.notify("History cleared"); close = true; }
                    }
                    Dialog::About => {
                        close |= intro(ui, Icon::Folder, "A little about PingPong", "A small, focused home for the requests you make every day.");
                        for (key, label) in [("↵", "Send request"), ("N", "New request"), ("S", "Save request"), ("L", "Focus URL")] {
                            ui.horizontal(|ui| { ui.label(mono(shortcut(key), FONT_BODY, ACCENT)); ui.label(text(label, FONT_BODY, MUTED)); });
                        }
                        ui.add_space(12.0);
                        ui.label(text("Collections, variables, and history are stored on this device.", FONT_SMALL, DIM));
                        footer_rule(ui);
                        ui.horizontal(|ui| {
                            ui.label(mono(concat!("v", env!("CARGO_PKG_VERSION")), FONT_SMALL, DIM));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if modal_button(ui, "Done", true, false).clicked() { close = true; } });
                        });
                    }
                }
            });
            if !popup_was_open
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                close = true;
            }
            if !close {
                self.dialog = Some(dialog);
            }
        }
        if let Some((message, time)) = &self.toast {
            if time.elapsed() < Duration::from_secs(4) {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -7.0))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(HOVER)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(14, 6))
                            .show(ui, |ui| {
                                ui.set_max_width(420.0);
                                ui.add(egui::Label::new(text(message, FONT_SMALL, ACCENT)).wrap());
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                self.toast = None;
            }
        }
    }
}

pub(super) fn collection_picker(
    ui: &mut egui::Ui,
    id: &str,
    workspace: &Workspace,
    selected: &mut Option<u64>,
) {
    dropdown_scope(ui, MODAL_BUTTON_HEIGHT, |ui| {
        egui::ComboBox::from_id_salt(id)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .width(ui.available_width().min(372.0))
            .selected_text(text(workspace.collection_name(*selected), FONT_BODY, TEXT))
            .show_ui(ui, |ui| {
                ui.selectable_value(selected, None, "Unfiled");
                for collection in &workspace.collections {
                    ui.selectable_value(selected, Some(collection.id), &collection.name);
                }
            });
    });
}

fn modal_frame() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(14)
        .inner_margin(24)
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

fn intro(ui: &mut egui::Ui, icon: Icon, title: &str, subtitle: &str) -> bool {
    let mut close = false;
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        ui.painter().rect_filled(rect, 9, ACCENT_BG);
        draw_icon(ui.painter(), rect.shrink(8.0), icon, ACCENT);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 38.0);
            ui.label(heading(title, FONT_TITLE));
            ui.add(egui::Label::new(text(subtitle, FONT_BODY, MUTED)).wrap());
        });
        close = icon_button(ui, Icon::Close, "Close dialog").clicked();
    });
    ui.add_space(16.0);
    close
}

fn inline_error(ui: &mut egui::Ui, message: Option<&str>) {
    if let Some(message) = message {
        ui.add_space(4.0);
        ui.add(egui::Label::new(text(message, FONT_BODY, RED)).wrap());
    }
}

pub(super) fn footer_rule(ui: &mut egui::Ui) {
    ui.add_space(16.0);
    line(ui);
    ui.add_space(10.0);
}

fn footer(ui: &mut egui::Ui, label: &str, destructive: bool) -> (bool, bool) {
    footer_rule(ui);
    let mut result = (false, false);
    ui.horizontal(|ui| {
        result.0 = modal_button(ui, "Cancel", false, false).clicked();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            result.1 = modal_button(ui, label, true, destructive).clicked();
        });
    });
    result
}

pub(super) fn modal_button(
    ui: &mut egui::Ui,
    label: &str,
    primary: bool,
    destructive: bool,
) -> egui::Response {
    let color = if primary {
        SIDE
    } else if destructive {
        RED
    } else {
        TEXT
    };
    ui.add(
        egui::Button::new(text(label, FONT_BODY, color))
            .min_size(Vec2::new(88.0, MODAL_BUTTON_HEIGHT))
            .corner_radius(7)
            .fill(if primary {
                if destructive { RED } else { ACCENT }
            } else {
                HOVER
            })
            .stroke(Stroke::new(
                1.0_f32,
                if primary {
                    Color32::TRANSPARENT
                } else {
                    BORDER
                },
            )),
    )
}

fn variable_table(
    ui: &mut egui::Ui,
    rows: &mut Vec<Pair>,
    variables: &[crate::completion::Variable],
) {
    if rows
        .last()
        .is_none_or(|p| !p.key.is_empty() || !p.value.is_empty())
    {
        rows.push(Pair::default());
    }
    let width = ui.available_width();
    let (header, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let middle = header.left() + 230.0;
    for (left, title) in [(header.left() + 43.0, "NAME"), (middle + 12.0, "VALUE")] {
        ui.painter().text(
            egui::pos2(left, header.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(FONT_MICRO),
            DIM,
        );
    }
    let height = (rows.len() as f32 * 44.0 - 8.0).clamp(36.0, 240.0);
    let mut remove = None;
    ScrollArea::vertical()
        .id_salt("variables_table")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (index, row) in rows.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
                    ui.painter().rect(
                        rect,
                        6,
                        SIDE,
                        Stroke::new(1.0_f32, BORDER),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().vline(
                        middle,
                        rect.top() + 8.0..=rect.bottom() - 8.0,
                        Stroke::new(1.0_f32, BORDER),
                    );
                    let check = egui::Rect::from_center_size(
                        rect.left_center() + Vec2::new(19.0, 0.0),
                        Vec2::splat(22.0),
                    );
                    ui.put(check, egui::Checkbox::without_text(&mut row.enabled));
                    let key = egui::Rect::from_min_max(
                        rect.min + Vec2::new(43.0, 4.0),
                        egui::pos2(middle - 12.0, rect.bottom() - 4.0),
                    );
                    let value = egui::Rect::from_min_max(
                        egui::pos2(middle + 12.0, rect.top() + 4.0),
                        rect.max - Vec2::new(38.0, 4.0),
                    );
                    for (bounds, field, hint) in [
                        (key, &mut row.key, "base_url"),
                        (value, &mut row.value, "https://api.example.com"),
                    ] {
                        let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
                        let output = TextEdit::singleline(field)
                            .font(FontId::monospace(BODY_CODE_SIZE))
                            .frame(false)
                            .margin(Margin::ZERO)
                            .vertical_align(Align::Center)
                            .desired_width(bounds.width())
                            .min_size(bounds.size())
                            .hint_text(text(hint, BODY_CODE_SIZE, DIM))
                            .show(&mut field_ui);
                        crate::editor::paint_caret(ui, &output, BODY_CODE_SIZE);
                        crate::variable_view::annotate(ui, field, &output, variables);
                    }
                    let close = egui::Rect::from_center_size(
                        rect.right_center() - Vec2::new(19.0, 0.0),
                        Vec2::splat(28.0),
                    );
                    let mut close_ui = ui.new_child(egui::UiBuilder::new().max_rect(close));
                    if icon_button(&mut close_ui, Icon::Close, "Remove variable").clicked() {
                        remove = Some(index);
                    }
                });
            }
        });
    if let Some(index) = remove {
        rows.remove(index);
    }
}
