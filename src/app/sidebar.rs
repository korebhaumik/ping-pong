//! Saved requests, collections, history, and drag-and-drop navigation.
use super::{
    Action, Dialog, DraggedRequest, PingPong, SidebarTab, relative_time, shortcut, shorten,
    status_color,
};
use crate::{
    model::{self, Request},
    theme::*,
};
use eframe::egui::{
    self, Color32, FontId, Frame, Margin, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};

impl PingPong {
    pub(super) fn sidebar(&mut self, ctx: &egui::Context) {
        let mut next_action = None;
        let mut next_dialog = None;
        let mut variable_scope = None;
        let mut copy_request = None;
        let mut preview_request = None;
        sidebar_panel(ctx, !self.sidebar_collapsed, |ui| {
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                let tab = usize::from(self.sidebar_tab == SidebarTab::History);
                match segmented(ui, "sidebar_tabs", &["Collections", "History"], tab, true) {
                    Some(0) => self.sidebar_tab = SidebarTab::Requests,
                    Some(_) => self.sidebar_tab = SidebarTab::History,
                    None => {}
                }
                ui.add_space(4.0);
                Frame::new()
                    .fill(BG)
                    .corner_radius(8)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            draw_icon(ui.painter(), rect, Icon::Search, DIM);
                            let output = TextEdit::singleline(&mut self.search)
                                .hint_text(text("Find a request", FONT_BODY, DIM))
                                .frame(false)
                                .desired_width(ui.available_width())
                                .font(FontId::proportional(FONT_BODY))
                                .show(ui);
                            crate::editor::paint_caret(ui, &output, FONT_BODY);
                        });
                    });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let requests = self.sidebar_tab == SidebarTab::Requests;
                    let clearable = !requests && !self.workspace.history.is_empty();
                    let tools = if requests {
                        64.0
                    } else if clearable {
                        32.0
                    } else {
                        0.0
                    };
                    let size = Vec2::new(ui.available_width() - tools, CONTROL_HEIGHT);
                    if button(ui, Some(Icon::Plus), "New request", Tone::Quiet, size)
                        .on_hover_text(shortcut("N"))
                        .clicked()
                    {
                        next_action = Some(Action::New(self.workspace.draft.collection_id));
                    }
                    if requests {
                        if icon_button(ui, Icon::NewFolder, "New collection").clicked() {
                            next_dialog = Some(Dialog::collection(None, ""));
                        }
                        if icon_button(ui, Icon::Import, "Import collection").clicked() {
                            next_dialog = Some(Dialog::Transfer(Box::new(
                                super::collection_io::Transfer::import(),
                            )));
                        }
                    } else if clearable && icon_button(ui, Icon::Trash, "Clear history").clicked() {
                        next_dialog = Some(Dialog::ClearHistory);
                    }
                });
                ui.add_space(6.0);
                let search = self.search.to_lowercase();
                ScrollArea::vertical()
                    .id_salt("request_list")
                    .max_height(ui.available_height().max(100.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.spacing_mut().indent = 20.0;
                        if egui::DragAndDrop::has_payload_of_type::<DraggedRequest>(ctx)
                            && let Some(pointer) = ctx.pointer_interact_pos()
                            && ui.clip_rect().contains(pointer)
                        {
                            let step = ui.input(|input| input.stable_dt.min(0.05)) * 260.0;
                            let delta = if pointer.y < ui.clip_rect().top() + 28.0 {
                                step
                            } else if pointer.y > ui.clip_rect().bottom() - 28.0 {
                                -step
                            } else {
                                0.0
                            };
                            if delta != 0.0 {
                                ui.scroll_with_delta(Vec2::new(0.0, delta));
                                ctx.request_repaint();
                            }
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
                                    && !egui::DragAndDrop::has_payload_of_type::<DraggedRequest>(
                                        ctx,
                                    )
                                {
                                    continue;
                                }
                                found = true;
                                let empty = requests.is_empty();
                                let count = requests.len();
                                let header = egui::CollapsingHeader::new(heading(
                                    shorten(name, 24),
                                    FONT_BODY,
                                ))
                                .icon(|ui, openness, response| {
                                    let icon = if openness > 0.5 {
                                        Icon::ChevronDown
                                    } else {
                                        Icon::ChevronRight
                                    };
                                    let area = egui::Rect::from_center_size(
                                        response.rect.center(),
                                        Vec2::splat(13.0),
                                    );
                                    draw_icon(ui.painter(), area, icon, DIM);
                                })
                                .id_salt(("collection", id))
                                .default_open(true)
                                .open(if search.is_empty() { None } else { Some(true) })
                                .show_unindented(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    if empty {
                                        ui.label(text(
                                            if egui::DragAndDrop::has_payload_of_type::<
                                                DraggedRequest,
                                            >(ctx)
                                            {
                                                "Drop request here"
                                            } else {
                                                "No requests yet"
                                            },
                                            FONT_SMALL,
                                            DIM,
                                        ));
                                    }
                                    for request in requests {
                                        let active = self.workspace.selected == Some(request.id);
                                        let response = ui
                                            .push_id(request.id, |ui| {
                                                request_row(ui, request, active, None)
                                            })
                                            .inner;
                                        response.dnd_set_drag_payload(DraggedRequest(request.id));
                                        if let Some(payload) =
                                            response.dnd_hover_payload::<DraggedRequest>()
                                            && payload.0 != request.id
                                        {
                                            let after = ui.input(|input| {
                                                input.pointer.interact_pos().is_some_and(|p| {
                                                    p.y >= response.rect.center().y
                                                })
                                            });
                                            let y = if after {
                                                response.rect.bottom() + 1.0
                                            } else {
                                                response.rect.top() - 1.0
                                            };
                                            ui.painter().hline(
                                                response.rect.x_range(),
                                                y,
                                                Stroke::new(2.0_f32, ACCENT),
                                            );
                                            ui.painter().circle_filled(
                                                egui::pos2(response.rect.left(), y),
                                                3.0,
                                                ACCENT,
                                            );
                                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                            if let Some(payload) =
                                                response.dnd_release_payload::<DraggedRequest>()
                                            {
                                                let placement = if after {
                                                    model::RequestPlacement::After(request.id)
                                                } else {
                                                    model::RequestPlacement::Before(request.id)
                                                };
                                                next_action =
                                                    Some(Action::Reorder(payload.0, id, placement));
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
                                                next_action = Some(Action::Duplicate(request.id));
                                                ui.close();
                                            }
                                            ui.separator();
                                            if ui
                                                .button(text("Delete request...", FONT_BODY, RED))
                                                .clicked()
                                            {
                                                next_dialog =
                                                    Some(Dialog::DeleteRequest(request.id));
                                                ui.close();
                                            }
                                        });
                                    }
                                });
                                ui.painter().text(
                                    egui::pos2(
                                        ui.max_rect().right() - 8.0,
                                        header.header_response.rect.center().y,
                                    ),
                                    egui::Align2::RIGHT_CENTER,
                                    count,
                                    FontId::proportional(FONT_SMALL),
                                    DIM,
                                );
                                if empty
                                    && let Some(body) = &header.body_response
                                    && body.dnd_hover_payload::<DraggedRequest>().is_some()
                                {
                                    ui.painter().rect_stroke(
                                        body.rect.expand(3.0),
                                        5,
                                        Stroke::new(1.0_f32, ACCENT),
                                        egui::StrokeKind::Inside,
                                    );
                                    if let Some(payload) =
                                        body.dnd_release_payload::<DraggedRequest>()
                                    {
                                        next_action = Some(Action::Reorder(
                                            payload.0,
                                            id,
                                            model::RequestPlacement::End,
                                        ));
                                    }
                                }
                                if header
                                    .header_response
                                    .dnd_hover_payload::<DraggedRequest>()
                                    .is_some()
                                {
                                    ui.painter().rect_stroke(
                                        header.header_response.rect.expand(2.0),
                                        5,
                                        Stroke::new(1.0_f32, ACCENT),
                                        egui::StrokeKind::Inside,
                                    );
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                    if let Some(payload) = header
                                        .header_response
                                        .dnd_release_payload::<DraggedRequest>()
                                    {
                                        next_action = Some(Action::Reorder(
                                            payload.0,
                                            id,
                                            model::RequestPlacement::End,
                                        ));
                                    }
                                }
                                header.header_response.context_menu(|ui| {
                                    if ui.button("Export collection…").clicked() {
                                        next_dialog = Some(Dialog::Transfer(Box::new(
                                            super::collection_io::Transfer::export(
                                                &self.workspace,
                                                id,
                                            ),
                                        )));
                                        ui.close();
                                    }
                                    if ui.button("New request").clicked() {
                                        next_action = Some(Action::New(id));
                                        ui.close();
                                    }
                                    if let Some(id) = id {
                                        if ui.button("Rename collection...").clicked() {
                                            next_dialog = Some(Dialog::collection(Some(id), name));
                                            ui.close();
                                        }
                                        if ui.button("Collection variables...").clicked() {
                                            variable_scope = Some(Some(id));
                                            ui.close();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(text("Delete collection...", FONT_BODY, RED))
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
                                let outcome = Outcome {
                                    status: entry.status,
                                    when: relative_time(entry.timestamp),
                                };
                                let row = request_row(ui, &entry.request, false, Some(&outcome));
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
                                    "No requests match your search."
                                } else {
                                    "Sent requests will appear here."
                                },
                                FONT_BODY,
                                MUTED,
                            ));
                        }
                    });
            });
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
                        .corner_radius(8)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(mono(
                                    &request.method,
                                    FONT_MICRO,
                                    method_color(&request.method),
                                ));
                                ui.label(text(shorten(&request.name, 24), FONT_BODY, TEXT));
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
}

