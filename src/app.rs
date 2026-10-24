use crate::{
    model::{self, AuthKind, BodyKind, KeyLocation, Pair, Request, Response, Workspace},
    theme::{self, *},
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, ScrollArea, Sense, Stroke,
    TextEdit, Vec2,
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[path = "dialogs.rs"]
mod dialogs;
use dialogs::{Dialog, VariableDraft};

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
#[derive(Clone)]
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
        if let Err(error) = request.build(&client) {
            self.response = None;
            self.error = Some(error);
            return;
        }
        self.error = None;
        self.response = None;
        self.response_text.clear();
        self.response_tab = ResponseTab::Body;
        let (tx, rx) = mpsc::channel();
        let work = request.clone();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("pingpong-http".into())
            .spawn(move || {
                let result = model::execute(&client, &work);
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
        egui::TopBottomPanel::top("app_header")
            .exact_height(64.0)
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(24, 14)),
            )
            .show(ctx, |ui| {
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
                        ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                    brand(ui.painter(), rect);
                    if response.on_hover_text("About PingPong").clicked() {
                        self.dialog = Some(Dialog::About);
                    }
                    ui.add_space(2.0);
                    ui.label(heading("PingPong", 20.0));
                    ui.add_space(12.0);
                    ui.label(text("/", 20.0, BORDER));
                    ui.add_space(10.0);
                    ui.label(text("Personal workspace", 12.0, MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(text("About", 12.0, MUTED)).frame(false))
                            .clicked()
                        {
                            self.dialog = Some(Dialog::About);
                        }
                        ui.add_space(16.0);
                        if ui
                            .add_enabled(
                                self.pending.is_none(),
                                egui::Button::new(text("{ }  Workspace variables", 12.0, MUTED))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.open_variables(None);
                        }
                        ui.add_space(8.0);
                        pill(ui, "LOCAL", ACCENT, ACCENT_BG);
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 2.5, ACCENT);
                    });
                });
                let edge = ui.max_rect().expand2(Vec2::new(24.0, 14.0));
                ui.painter()
                    .hline(edge.x_range(), edge.bottom(), Stroke::new(1.0_f32, BORDER));
            });
    }

    fn footer(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(42.0)
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(24, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        2.5,
                        if self.pending.is_some() {
                            AMBER
                        } else {
                            ACCENT
                        },
                    );
                    ui.label(text(
                        if self.pending.is_some() {
                            "Request in flight"
                        } else {
                            "Ready when you are"
                        },
                        11.0,
                        MUTED,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(text("Send request", 11.0, MUTED));
                        ui.label(mono(shortcut("Enter"), 10.0, DIM));
                        ui.add_space(12.0);
                        let (divider, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 12.0), Sense::hover());
                        ui.painter().vline(
                            divider.center().x,
                            divider.y_range(),
                            Stroke::new(1.0_f32, BORDER),
                        );
                        ui.add_space(12.0);
                        ui.label(text("Saved on this device", 11.0, DIM));
                    });
                });
                let edge = ui.max_rect().expand2(Vec2::new(24.0, 10.0));
                ui.painter()
                    .hline(edge.x_range(), edge.top(), Stroke::new(1.0_f32, BORDER));
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let mut next_action = None;
        let mut next_dialog = None;
        let mut variable_scope = None;
        let mut copy_request = None;
        let mut preview_request = None;
        egui::SidePanel::left("sidebar")
            .exact_width(248.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(18, 20)),
            )
            .show_animated(ctx, !self.sidebar_collapsed, |ui| {
                let edge = ui.max_rect().expand2(Vec2::new(18.0, 20.0));
                ui.painter()
                    .vline(edge.right(), edge.y_range(), Stroke::new(1.0_f32, BORDER));
                ui.add_enabled_ui(self.pending.is_none(), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if sidebar_tab(
                            ui,
                            Icon::Folder,
                            "Collections",
                            self.sidebar_tab == SidebarTab::Requests,
                        )
                        .clicked()
                        {
                            self.sidebar_tab = SidebarTab::Requests;
                        }
                        if sidebar_tab(
                            ui,
                            Icon::Clock,
                            "History",
                            self.sidebar_tab == SidebarTab::History,
                        )
                        .clicked()
                        {
                            self.sidebar_tab = SidebarTab::History;
                        }
                    });
                    ui.add_space(10.0);
                    Frame::new()
                        .fill(SURFACE)
                        .corner_radius(6)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                draw_icon(ui.painter(), rect, Icon::Search, DIM);
                                let output = TextEdit::singleline(&mut self.search)
                                        .hint_text(text("Find a request...", 12.0, DIM))
                                        .frame(false)
                                        .desired_width(ui.available_width())
                                        .font(FontId::proportional(12.0)).show(ui);
                                crate::editor::paint_caret(ui, &output, 12.0);
                            });
                        });
                    ui.add_space(8.0);
                    if action_button(ui, Icon::Plus, "New request", false, ui.available_width())
                        .on_hover_text(shortcut("N"))
                        .clicked()
                    {
                        next_action = Some(Action::New(self.workspace.draft.collection_id));
                    }
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.label(text(
                            if self.sidebar_tab == SidebarTab::Requests {
                                "COLLECTIONS"
                            } else {
                                "RECENT ACTIVITY"
                            },
                            10.0,
                            DIM,
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.sidebar_tab == SidebarTab::Requests {
                                if icon_button(ui, Icon::Plus, "New collection").clicked() {
                                    next_dialog = Some(Dialog::collection(None, ""));
                                }
                            } else if !self.workspace.history.is_empty()
                                && icon_button(ui, Icon::Trash, "Clear history").clicked()
                            {
                                next_dialog = Some(Dialog::ClearHistory);
                            }
                        });
                    });
                    let search = self.search.to_lowercase();
                    ScrollArea::vertical()
                        .id_salt("request_list")
                        .max_height((ui.available_height() - 86.0).max(100.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            if egui::DragAndDrop::has_payload_of_type::<DraggedRequest>(ctx)
                                && let Some(pointer) = ctx.pointer_interact_pos()
                                && ui.clip_rect().contains(pointer) {
                                let step = ui.input(|input| input.stable_dt.min(0.05)) * 260.0;
                                let delta = if pointer.y < ui.clip_rect().top() + 28.0 { step } else if pointer.y > ui.clip_rect().bottom() - 28.0 { -step } else { 0.0 };
                                if delta != 0.0 { ui.scroll_with_delta(Vec2::new(0.0, delta)); ctx.request_repaint(); }
                            }
                            let mut found = false;
                            if self.sidebar_tab == SidebarTab::Requests {
                                let mut groups: Vec<_> = self
                                    .workspace
                                    .collections
                                    .iter()
                                    .map(|c| (Some(c.id), c.name.as_str()))
                                    .collect();
                                groups.push((None, "Unfiled"));
                                for (id, name) in groups {
                                    let group_match = name.to_lowercase().contains(&search);
                                    let requests: Vec<_> = self
                                        .workspace
                                        .requests
                                        .iter()
                                        .filter(|r| {
                                            r.collection_id == id
                                                && (group_match
                                                    || format!("{} {} {}", r.name, r.url, r.method)
                                                        .to_lowercase()
                                                        .contains(&search))
                                        })
                                        .collect();
                                    if !search.is_empty() && !group_match && requests.is_empty() {
                                        continue;
                                    }
                                    if id.is_none()
                                        && requests.is_empty()
                                        && !self.workspace.collections.is_empty()
                                        && !egui::DragAndDrop::has_payload_of_type::<DraggedRequest>(ctx)
                                    {
                                        continue;
                                    }
                                    found = true;
                                    let empty = requests.is_empty();
                                    let header = egui::CollapsingHeader::new(text(
                                        format!("{}   {}", shorten(name, 22), requests.len()),
                                        12.0,
                                        TEXT,
                                    ))
                                    .id_salt(("collection", id))
                                    .default_open(true)
                                    .open(if search.is_empty() { None } else { Some(true) })
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        if empty {
                                            ui.label(text(if egui::DragAndDrop::has_payload_of_type::<DraggedRequest>(ctx) { "Drop request here" } else { "No requests yet" }, 11.0, DIM));
                                        }
                                        for request in requests {
                                            let active =
                                                self.workspace.selected == Some(request.id);
                                            let response = ui.push_id(request.id, |ui| request_row(ui, request, active, None)).inner;
                                            response.dnd_set_drag_payload(DraggedRequest(request.id));
                                            if let Some(payload) = response.dnd_hover_payload::<DraggedRequest>() && payload.0 != request.id {
                                                let after = ui.input(|input| input.pointer.interact_pos().is_some_and(|p| p.y >= response.rect.center().y));
                                                let y = if after { response.rect.bottom() + 1.0 } else { response.rect.top() - 1.0 };
                                                ui.painter().hline(response.rect.x_range(), y, Stroke::new(2.0_f32, ACCENT));
                                                ui.painter().circle_filled(egui::pos2(response.rect.left(), y), 3.0, ACCENT);
                                                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                                if let Some(payload) = response.dnd_release_payload::<DraggedRequest>() {
                                                    let placement = if after { model::RequestPlacement::After(request.id) } else { model::RequestPlacement::Before(request.id) };
                                                    next_action = Some(Action::Reorder(payload.0, id, placement));
                                                }
                                            }
                                            if response.clicked() && !active {
                                                next_action = Some(Action::Open(request.id));
                                            }
                                            response.context_menu(|ui| {
                                                if ui.button("Preview cURL...").clicked() {
                                                    preview_request = Some(request.clone());
                                                    ui.close();
                                                }
                                                if ui.button("Copy as cURL").clicked() {
                                                    copy_request = Some(request.clone());
                                                    ui.close();
                                                }
                                                ui.menu_button("Move to collection", |ui| {
                                                    if ui
                                                        .selectable_label(
                                                            request.collection_id.is_none(),
                                                            "Unfiled",
                                                        )
                                                        .clicked()
                                                    {
                                                        next_action =
                                                            Some(Action::Move(request.id, None));
                                                        ui.close();
                                                    }
                                                    for collection in &self.workspace.collections {
                                                        if ui
                                                            .selectable_label(
                                                                request.collection_id
                                                                    == Some(collection.id),
                                                                &collection.name,
                                                            )
                                                            .clicked()
                                                        {
                                                            next_action = Some(Action::Move(
                                                                request.id,
                                                                Some(collection.id),
                                                            ));
                                                            ui.close();
                                                        }
                                                    }
                                                });
                                                if ui.button("Duplicate").clicked() {
                                                    next_action =
                                                        Some(Action::Duplicate(request.id));
                                                    ui.close();
                                                }
                                                ui.separator();
                                                if ui
                                                    .button(text("Delete request...", 12.0, RED))
                                                    .clicked()
                                                {
                                                    next_dialog =
                                                        Some(Dialog::DeleteRequest(request.id));
                                                    ui.close();
                                                }
                                            });
                                        }
                                    });
                                    if empty && let Some(body) = &header.body_response
                                        && body.dnd_hover_payload::<DraggedRequest>().is_some() {
                                        ui.painter().rect_stroke(body.rect.expand(3.0), 5, Stroke::new(1.0_f32, ACCENT), egui::StrokeKind::Inside);
                                        if let Some(payload) = body.dnd_release_payload::<DraggedRequest>() {
                                            next_action = Some(Action::Reorder(payload.0, id, model::RequestPlacement::End));
                                        }
                                    }
                                    if header.header_response.dnd_hover_payload::<DraggedRequest>().is_some() {
                                        ui.painter().rect_stroke(header.header_response.rect.expand(2.0), 5, Stroke::new(1.0_f32, ACCENT), egui::StrokeKind::Inside);
                                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                        if let Some(payload) = header.header_response.dnd_release_payload::<DraggedRequest>() {
                                            next_action = Some(Action::Reorder(payload.0, id, model::RequestPlacement::End));
                                        }
                                    }
                                    header.header_response.context_menu(|ui| {
                                        if ui.button("New request").clicked() {
                                            next_action = Some(Action::New(id));
                                            ui.close();
                                        }
                                        if let Some(id) = id {
                                            if ui.button("Rename collection...").clicked() {
                                                next_dialog =
                                                    Some(Dialog::collection(Some(id), name));
                                                ui.close();
                                            }
                                            if ui.button("Collection variables...").clicked() {
                                                variable_scope = Some(Some(id));
                                                ui.close();
                                            }
                                            ui.separator();
                                            if ui
                                                .button(text("Delete collection...", 12.0, RED))
                                                .clicked()
                                            {
                                                next_dialog = Some(Dialog::DeleteCollection(id));
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            } else {
                                for (index, entry) in self.workspace.history.iter().enumerate() {
                                    if !format!(
                                        "{} {} {}",
                                        entry.request.name, entry.request.url, entry.request.method
                                    )
                                    .to_lowercase()
                                    .contains(&search)
                                    {
                                        continue;
                                    }
                                    found = true;
                                    let note = format!(
                                        "{} · {}",
                                        entry.status.map_or("Failed".into(), |s| s.to_string()),
                                        relative_time(entry.timestamp)
                                    );
                                    let row = request_row(ui, &entry.request, false, Some(&note));
                                    if row.clicked() {
                                        next_action = Some(Action::History(index));
                                    }
                                    row.context_menu(|ui| {
                                        if ui.button("Copy as cURL").clicked() {
                                            copy_request = Some(entry.request.clone());
                                            ui.close();
                                        }
                                    });
                                }
                            }
                            if !found {
                                ui.add_space(16.0);
                                ui.label(text(
                                    if !search.is_empty() {
                                        "No matching requests."
                                    } else {
                                        "Sent requests will appear here."
                                    },
                                    12.0,
                                    MUTED,
                                ));
                            }
                        });
                });
                let bottom = ui.max_rect().bottom();
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
                        egui::pos2(ui.min_rect().left(), bottom - 58.0),
                        egui::pos2(ui.max_rect().right(), bottom),
                    )),
                    |ui| {
                        line(ui);
                        ui.add_space(10.0);
                        ui.label(text("Everything in its place.", 11.5, MUTED));
                        ui.label(text(
                            "Collections, requests, and a little clarity.",
                            10.0,
                            DIM,
                        ));
                    },
                );
            });
        if let Some(payload) = egui::DragAndDrop::payload::<DraggedRequest>(ctx)
            && let Some(request) = self.workspace.requests.iter().find(|r| r.id == payload.0)
            && let Some(pointer) = ctx.pointer_interact_pos()
        {
            egui::Area::new(egui::Id::new("request_drag_preview"))
                .order(egui::Order::Tooltip)
                .fixed_pos(pointer + Vec2::new(14.0, 14.0))
                .interactable(false)
                .fade_in(false)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(SURFACE)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(7)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(mono(
                                    &request.method,
                                    10.0,
                                    method_color(&request.method),
                                ));
                                ui.label(text(shorten(&request.name, 24), 12.0, TEXT));
                            });
                        });
                });
        }
        if let Some(action) = next_action {
            self.ask_action(action);
        }
        if let Some(dialog) = next_dialog {
            self.dialog = Some(dialog);
        }
        if let Some(scope) = variable_scope {
            self.open_variables(scope);
        }
        if let Some(request) = copy_request {
            self.copy_curl(ctx, &request);
        }
        if let Some(request) = preview_request {
            self.preview_curl(&request);
        }
    }

    fn workspace(&mut self, ctx: &egui::Context) -> SplitLayout {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(0))
            .show(ctx, |ui| {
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

    fn request_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            let mut collection = self.workspace.draft.collection_id;
            egui::ComboBox::from_id_salt("request_collection")
                .width(110.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .selected_text(text(
                    self.workspace.collection_name(collection),
                    11.5,
                    MUTED,
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut collection, None, "Unfiled");
                    for item in &self.workspace.collections {
                        ui.selectable_value(&mut collection, Some(item.id), &item.name);
                    }
                });
            self.workspace.draft.collection_id = collection;
            ui.label(text("/", 16.0, DIM));
            let title_width = (ui.available_width()
                - if self.workspace.dirty() { 298.0 } else { 202.0 })
            .max(200.0);
            let output = TextEdit::singleline(&mut self.workspace.draft.name)
                .font(FontId::proportional(18.0))
                .frame(false)
                .margin(Margin::ZERO)
                .desired_width(title_width)
                .hint_text("Untitled request")
                .show(ui);
            crate::editor::paint_caret(ui, &output, 18.0);
            if self.workspace.dirty() {
                pill(ui, "UNSAVED", AMBER, Color32::from_rgb(46, 39, 27));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action_button(ui, Icon::Save, "Save", false, 86.0)
                    .on_hover_text(shortcut("S"))
                    .clicked()
                {
                    self.save_request();
                }
                if action_button(ui, Icon::Copy, "cURL", false, 90.0)
                    .on_hover_text("Preview this request as a cURL command")
                    .clicked()
                {
                    self.preview_curl(&self.workspace.draft.clone());
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let address_width = ui.available_width() - 110.0;
            Frame::new()
                .fill(SIDE)
                .corner_radius(8)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(address_width - 18.0);
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("http_method")
                            .width(88.0)
                            .selected_text(mono(
                                &self.workspace.draft.method,
                                12.0,
                                method_color(&self.workspace.draft.method),
                            ))
                            .show_ui(ui, |ui| {
                                for method in model::METHODS {
                                    ui.selectable_value(
                                        &mut self.workspace.draft.method,
                                        method.into(),
                                        mono(method, 12.0, method_color(method)),
                                    );
                                }
                            });
                        let (divider, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 24.0), Sense::hover());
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
                        let completed =
                            crate::completion::before(ui, id, &mut self.workspace.draft.url);
                        let mut output = TextEdit::singleline(&mut self.workspace.draft.url)
                            .id(id)
                            .font(FontId::monospace(12.5))
                            .frame(false)
                            .margin(Margin::ZERO)
                            .vertical_align(Align::Center)
                            .hint_text("https://api.example.com/v1/hello")
                            .desired_width(ui.available_width().max(100.0))
                            .min_size(Vec2::new(0.0, 32.0))
                            .show(ui);
                        crate::completion::after_with_caret_height(
                            ui,
                            &mut self.workspace.draft.url,
                            &mut output,
                            &variables,
                            Some(18.0),
                        );
                        let input = output.response;
                        if self.focus_url {
                            input.request_focus();
                            self.focus_url = false;
                        }
                        if input.changed() || completed {
                            self.workspace.draft.sync_params_from_url();
                        }
                    });
                });
            if action_button_sized(
                ui,
                Icon::Arrow,
                if self.pending.is_some() {
                    "Sending"
                } else {
                    "Send"
                },
                true,
                Vec2::new(102.0, 46.0),
            )
            .on_hover_text(shortcut("↵"))
            .clicked()
            {
                self.send(ctx);
            }
        });
        ui.add_space(4.0);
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(
                    match self.request_tab {
                        RequestTab::Params => "QUERY PARAMETERS",
                        RequestTab::Authorization => "",
                        RequestTab::Headers => "REQUEST HEADERS",
                        RequestTab::Body => "REQUEST BODY",
                    },
                    9.5,
                    DIM,
                ));
            });
        });
        line(ui);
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
                let width = ui.available_width();
                Frame::new()
                    .fill(SIDE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(10)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width((width - 34.0).max(240.0));
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let auth = &mut self.workspace.draft.auth;
                        ui.horizontal(|ui| {
                            ui.label(heading("Authorization", 14.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                egui::ComboBox::from_id_salt("authorization_type")
                                    .width(164.0)
                                    .selected_text(text(auth_label(auth.kind), 12.0, TEXT))
                                    .show_ui(ui, |ui| {
                                        for kind in [
                                            AuthKind::None,
                                            AuthKind::Bearer,
                                            AuthKind::Basic,
                                            AuthKind::ApiKey,
                                        ] {
                                            ui.selectable_value(
                                                &mut auth.kind,
                                                kind,
                                                text(auth_label(kind), 12.0, TEXT),
                                            );
                                        }
                                    });
                            });
                        });
                        line(ui);
                        fade_content(ui, auth.kind as u8);
                        match auth.kind {
                            AuthKind::None => {
                                ui.label(text("No credentials added", 12.0, TEXT));
                                ui.label(text(
                                    "Choose an auth type above if your API requires credentials.",
                                    11.0,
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
                                ui.label(mono("Authorization: Bearer <token>", 11.0, DIM));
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
                                    11.0,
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
                                    ui.label(text("Add to", 12.0, MUTED));
                                    egui::ComboBox::from_id_salt("api_key_location")
                                        .width(140.0)
                                        .selected_text(text(
                                            if auth.location == KeyLocation::Header {
                                                "Headers"
                                            } else {
                                                "Query params"
                                            },
                                            12.0,
                                            TEXT,
                                        ))
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(
                                                &mut auth.location,
                                                KeyLocation::Header,
                                                text("Headers", 12.0, TEXT),
                                            );
                                            ui.selectable_value(
                                                &mut auth.location,
                                                KeyLocation::Query,
                                                text("Query params", 12.0, TEXT),
                                            );
                                        });
                                });
                            }
                        }
                        if auth.kind != AuthKind::None {
                            line(ui);
                            ui.horizontal(|ui| {
                                ui.checkbox(
                                    &mut self.reveal_auth,
                                    text("Show credentials", 11.0, MUTED),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(text("Variables supported", 10.5, DIM));
                                    ui.label(mono("{{name}}", 10.5, AMBER));
                                });
                            });
                        }
                    });
            });
    }

    fn body_editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (kind, label) in [
                (BodyKind::None, "None"),
                (BodyKind::Json, "JSON"),
                (BodyKind::Text, "Text"),
            ] {
                if ui
                    .selectable_label(
                        self.workspace.draft.body_kind == kind,
                        text(
                            label,
                            11.0,
                            if self.workspace.draft.body_kind == kind {
                                ACCENT
                            } else {
                                MUTED
                            },
                        ),
                    )
                    .clicked()
                {
                    self.workspace.draft.body_kind = kind;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.toggle_value(&mut self.wrap_body, text("Wrap", 11.0, MUTED));
                if self.workspace.draft.body_kind == BodyKind::Json
                    && ui
                        .add_enabled(
                            !self.workspace.draft.body.trim().is_empty(),
                            egui::Button::new(text("Format JSON", 11.0, MUTED)).frame(false),
                        )
                        .clicked()
                {
                    match crate::json::format(&self.workspace.draft.body, true) {
                        Ok(value) => {
                            self.workspace.draft.body = value;
                        }
                        Err(error) => self.notify(&format!("Invalid JSON: {error}")),
                    }
                }
            });
        });
        if self.workspace.draft.body_kind == BodyKind::None {
            ui.add_space(12.0);
            ui.label(text("This request has no body.", 12.0, MUTED));
        } else {
            let json = self.workspace.draft.body_kind == BodyKind::Json;
            if json {
                let body = &self.workspace.draft.body;
                if self.body_check.as_ref().is_none_or(|(old, _)| old != body) {
                    let validation = if body.trim().is_empty() {
                        Ok(())
                    } else {
                        crate::json::validate(body, true)
                    };
                    self.body_check = Some((body.clone(), validation));
                }
                if let Some((_, result)) = &self.body_check {
                    let (label, color) = match result {
                        Ok(()) if body.trim().is_empty() => ("No request body".to_owned(), DIM),
                        Ok(()) if body.contains("{{") => (
                            "JSON template · checked again after resolving variables".to_owned(),
                            AMBER,
                        ),
                        Ok(()) => ("Valid JSON".to_owned(), DIM),
                        Err(error) => (error.to_string(), RED),
                    };
                    ui.label(text(label, 10.5, color));
                }
            }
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
                .corner_radius(6)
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
                                                "Write your request body..."
                                            },
                                            12.0,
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
                                                FontId::monospace(10.0),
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

    fn response_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.response_code
            .update(&self.response_text, self.response_json);
        let summary = self.response.as_ref().map(|r| {
            (
                r.status,
                r.reason.clone(),
                r.elapsed_ms,
                r.size,
                r.headers.len(),
            )
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if self.response_collapsed {
                ui.label(text("Response", 13.0, TEXT));
            } else {
                if tab(ui, "Body", self.response_tab == ResponseTab::Body, None).clicked() {
                    self.response_tab = ResponseTab::Body;
                }
                if tab(
                    ui,
                    "Headers",
                    self.response_tab == ResponseTab::Headers,
                    summary.as_ref().map(|r| r.4),
                )
                .clicked()
                {
                    self.response_tab = ResponseTab::Headers;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(
                    ui,
                    if self.response_collapsed {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    if self.response_collapsed {
                        "Expand response"
                    } else {
                        "Collapse response"
                    },
                )
                .clicked()
                {
                    if self.response_collapsed {
                        self.request_height = self.response_restore_height;
                    } else {
                        self.response_restore_height = self.request_height;
                    }
                    self.response_collapsed = !self.response_collapsed;
                    ctx.request_repaint();
                }
                ui.add_space(8.0);
                if let Some((status, reason, elapsed, size, _)) = &summary {
                    ui.label(mono(model::format_size(*size), 10.5, MUTED));
                    ui.label(text("·", 12.0, DIM));
                    ui.label(mono(format!("{elapsed} ms"), 10.5, MUTED));
                    ui.add_space(4.0);
                    pill(
                        ui,
                        &format!("{status} {reason}"),
                        status_color(*status),
                        ACCENT_BG,
                    );
                } else {
                    ui.label(text(
                        if self.pending.is_some() {
                            "SENDING"
                        } else if self.error.is_some() {
                            "REQUEST FAILED"
                        } else {
                            "RESPONSE"
                        },
                        10.0,
                        DIM,
                    ));
                }
            });
        });
        if self.response_collapsed {
            return;
        }
        line(ui);
        if let Some(response) = &self.response {
            if self.response_tab == ResponseTab::Body {
                ui.horizontal(|ui| {
                    ui.label(mono(
                        if self.response_json {
                            "{ } JSON"
                        } else {
                            "TEXT"
                        },
                        11.0,
                        MUTED,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Copy, "Copy response body").clicked() {
                            ctx.copy_text(self.response_text.clone());
                            self.toast = Some(("Response copied".into(), Instant::now()));
                        }
                        ui.toggle_value(&mut self.wrap_response, text("Wrap", 11.0, MUTED));
                        if self.response_json {
                            if icon_button(ui, Icon::ChevronDown, "Expand all JSON sections")
                                .clicked()
                            {
                                self.response_code.expand_all();
                            }
                            if icon_button(ui, Icon::ChevronUp, "Collapse all JSON sections")
                                .clicked()
                            {
                                self.response_code.collapse_all();
                            }
                        }
                        let old = self.pretty;
                        if ui
                            .selectable_label(
                                !self.pretty || !self.response_json,
                                text(
                                    "Raw",
                                    11.0,
                                    if !self.pretty || !self.response_json {
                                        TEXT
                                    } else {
                                        DIM
                                    },
                                ),
                            )
                            .clicked()
                        {
                            self.pretty = false;
                        }
                        if ui
                            .add_enabled(
                                self.response_json,
                                egui::Button::selectable(
                                    self.pretty && self.response_json,
                                    text("Pretty", 11.0, if self.pretty { ACCENT } else { DIM }),
                                ),
                            )
                            .clicked()
                        {
                            self.pretty = true;
                        }
                        if old != self.pretty {
                            self.response_text = if self.pretty {
                                response.pretty_body()
                            } else {
                                response.body.clone()
                            };
                            self.response_code
                                .update(&self.response_text, self.response_json);
                        }
                    });
                });
            }
            ui.add_space(8.0);
            if response.truncated {
                ui.label(text(
                    "Preview limited to 2 MB. Size shows the bytes retained.",
                    11.0,
                    AMBER,
                ));
            }
            if response.binary {
                ui.label(text("Binary response", 11.0, AMBER));
            }
            if self.response_tab == ResponseTab::Body
                && let Some(error) = &self.response_json_error
            {
                ui.label(text(format!("Invalid JSON · {error}"), 10.5, RED));
            }
            if response.final_url
                != self
                    .workspace
                    .resolve_request(&self.workspace.draft)
                    .and_then(|request| request.prepared_url())
                    .map(|u| u.to_string())
                    .unwrap_or_default()
            {
                ui.label(text(
                    format!("Redirected to {}", response.final_url),
                    10.5,
                    DIM,
                ));
            }
            fade_content(
                ui,
                (
                    self.response_tab as u8,
                    self.pretty,
                    response.elapsed_ms,
                    response.size,
                ),
            );
            match self.response_tab {
                ResponseTab::Body => {
                    if self.response_text.is_empty() {
                        ui.add_space(22.0);
                        ui.label(text("The server returned an empty body.", 12.0, MUTED));
                    } else {
                        code_view(ui, &mut self.response_code, self.wrap_response);
                    }
                }
                ResponseTab::Headers => {
                    ScrollArea::both()
                        .id_salt("response_headers")
                        .auto_shrink([false, false])
                        .min_scrolled_height(0.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let width = ui.available_width().max(560.0);
                            for (index, (key, value)) in response.headers.iter().enumerate() {
                                let (row, _) =
                                    ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
                                if index % 2 == 1 {
                                    ui.painter().rect_filled(row, 3, SURFACE);
                                }
                                let middle = row.left() + (width * 0.28).max(180.0);
                                let key_rect = egui::Rect::from_min_max(
                                    row.min + Vec2::new(10.0, 9.0),
                                    egui::pos2(middle - 12.0, row.bottom() - 9.0),
                                );
                                let value_rect = egui::Rect::from_min_max(
                                    egui::pos2(middle + 10.0, row.top() + 9.0),
                                    row.max - Vec2::new(10.0, 9.0),
                                );
                                for (rect, value, color) in
                                    [(key_rect, key, BLUE), (value_rect, value, MUTED)]
                                {
                                    let mut cell = ui.new_child(
                                        egui::UiBuilder::new()
                                            .id_salt((index, rect.left().to_bits()))
                                            .max_rect(rect)
                                            .layout(Layout::top_down(Align::Min)),
                                    );
                                    cell.add(
                                        egui::Label::new(mono(value, 11.5, color))
                                            .selectable(true)
                                            .extend(),
                                    );
                                }
                            }
                        });
                }
            }
        } else if let Some(pending) = &self.pending {
            centered_state(ui, 112.0, |ui| {
                ui.add(egui::Spinner::new().size(30.0).color(ACCENT));
                ui.add_space(15.0);
                ui.label(text("A little ping, waiting for a pong.", 18.0, TEXT));
                ui.label(text(
                    format!(
                        "Connecting to your API · {:.1}s",
                        pending.started.elapsed().as_secs_f32()
                    ),
                    12.0,
                    MUTED,
                ));
            });
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if let Some(error) = &self.error {
            let height = 120.0 + error.lines().count() as f32 * 18.0;
            centered_state(ui, height, |ui| {
                ScrollArea::vertical()
                    .id_salt("request_error_details")
                    .auto_shrink([false, false])
                    .min_scrolled_height(0.0)
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        ui.painter()
                            .circle_stroke(rect.center(), 18.0, Stroke::new(1.0_f32, RED));
                        draw_icon(ui.painter(), rect.shrink(10.0), Icon::Close, RED);
                        ui.add_space(10.0);
                        ui.label(text("That ping didn't make it.", 18.0, TEXT));
                        ui.add(
                            egui::Label::new(text(error, 12.0, MUTED))
                                .wrap()
                                .selectable(true),
                        );
                    });
            });
        } else {
            let height = ui.available_height();
            let compact = height < 280.0;
            let tiny = height < 150.0;
            centered_state(
                ui,
                if tiny {
                    65.0
                } else if compact {
                    128.0
                } else {
                    226.0
                },
                |ui| {
                    if tiny {
                        ui.label(heading("Ready for a response", 16.0));
                        ui.label(text("Send a request to see it here.", 11.5, MUTED));
                        return;
                    }
                    Frame::new().fill(Color32::from_rgb(25, 28, 26)).stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(12).inner_margin(if compact { 20 } else { 24 }).show(ui, |ui| {
                        ui.set_width(350.0_f32.min(ui.available_width()));
                        ui.with_layout(Layout::top_down(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            if !compact {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                                brand(ui.painter(), rect);
                            }
                            ui.label(heading("Ready for a response", if compact { 17.0 } else { 20.0 }));
                            ui.add(egui::Label::new(text("Send your request to see the status, headers, and body here.", 12.0, MUTED)).wrap());
                            if !compact {
                                ui.horizontal(|ui| {
                                    let shortcut_width = 145.0;
                                    ui.add_space(((ui.available_width() - shortcut_width) / 2.0).max(0.0));
                                    for key in [if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" }, "Enter"] {
                                        Frame::new().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(4).inner_margin(Margin::symmetric(6, 3))
                                            .show(ui, |ui| { ui.label(mono(key, 10.0, MUTED)); });
                                    }
                                    ui.label(text("to send", 11.0, DIM));
                                });
                            }
                        });
                    });
                },
            );
        }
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
        BG.to_normalized_gamma_f32()
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitLayout {
    request: egui::Rect,
    response: egui::Rect,
}

