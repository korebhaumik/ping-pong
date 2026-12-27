//! Application state, persistence, worker lifecycle, and top-level window shell.
use crate::{
    model::{self, BodyKind, Request, Response, Workspace},
    theme::{self, *},
};
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, Sense, Stroke, Vec2};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod collection_io;
mod dialogs;
mod request_editor;
mod response_view;
mod sidebar;

use dialogs::{Dialog, VariableDraft};
#[cfg(test)]
use response_view::code_view;

#[derive(Clone, Copy, PartialEq)]
enum RequestTab {
    Params,
    Authorization,
    Headers,
    Body,
}
#[derive(Clone, Copy, PartialEq)]
enum ResponseTab {
    Body,
    Headers,
}
#[derive(Clone, Copy, PartialEq)]
enum SidebarTab {
    Requests,
    History,
}
enum Action {
    New(Option<u64>),
    Open(u64),
    History(usize),
    Delete(u64),
    Duplicate(u64),
    Move(u64, Option<u64>),
    Reorder(u64, Option<u64>, model::RequestPlacement),
}

#[derive(Clone, Copy)]
struct DraggedRequest(u64);

struct Pending {
    receiver: Receiver<Result<Response, String>>,
    request: Request,
    started: Instant,
}

pub struct PingPong {
    workspace: Workspace,
    client: Result<reqwest::blocking::Client, String>,
    request_tab: RequestTab,
    response_tab: ResponseTab,
    sidebar_tab: SidebarTab,
    search: String,
    response: Option<Response>,
    response_text: String,
    response_json: bool,
    pretty: bool,
    error: Option<String>,
    pending: Option<Pending>,
    action: Option<Action>,
    toast: Option<(String, Instant)>,
    dialog: Option<Dialog>,
    focus_url: bool,
    request_height: f32,
    response_collapsed: bool,
    response_restore_height: f32,
    reveal_auth: bool,
    sidebar_collapsed: bool,
    response_code: crate::json::CodeDocument,
    body_check: Option<(String, Result<(), crate::json::JsonError>)>,
    response_json_error: Option<crate::json::JsonError>,
    wrap_body: bool,
    wrap_response: bool,
    param_columns: [f32; 2],
    header_columns: [f32; 2],
}