fn sidebar_panel(ctx: &egui::Context, expanded: bool, add_contents: impl FnOnce(&mut egui::Ui)) {
    const WIDTH: f32 = 248.0;
    let expansion = ctx.animate_bool_with_easing(
        egui::Id::new("sidebar").with("animation"),
        expanded,
        egui::emath::easing::quadratic_in_out,
    );
    if expansion == 0.0 {
        return;
    }
    egui::SidePanel::left("sidebar")
        .exact_width(WIDTH * expansion)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(SIDE))
        .show(ctx, |ui| {
            // Keep contents at their expanded width, sliding behind the viewport's
            // clip rect. Child margins cannot hold the panel open and then snap
            // shut on the last animation frame.
            let viewport = ui.max_rect();
            let content_rect = egui::Rect::from_min_max(
                egui::pos2(viewport.right() - WIDTH, viewport.top()),
                viewport.max,
            );
            let mut content = ui.new_child(
                egui::UiBuilder::new()
                    // Preserve the content scope used by the original panel.
                    .id(ui.id())
                    .max_rect(
                        content_rect
                            - Margin {
                                left: 12,
                                right: 6,
                                top: 2,
                                bottom: 4,
                            },
                    )
                    .layout(*ui.layout()),
            );
            content.set_clip_rect(viewport);
            add_contents(&mut content);
        });
}