const RESPONSE_BAR_HEIGHT: f32 = 42.0;
const REQUEST_TOOLBAR_HEIGHT: f32 = 176.0;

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
    let y = area.top() + resolved + HANDLE * 0.5;
    let active = drag.hovered() || drag.dragged() || drag.has_focus();
    ui.painter()
        .hline(area.x_range(), y, Stroke::new(1.0_f32, BORDER));
    ui.painter().rect_filled(
        egui::Rect::from_center_size(egui::pos2(area.center().x, y), Vec2::new(36.0, 4.0)),
        2,
        DIM.lerp_to_gamma(ACCENT, motion(ui, &drag, "hover", active)),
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

fn auth_label(kind: AuthKind) -> &'static str {
    match kind {
        AuthKind::None => "No Auth",
        AuthKind::Bearer => "Bearer Token",
        AuthKind::Basic => "Basic Auth",
        AuthKind::ApiKey => "API Key",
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
    ui.label(text(label, 12.0, MUTED));
    let id = ui.make_persistent_id(("auth_field", label));
    crate::completion::before(ui, id, value);
    let mut output = TextEdit::singleline(value)
        .id(id)
        .password(secret)
        .font(FontId::monospace(12.0))
        .margin(Margin::symmetric(10, 7))
        .desired_width(ui.available_width())
        .min_size(Vec2::new(0.0, 32.0))
        .hint_text(text(hint, 12.0, DIM))
        .show(ui);
    crate::completion::after(ui, value, &mut output, variables);
}

fn sidebar_tab(ui: &mut egui::Ui, icon: Icon, label: &str, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(105.0), 34.0),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let selected = motion(ui, &response, "selected", active);
    let hover = motion(ui, &response, "hover", response.hovered());
    ui.painter().rect_filled(
        rect,
        6,
        Color32::TRANSPARENT
            .lerp_to_gamma(SURFACE, hover)
            .lerp_to_gamma(HOVER, selected),
    );
    draw_icon(
        ui.painter(),
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(16.0)),
        icon,
        MUTED.lerp_to_gamma(ACCENT, selected),
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(31.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        MUTED.lerp_to_gamma(TEXT, selected),
    );
    response
}