impl PingPong {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let workspace = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, "workspace"))
            .unwrap_or_default();
        let request_height = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, "request_height"))
            .unwrap_or(340.0);
        let response_collapsed = cc
            .storage
            .and_then(|s| eframe::get_value(s, "response_collapsed"))
            .unwrap_or(false);
        let response_restore_height = cc
            .storage
            .and_then(|s| eframe::get_value(s, "response_restore_height"))
            .unwrap_or(340.0);
        let sidebar_collapsed = cc
            .storage
            .and_then(|s| eframe::get_value(s, "sidebar_collapsed"))
            .unwrap_or(false);
        Self {
            workspace,
            client: model::http_client(),
            request_tab: RequestTab::Params,
            response_tab: ResponseTab::Body,
            sidebar_tab: SidebarTab::Requests,
            search: String::new(),
            response: None,
            response_text: String::new(),
            response_json: false,
            pretty: true,
            error: None,
            pending: None,
            action: None,
            toast: None,
            dialog: None,
            focus_url: false,
            request_height,
            response_collapsed,
            response_restore_height,
            reveal_auth: false,
            sidebar_collapsed,
            response_code: crate::json::CodeDocument::default(),
            body_check: None,
            response_json_error: None,
            param_columns: cc
                .storage
                .and_then(|s| eframe::get_value(s, "param_columns"))
                .unwrap_or([0.38, 0.76]),
            header_columns: cc
                .storage
                .and_then(|s| eframe::get_value(s, "header_columns"))
                .unwrap_or([0.38, 0.76]),
            wrap_body: cc
                .storage
                .and_then(|s| eframe::get_value(s, "wrap_body"))
                .unwrap_or(false),
            wrap_response: cc
                .storage
                .and_then(|s| eframe::get_value(s, "wrap_response"))
                .unwrap_or(false),
        }
    }

    fn notify(&mut self, message: &str) {
        self.toast = Some((message.into(), Instant::now()));
    }

    fn save_request(&mut self) {
        if self.workspace.selected.is_none() {
            self.dialog = Some(Dialog::save_request(&self.workspace.draft));
        } else {
            self.workspace.save_draft();
            self.notify("Request saved");
        }
    }

    fn open_variables(&mut self, scope: Option<u64>) {
        self.dialog = Some(Dialog::Variables(VariableDraft::new(
            &self.workspace,
            scope,
        )));
    }

    fn copy_curl(&mut self, ctx: &egui::Context, request: &Request) {
        let result = self.workspace.resolve_request(request).and_then(|request| {
            self.client
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|client| request.to_curl(client))
        });
        match result {
            Ok(command) => {
                ctx.copy_text(command);
                self.notify("Request copied as cURL");
            }
            Err(message) => self.notify(&message),
        }
    }

    fn preview_curl(&mut self, request: &Request) {
        let command = self.workspace.resolve_request(request).and_then(|request| {
            self.client
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|client| request.to_curl(client))
        });
        self.dialog = Some(Dialog::Curl {
            command,
            wrap: true,
        });
    }

    fn ask_action(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        if self.workspace.dirty()
            && !matches!(
                action,
                Action::Duplicate(_)
                    | Action::Delete(_)
                    | Action::Move(_, _)
                    | Action::Reorder(_, _, _)
            )
        {
            self.action = Some(action);
        } else {
            self.apply_action(action);
        }
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::New(collection_id) => {
                self.workspace.draft = Request {
                    collection_id,
                    ..Request::default()
                };
                self.workspace.selected = None;
                self.focus_url = true;
            }
            Action::Open(id) => {
                if let Some(request) = self.workspace.requests.iter().find(|r| r.id == id).cloned()
                {
                    self.workspace.draft = request;
                    self.workspace.selected = Some(id);
                }
            }
            Action::History(index) => {
                if let Some(entry) = self.workspace.history.get(index) {
                    self.workspace.draft = entry.request.clone();
                    self.workspace.draft.id = 0;
                    self.workspace.selected = None;
                }
            }
            Action::Delete(id) => {
                self.workspace.requests.retain(|r| r.id != id);
                if self.workspace.selected == Some(id) {
                    self.workspace.selected = None;
                }
                self.notify("Request removed");
                return;
            }
            Action::Duplicate(id) => {
                if let Some(mut request) =
                    self.workspace.requests.iter().find(|r| r.id == id).cloned()
                {
                    request.id = self.workspace.next_id;
                    request.name = format!("{} copy", request.name);
                    self.workspace.next_id += 1;
                    self.workspace.requests.push(request);
                    self.notify("Request duplicated");
                }
                return;
            }
            Action::Move(id, collection) => {
                self.workspace.move_request(id, collection);
                return;
            }
            Action::Reorder(id, collection, placement) => {
                self.workspace.reorder_request(id, collection, placement);
                return;
            }
        }
        self.response = None;
        self.response_text.clear();
        self.error = None;
        self.request_tab = if self.workspace.draft.body_kind != BodyKind::None {
            RequestTab::Body
        } else {
            RequestTab::Params
        };
    }

    fn send(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        if self.response_collapsed {
            self.request_height = self.response_restore_height;
            self.response_collapsed = false;
        }
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(message) => {
                self.error = Some(message.clone());
                return;
            }
        };
        let source = self.workspace.draft.clone();
        let request = match self.workspace.resolve_request(&source) {
            Ok(request) => request,
            Err(error) => {
                self.response = None;
                self.error = Some(error);
                return;
            }
        };
        let prepared = match request.build(&client) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.response = None;
                self.error = Some(error);
                return;
            }
        };
        self.error = None;
        self.response = None;
        self.response_text.clear();
        self.response_tab = ResponseTab::Body;
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("pingpong-http".into())
            .spawn(move || {
                let result = model::execute(&client, prepared);
                let _ = tx.send(result);
                repaint.request_repaint();
            }) {
            Ok(_) => {
                self.pending = Some(Pending {
                    receiver: rx,
                    request: source,
                    started: Instant::now(),
                })
            }
            Err(error) => self.error = Some(format!("Could not start the request: {error}")),
        }
    }

    fn poll(&mut self) {
        let Some(pending) = &self.pending else {
            return;
        };
        let result = match pending.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("The request worker stopped unexpectedly. Try again.".into())
            }
        };
        let pending = self.pending.take().unwrap();
        self.workspace
            .record(pending.request, result.as_ref().ok().map(|r| r.status));
        match result {
            Ok(response) => {
                let validation = crate::json::validate(&response.body, false);
                self.response_json = validation.is_ok();
                let expects_json = response.headers.iter().any(|(key, value)| {
                    key.eq_ignore_ascii_case("content-type")
                        && value.to_ascii_lowercase().contains("json")
                });
                self.response_json_error =
                    if expects_json && !response.binary && !response.truncated {
                        validation.err()
                    } else {
                        None
                    };
                self.response_text = if self.pretty {
                    response.pretty_body()
                } else {
                    response.body.clone()
                };
                self.response = Some(response);
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn header(&mut self, ctx: &egui::Context) {
        let inset = titlebar_inset(ctx);
        egui::TopBottomPanel::top("app_header")
            .exact_height(HEADER_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(SIDE).inner_margin(Margin {
                left: inset as i8,
                right: 14,
                top: 0,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                if cfg!(target_os = "macos") {
                    titlebar_drag(ui);
                }
                ui.horizontal_centered(|ui| {
                    if icon_button(
                        ui,
                        Icon::Sidebar,
                        if self.sidebar_collapsed {
                            "Show sidebar"
                        } else {
                            "Hide sidebar"
                        },
                    )
                    .on_hover_text(shortcut("B"))
                    .clicked()
                    {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                    }
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            "About PingPong",
                        )
                    });
                    brand(ui.painter(), rect);
                    if response.on_hover_text("About PingPong").clicked() {
                        self.dialog = Some(Dialog::About);
                    }
                    ui.add(egui::Label::new(heading("PingPong", FONT_SUBTITLE)).selectable(false));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        quiet(ui);
                        if ui.button(text("About", FONT_BODY, MUTED)).clicked() {
                            self.dialog = Some(Dialog::About);
                        }
                        if ui
                            .add_enabled(
                                self.pending.is_none(),
                                egui::Button::new(text("Workspace variables", FONT_BODY, MUTED)),
                            )
                            .clicked()
                        {
                            self.open_variables(None);
                        }
                    });
                });
            });
    }

    fn footer(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(30.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(18, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    let sending = self.pending.is_some();
                    ui.painter().circle_filled(
                        rect.center(),
                        3.0,
                        if sending { AMBER } else { ACCENT },
                    );
                    ui.label(text(
                        if sending { "Sending" } else { "Ready" },
                        FONT_SMALL,
                        MUTED,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(text("Saved on this device", FONT_SMALL, DIM));
                    });
                });
            });
    }

    fn workspace(&mut self, ctx: &egui::Context) -> SplitLayout {
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(TABLE_MARGIN, 0)),
            )
            .show(ctx, |ui| {
                ui.painter().rect(
                    ui.max_rect(),
                    12,
                    BG,
                    Stroke::new(1.0_f32, BORDER),
                    egui::StrokeKind::Inside,
                );
                let split =
                    split_layout(ui, &mut self.request_height, &mut self.response_collapsed);
                if split.response.height() >= 200.0 {
                    self.response_restore_height = self.request_height;
                }
                let request_rect = egui::Rect::from_min_max(
                    split.request.min + Vec2::new(16.0, 16.0),
                    split.request.max - Vec2::new(16.0, 0.0),
                );
                let mut request_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("request_editor")
                        .max_rect(request_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                request_ui.set_clip_rect(request_rect);
                request_ui
                    .add_enabled_ui(self.pending.is_none(), |ui| self.request_editor(ui, ctx));

                let response_rect = split.response.shrink2(Vec2::new(16.0, 0.0));
                let mut response_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("response_panel")
                        .max_rect(response_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                response_ui.set_clip_rect(response_rect);
                self.response_view(&mut response_ui, ctx);
                split
            })
            .inner
    }
}

