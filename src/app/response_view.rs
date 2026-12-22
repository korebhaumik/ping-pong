//! Response states and virtualized code views. Cache owns laid-out logical lines.
use super::{PingPong, ResponseTab, centered_state, status_color};
use crate::{model, theme::*};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, ScrollArea, Sense, Stroke, Vec2,
};
use std::time::{Duration, Instant};

impl PingPong {
    pub(super) fn response_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.response_code
            .update(&self.response_text, self.response_json);
        let summary = self.response.as_ref().map(|r| {
            (
                r.status,
                r.reason.as_str(),
                r.elapsed_ms,
                r.size,
                r.headers.len(),
            )
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if self.response_collapsed {
                ui.label(text("Response", FONT_CONTROL, TEXT));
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
                    ui.label(mono(model::format_size(*size), FONT_SMALL, MUTED));
                    ui.label(text("·", FONT_BODY, DIM));
                    ui.label(mono(format!("{elapsed} ms"), FONT_SMALL, MUTED));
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
                        FONT_MICRO,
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
                        FONT_SMALL,
                        MUTED,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(ui, Icon::Copy, "Copy response body").clicked() {
                            ctx.copy_text(self.response_text.clone());
                            self.toast = Some(("Response copied".into(), Instant::now()));
                        }
                        ui.toggle_value(&mut self.wrap_response, text("Wrap", FONT_SMALL, MUTED));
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
                                    FONT_SMALL,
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
                                    text(
                                        "Pretty",
                                        FONT_SMALL,
                                        if self.pretty { ACCENT } else { DIM },
                                    ),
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
                    FONT_SMALL,
                    AMBER,
                ));
            }
            if response.binary {
                ui.label(text("Binary response", FONT_SMALL, AMBER));
            }
            if self.response_tab == ResponseTab::Body
                && let Some(error) = &self.response_json_error
            {
                ui.label(text(format!("Invalid JSON · {error}"), FONT_SMALL, RED));
            }
            if response.redirected {
                ui.label(text(
                    format!("Redirected to {}", response.final_url),
                    FONT_SMALL,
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
                        ui.label(text("The server returned an empty body.", FONT_BODY, MUTED));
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
                                        egui::Label::new(mono(value, RESPONSE_CODE_SIZE, color))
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
                    FONT_BODY,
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
                            egui::Label::new(text(error, FONT_BODY, MUTED))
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
                        ui.label(text("Send a request to see it here.", FONT_SMALL, MUTED));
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
                            ui.label(heading("Ready for a response", if compact { 18.0 } else { FONT_TITLE }));
                            ui.add(egui::Label::new(text("Send your request to see the status, headers, and body here.", FONT_BODY, MUTED)).wrap());
                            if !compact {
                                ui.horizontal(|ui| {
                                    let shortcut_width = 145.0;
                                    ui.add_space(((ui.available_width() - shortcut_width) / 2.0).max(0.0));
                                    for key in [if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" }, "Enter"] {
                                        Frame::new().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(4).inner_margin(Margin::symmetric(6, 3))
                                            .show(ui, |ui| { ui.label(mono(key, FONT_MICRO, MUTED)); });
                                    }
                                    ui.label(text("to send", FONT_SMALL, DIM));
                                });
                            }
                        });
                    });
                },
            );
        }
    }
}

pub(super) fn code_view(ui: &mut egui::Ui, document: &mut crate::json::CodeDocument, wrap: bool) {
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
                            let display = document.preview_line(index);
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
    pixels_per_point: f32,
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
            let pixels_per_point = ui.pixels_per_point();
            let id = ui.id().with("wrapped_layout");
            let mut cache = ui
                .ctx()
                .data_mut(|d| d.remove_temp::<WrappedCode>(id))
                .unwrap_or_default();
            if cache.revision != document.revision
                || cache.width != width
                || cache.pixels_per_point != pixels_per_point
                || cache.offsets.is_empty()
            {
                cache = WrappedCode {
                    revision: document.revision,
                    width,
                    pixels_per_point,
                    offsets: vec![0.0],
                    galleys: Vec::with_capacity(document.visible.len()),
                };
                for index in &document.visible {
                    let display = document.preview_line(*index);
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