fn request_row(
    ui: &mut egui::Ui,
    request: &Request,
    active: bool,
    note: Option<&str>,
) -> egui::Response {
    let height = if note.is_some() { 66.0 } else { 50.0 };
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        if note.is_none() {
            Sense::click_and_drag()
        } else {
            Sense::click()
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &request.name)
    });
    let selected = motion(ui, &response, "selected", active);
    let hover = motion(ui, &response, "hover", response.hovered());
    ui.painter().rect_filled(
        rect,
        7,
        Color32::TRANSPARENT
            .lerp_to_gamma(SURFACE, hover)
            .lerp_to_gamma(Color32::from_rgb(32, 38, 29), selected),
    );
    if selected > 0.0 {
        ui.painter().vline(
            rect.left() + 1.0,
            rect.top() + 12.0..=rect.bottom() - 12.0,
            Stroke::new(2.0_f32, ACCENT.gamma_multiply(selected)),
        );
    }
    let left = rect.left() + 12.0;
    let top = rect.top() + 10.0;
    let method = if request.method == "DELETE" {
        "DEL"
    } else if request.method == "OPTIONS" {
        "OPT"
    } else {
        &request.method
    };
    ui.painter().text(
        egui::pos2(left, top + 2.0),
        egui::Align2::LEFT_TOP,
        method,
        FontId::monospace(9.0),
        method_color(&request.method),
    );
    let name = shorten(&request.name, 20);
    ui.painter().text(
        egui::pos2(left + 44.0, top),
        egui::Align2::LEFT_TOP,
        name,
        FontId::proportional(12.0),
        MUTED.lerp_to_gamma(TEXT, selected),
    );
    let host = reqwest::Url::parse(&request.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| "No URL yet".into());
    ui.painter().text(
        egui::pos2(left + 44.0, top + 19.0),
        egui::Align2::LEFT_TOP,
        shorten(&host, 24),
        FontId::proportional(9.5),
        DIM,
    );
    if let Some(note) = note {
        ui.painter().text(
            egui::pos2(left + 44.0, top + 36.0),
            egui::Align2::LEFT_TOP,
            note,
            FontId::monospace(9.0),
            DIM,
        );
    }
    response
        .on_hover_cursor(if note.is_none() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::PointingHand
        })
        .on_hover_text(&request.url)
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
    let size = ui.available_size();
    Frame::new()
        .fill(SIDE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_size((size - Vec2::splat(34.0)).max(Vec2::ZERO));
            ui.label(heading(
                if params {
                    "Query parameters"
                } else {
                    "Request headers"
                },
                14.0,
            ));
            ui.add_space(4.0);
            pair_table(ui, pairs, params, variables, columns)
        })
        .inner
}