impl eframe::App for PingPong {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.action.is_none()
            && self.dialog.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B))
        {
            self.sidebar_collapsed = !self.sidebar_collapsed;
        }
        if self.action.is_none() && self.dialog.is_none() && self.pending.is_none() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
                self.send(ctx);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
                self.save_request();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
                self.ask_action(Action::New(self.workspace.draft.collection_id));
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L)) {
                self.focus_url = true;
            }
        }
        self.header(ctx);
        self.footer(ctx);
        self.sidebar(ctx);
        self.workspace(ctx);
        self.dialogs(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "param_columns", &self.param_columns);
        eframe::set_value(storage, "header_columns", &self.header_columns);
        eframe::set_value(storage, "wrap_body", &self.wrap_body);
        eframe::set_value(storage, "wrap_response", &self.wrap_response);
        eframe::set_value(storage, "workspace", &self.workspace);
        eframe::set_value(storage, "request_height", &self.request_height);
        eframe::set_value(storage, "response_collapsed", &self.response_collapsed);
        eframe::set_value(storage, "sidebar_collapsed", &self.sidebar_collapsed);
        eframe::set_value(
            storage,
            "response_restore_height",
            &self.response_restore_height,
        );
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(3)
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        SIDE.to_normalized_gamma_f32()
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitLayout {
    request: egui::Rect,
    response: egui::Rect,
}