struct Outcome {
    status: Option<u16>,
    when: String,
}

fn request_row(
    ui: &mut egui::Ui,
    request: &Request,
    active: bool,
    outcome: Option<&Outcome>,
) -> egui::Response {
    const METHOD_WIDTH: f32 = 44.0;
    let (height, sense) = if outcome.is_some() {
        (48.0, Sense::click())
    } else {
        (32.0, Sense::click_and_drag())
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            active,
            &request.name,
        )
    });
    let selected = motion(ui, &response, "selected", active);
    let hover = motion(ui, &response, "hover", response.hovered());
    ui.painter().rect_filled(
        rect,
        7,
        Color32::TRANSPARENT
            .lerp_to_gamma(BG, hover)
            .lerp_to_gamma(SELECTED, selected),
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            7,
            Stroke::new(1.5_f32, ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    let left = rect.left() + 10.0;
    let first_line = rect.top() + 16.0;
    let method = match request.method.as_str() {
        "DELETE" => "DEL",
        "OPTIONS" => "OPT",
        method => method,
    };
    ui.painter().text(
        egui::pos2(left, first_line),
        egui::Align2::LEFT_CENTER,
        method,
        FontId::monospace(FONT_MICRO),
        method_color(&request.method),
    );
    let name_left = left + METHOD_WIDTH;
    truncated(
        ui,
        egui::pos2(name_left, first_line),
        &request.name,
        FontId::proportional(FONT_BODY),
        MUTED.lerp_to_gamma(TEXT, selected.max(hover)),
        rect.right() - 8.0 - name_left,
    );
    if let Some(outcome) = outcome {
        let second_line = first_line + 17.0;
        let (status, color) = outcome
            .status
            .map_or(("Failed".into(), RED), |s| (s.to_string(), status_color(s)));
        let status = ui.painter().text(
            egui::pos2(name_left, second_line),
            egui::Align2::LEFT_CENTER,
            status,
            FontId::proportional(FONT_SMALL),
            color,
        );
        ui.painter().text(
            egui::pos2(status.right() + 8.0, second_line),
            egui::Align2::LEFT_CENTER,
            &outcome.when,
            FontId::proportional(FONT_SMALL),
            DIM,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if request.url.is_empty() {
            "No URL yet"
        } else {
            &request.url
        })
}