fn pair_table(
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
    ui.painter().rect(
        header,
        0,
        SURFACE,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    for (left, label) in [
        (x + 43.0, "Key"),
        (key_end + 12.0, "Value"),
        (value_end + 12.0, "Description"),
    ] {
        ui.painter().text(
            egui::pos2(left, header.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            MUTED,
        );
    }
    for (index, at) in [key_end, value_end].into_iter().enumerate() {
        ui.painter().vline(
            at,
            header.y_range(),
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
                for (index, pair) in pairs.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
                        ui.painter().rect(
                            row,
                            0,
                            SIDE,
                            Stroke::new(1.0_f32, BORDER),
                            egui::StrokeKind::Inside,
                        );
                        for at in [key_end, value_end] {
                            ui.painter()
                                .vline(at, row.y_range(), Stroke::new(1.0_f32, BORDER));
                        }
                        let check = egui::Rect::from_center_size(
                            row.left_center() + Vec2::new(19.0, 0.0),
                            Vec2::splat(22.0),
                        );
                        changed |= ui
                            .put(check, egui::Checkbox::without_text(&mut pair.enabled))
                            .changed();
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
                                .font(FontId::monospace(12.0))
                                .text_color(if pair.enabled { TEXT } else { DIM })
                                .frame(false)
                                .margin(Margin::ZERO)
                                .vertical_align(Align::Center)
                                .desired_width(rect.width())
                                .min_size(rect.size())
                                .hint_text(text(hint, 12.0, DIM))
                                .show(&mut field_ui);
                            if column < 2 {
                                crate::completion::after(ui, value, &mut output, variables);
                            } else {
                                crate::editor::paint_caret(ui, &output, 12.0);
                            }
                            let edited = output.response.changed() || completed;
                            if column < 2 {
                                changed |= edited;
                            }
                        }
                        let close_rect = egui::Rect::from_center_size(
                            row.right_center() - Vec2::new(19.0, 0.0),
                            Vec2::splat(28.0),
                        );
                        let mut close_ui =
                            ui.new_child(egui::UiBuilder::new().max_rect(close_rect));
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

fn code_view(ui: &mut egui::Ui, document: &mut crate::json::CodeDocument, wrap: bool) {
    if wrap {
        wrapped_code_view(ui, document);
        return;
    }
    let mut toggle = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().interact_size.y = RESPONSE_LINE_HEIGHT;
        ScrollArea::both()
            .id_salt("response_code")
            .auto_shrink([false, false])
            .min_scrolled_height(0.0)
            .show_rows(
                ui,
                RESPONSE_LINE_HEIGHT,
                document.visible.len(),
                |ui, range| {
                    for row in range {
                        let index = document.visible[row];
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (number, _) = ui.allocate_exact_size(
                                Vec2::new(32.0, RESPONSE_LINE_HEIGHT),
                                Sense::hover(),
                            );
                            ui.painter().text(
                                number.right_center(),
                                Align2::RIGHT_CENTER,
                                (index + 1).to_string(),
                                FontId::monospace(10.0),
                                DIM,
                            );
                            let (fold, click) = ui.allocate_exact_size(
                                Vec2::new(14.0, RESPONSE_LINE_HEIGHT),
                                Sense::click(),
                            );
                            if document.fold_end(index).is_some() {
                                let collapsed = document.is_collapsed(index);
                                let label = if collapsed {
                                    "Expand JSON section"
                                } else {
                                    "Collapse JSON section"
                                };
                                click.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        ui.is_enabled(),
                                        label,
                                    )
                                });
                                let c = fold.center();
                                let points = if collapsed {
                                    vec![
                                        c + Vec2::new(-2.0, -3.0),
                                        c + Vec2::new(2.0, 0.0),
                                        c + Vec2::new(-2.0, 3.0),
                                    ]
                                } else {
                                    vec![
                                        c + Vec2::new(-3.0, -2.0),
                                        c + Vec2::new(3.0, -2.0),
                                        c + Vec2::new(0.0, 2.0),
                                    ]
                                };
                                ui.painter().add(egui::Shape::convex_polygon(
                                    points,
                                    if click.hovered() { TEXT } else { DIM },
                                    Stroke::NONE,
                                ));
                                if click.on_hover_text(label).clicked() {
                                    toggle = Some(index);
                                }
                            }
                            let value = document.display_line(index);
                            // Copy always retains the full document, including folded or clipped lines.
                            let display = if value.len() > 16_384 {
                                let mut end = 16_384;
                                while !value.is_char_boundary(end) {
                                    end -= 1;
                                }
                                format!(
                                    "{} … [line preview clipped; copy for full content]",
                                    &value[..end]
                                )
                            } else {
                                value
                            };
                            let origin = ui.next_widget_position();
                            let indent = display.bytes().take_while(|b| *b == b' ').count();
                            let char_width = ui
                                .painter()
                                .layout_no_wrap(
                                    " ".into(),
                                    FontId::monospace(RESPONSE_CODE_SIZE),
                                    TEXT,
                                )
                                .size()
                                .x;
                            for level in (0..indent).step_by(2) {
                                let x = origin.x + level as f32 * char_width;
                                ui.painter().vline(
                                    x,
                                    origin.y..=origin.y + RESPONSE_LINE_HEIGHT,
                                    Stroke::new(1.0_f32, BORDER),
                                );
                            }
                            ui.add(
                                egui::Label::new(code_job_sized(
                                    &display,
                                    document.is_json(),
                                    RESPONSE_CODE_SIZE,
                                    RESPONSE_LINE_HEIGHT,
                                ))
                                .extend()
                                .selectable(true),
                            );
                        });
                    }
                },
            );
    });
    if let Some(index) = toggle {
        document.toggle(index);
    }
}