const HEADER_HEIGHT: f32 = 40.0;
const TABLE_MARGIN: i8 = 8;
const RESPONSE_BAR_HEIGHT: f32 = 42.0;
const REQUEST_TOOLBAR_HEIGHT: f32 = 176.0;

/// Room for the macOS traffic lights, which sit inside the header.
fn titlebar_inset(ctx: &egui::Context) -> f32 {
    let fullscreen = ctx.input(|input| input.viewport().fullscreen == Some(true));
    if cfg!(target_os = "macos") && !fullscreen {
        90.0
    } else {
        14.0
    }
}

/// The header replaces the native title bar, so it moves and zooms the window.
fn titlebar_drag(ui: &mut egui::Ui) {
    let mut area = ui.max_rect();
    area.min.x = 0.0;
    let response = ui.interact(area, ui.id().with("titlebar"), Sense::click_and_drag());
    if response.double_clicked() {
        let maximized = ui.input(|input| input.viewport().maximized == Some(true));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn split_layout(ui: &mut egui::Ui, height: &mut f32, collapsed: &mut bool) -> SplitLayout {
    const HANDLE: f32 = 12.0;
    let area = ui.available_rect_before_wrap();
    let minimum = REQUEST_TOOLBAR_HEIGHT.min((area.height() - HANDLE) * 0.62);
    let maximum = (area.height() - HANDLE - RESPONSE_BAR_HEIGHT).max(minimum);
    if !height.is_finite() {
        *height = 340.0;
    }
    *height = height.clamp(minimum, maximum);
    if *height >= maximum {
        *collapsed = true;
    }
    let mut resolved = if *collapsed { maximum } else { *height };
    let handle = egui::Rect::from_min_size(
        egui::pos2(area.left(), area.top() + resolved),
        Vec2::new(area.width(), HANDLE),
    );
    let drag = ui
        .interact(
            handle,
            ui.id().with("response_splitter"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Drag to resize or collapse · Double-click to reset");
    drag.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "Resize response panel")
    });
    if drag.dragged() {
        resolved = (resolved + drag.drag_delta().y).clamp(minimum, maximum);
        *collapsed = resolved >= maximum;
        if !*collapsed {
            *height = resolved;
        }
    }
    if drag.double_clicked() {
        *height = 340.0_f32.clamp(minimum, maximum);
        resolved = *height;
        *collapsed = false;
    }
    if drag.has_focus() {
        let step = ui.input(|i| if i.modifiers.shift { 40.0 } else { 12.0 });
        if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            resolved = (resolved - step).clamp(minimum, maximum);
            *collapsed = false;
            *height = resolved;
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            resolved = (resolved + step).clamp(minimum, maximum);
            *collapsed = resolved >= maximum;
            if !*collapsed {
                *height = resolved;
            }
        }
    }
    let active = drag.hovered() || drag.dragged() || drag.has_focus();
    let grip = motion(ui, &drag, "hover", active);
    net(
        ui.painter(),
        egui::Rect::from_min_size(
            egui::pos2(area.left(), area.top() + resolved),
            Vec2::new(area.width(), HANDLE),
        ),
        grip,
    );
    SplitLayout {
        request: egui::Rect::from_min_max(
            area.min,
            egui::pos2(area.right(), area.top() + resolved),
        ),
        response: egui::Rect::from_min_max(
            egui::pos2(area.left(), area.top() + resolved + HANDLE),
            area.max,
        ),
    }
}

fn centered_state(ui: &mut egui::Ui, height: f32, content: impl FnOnce(&mut egui::Ui)) {
    let rect = ui.available_rect_before_wrap();
    let width = 470.0_f32.min(rect.width() - 20.0);
    let region = egui::Rect::from_center_size(
        rect.center() - Vec2::new(0.0, 5.0),
        Vec2::new(width, height.min(rect.height())),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(region)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            content(ui);
        },
    );
}

fn status_color(status: u16) -> Color32 {
    match status {
        200..=299 => ACCENT,
        300..=399 => BLUE,
        400..=499 => AMBER,
        _ => RED,
    }
}

fn shortcut(key: &str) -> String {
    format!(
        "{} {key}",
        if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        }
    )
}

fn shorten(value: &str, max: usize) -> String {
    if value.chars().count() > max {
        format!("{}…", value.chars().take(max - 1).collect::<String>())
    } else {
        value.into()
    }
}

fn relative_time(timestamp: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seconds = now.saturating_sub(timestamp);
    if seconds < 60 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h ago", seconds / 3600)
    } else {
        format!("{}d ago", seconds / 86400)
    }
}

#[cfg(test)]
mod ui_tests;