#[derive(Clone, Default)]
struct WrappedCode {
    revision: u64,
    width: f32,
    galleys: Vec<std::sync::Arc<egui::Galley>>,
    offsets: Vec<f32>,
}

fn wrapped_code_view(ui: &mut egui::Ui, document: &mut crate::json::CodeDocument) {
    let mut toggle = None;
    ScrollArea::vertical()
        .id_salt("response_code_wrapped")
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .show_viewport(ui, |ui, viewport| {
            const GUTTER: f32 = 54.0;
            let width = (ui.available_width() - GUTTER).max(40.0);
            let id = ui.id().with("wrapped_layout");
            let mut cache = ui
                .ctx()
                .data_mut(|d| d.get_temp::<WrappedCode>(id))
                .unwrap_or_default();
            if cache.revision != document.revision
                || cache.width != width
                || cache.offsets.is_empty()
            {
                cache = WrappedCode {
                    revision: document.revision,
                    width,
                    offsets: vec![0.0],
                    galleys: Vec::with_capacity(document.visible.len()),
                };
                for index in &document.visible {
                    let value = document.display_line(*index);
                    let mut end = value.len().min(16_384);
                    while !value.is_char_boundary(end) {
                        end -= 1;
                    }
                    let display = if end < value.len() {
                        format!(
                            "{} … [line preview clipped; copy for full content]",
                            &value[..end]
                        )
                    } else {
                        value
                    };
                    let job = code_job_sized(
                        &display,
                        document.is_json(),
                        RESPONSE_CODE_SIZE,
                        RESPONSE_LINE_HEIGHT,
                    );
                    let galley = crate::editor::layout_wrapped_code(ui, job, width);
                    cache.offsets.push(
                        cache.offsets.last().unwrap() + galley.size().y.max(RESPONSE_LINE_HEIGHT),
                    );
                    cache.galleys.push(galley);
                }
            }
            let origin = ui.next_widget_position();
            let height = *cache.offsets.last().unwrap_or(&0.0);
            ui.allocate_space(Vec2::new(width + GUTTER, height));
            let first = cache
                .offsets
                .partition_point(|y| *y <= viewport.top())
                .saturating_sub(1);
            let last = cache
                .offsets
                .partition_point(|y| *y < viewport.bottom())
                .min(document.visible.len());
            for row in first..last {
                let index = document.visible[row];
                let top = origin.y + cache.offsets[row];
                let row_height = cache.offsets[row + 1] - cache.offsets[row];
                ui.painter().text(
                    egui::pos2(origin.x + 32.0, top + RESPONSE_LINE_HEIGHT / 2.0),
                    Align2::RIGHT_CENTER,
                    (index + 1).to_string(),
                    FontId::monospace(10.0),
                    DIM,
                );
                let rect = egui::Rect::from_min_size(
                    egui::pos2(origin.x + 36.0, top),
                    Vec2::new(14.0, RESPONSE_LINE_HEIGHT),
                );
                if document.fold_end(index).is_some() {
                    let response = ui.interact(rect, id.with(index), Sense::click());
                    let collapsed = document.is_collapsed(index);
                    let label = if collapsed {
                        "Expand JSON section"
                    } else {
                        "Collapse JSON section"
                    };
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
                    });
                    draw_icon(
                        ui.painter(),
                        rect.shrink(2.0),
                        if collapsed {
                            Icon::Plus
                        } else {
                            Icon::ChevronDown
                        },
                        DIM,
                    );
                    if response.on_hover_text(label).clicked() {
                        toggle = Some(index);
                    }
                }
                let rect = egui::Rect::from_min_size(
                    egui::pos2(origin.x + GUTTER, top),
                    Vec2::new(width, row_height),
                );
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("wrapped_line", index))
                        .max_rect(rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                if document.is_json() {
                    crate::editor::paint_indent_guides(
                        ui,
                        &cache.galleys[row],
                        rect.min,
                        ui.clip_rect().intersect(rect),
                    );
                }
                row_ui.add(egui::Label::new(cache.galleys[row].clone()).selectable(true));
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, cache));
        });
    if let Some(index) = toggle {
        document.toggle(index);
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
#[path = "ui_tests.rs"]
mod ui_tests;
