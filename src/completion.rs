use crate::{model::Workspace, theme::*};
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
    widgets::text_edit::{TextEditOutput, TextEditState},
};
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub name: String,
    pub scope: String,
    pub value: String,
}

pub fn variables(workspace: &Workspace, collection: Option<u64>) -> Vec<Variable> {
    variables_from_rows(
        &workspace.variables,
        collection
            .and_then(|id| workspace.collections.iter().find(|c| c.id == id))
            .map(|c| (c.name.as_str(), c.variables.as_slice())),
    )
}

pub fn variables_from_rows(
    global: &[crate::model::Pair],
    collection: Option<(&str, &[crate::model::Pair])>,
) -> Vec<Variable> {
    let mut values = BTreeMap::new();
    let mut add = |rows: &[crate::model::Pair], scope: &str| {
        for row in rows
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
        {
            let name = row.key.trim().to_owned();
            values.insert(
                name.clone(),
                Variable {
                    name,
                    scope: scope.to_owned(),
                    value: row.value.clone(),
                },
            );
        }
    };
    add(global, "Workspace");
    if let Some((name, rows)) = collection {
        add(rows, name);
    }
    values.into_values().collect()
}

#[derive(Clone, Debug, PartialEq)]
struct Query {
    range: Range<usize>,
    prefix: String,
    caret: usize,
}

fn query(text: &str, caret: usize) -> Option<Query> {
    let byte = text
        .char_indices()
        .nth(caret)
        .map_or(text.len(), |(i, _)| i);
    let start = text[..byte].rfind("{{")?;
    let prefix = &text[start + 2..byte];
    let name_char = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
    if !prefix.trim().chars().all(name_char) {
        return None;
    }
    let mut end = byte;
    for ch in text[byte..]
        .chars()
        .take_while(|c| name_char(*c) || c.is_ascii_whitespace())
    {
        end += ch.len_utf8();
    }
    if text[end..].starts_with("}}") {
        end += 2;
    } else if text[end..].starts_with('}') {
        end += 1;
    }
    Some(Query {
        range: start..end,
        prefix: prefix.trim().to_ascii_lowercase(),
        caret,
    })
}

#[derive(Clone, Default)]
struct Session {
    query: Option<Query>,
    matches: Vec<Variable>,
    selected: usize,
    open: bool,
    dismissed: bool,
    rect: Option<egui::Rect>,
    scroll_to_selection: bool,
}

fn insert(text: &mut String, query: &Query, name: &str) -> usize {
    let start = text[..query.range.start].chars().count();
    let value = format!("{{{{{name}}}}}");
    text.replace_range(query.range.clone(), &value);
    start + value.chars().count()
}

/// Consume completion keys before TextEdit can move the cursor, insert a newline, or tab away.
pub fn before(ui: &egui::Ui, id: egui::Id, text: &mut String) -> bool {
    let key = id.with("completion");
    let mut session = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Session>(key))
        .unwrap_or_default();
    if !session.open || !ui.memory(|m| m.has_focus(id)) {
        return false;
    }
    let mut accept = false;
    ui.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
            session.open = false;
            session.dismissed = true;
        } else if !session.matches.is_empty() {
            let count = session.matches.len();
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                session.selected = (session.selected + 1) % count;
                session.scroll_to_selection = true;
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                session.selected = (session.selected + count - 1) % count;
                session.scroll_to_selection = true;
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
            {
                accept = true;
                session.open = false;
            }
        }
    });
    let mut changed = false;
    if accept && let Some(query) = &session.query {
        let caret = insert(text, query, &session.matches[session.selected].name);
        if let Some(mut state) = TextEditState::load(ui.ctx(), id) {
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
            state.store(ui.ctx(), id);
        }
        changed = true;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, session));
    changed
}

pub fn after(
    ui: &egui::Ui,
    text: &mut String,
    output: &mut TextEditOutput,
    variables: &[Variable],
) {
    after_with_caret_height(ui, text, output, variables, None);
}

pub fn after_with_caret_height(
    ui: &egui::Ui,
    text: &mut String,
    output: &mut TextEditOutput,
    variables: &[Variable],
    caret_height: Option<f32>,
) {
    let id = output.response.id;
    let key = id.with("completion");
    let mut session = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Session>(key))
        .unwrap_or_default();
    let pointer_in_popup = session.rect.is_some_and(|rect| {
        ui.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
    });
    let focused = output.response.has_focus();
    let current = if !focused && session.open && pointer_in_popup {
        session.query.clone()
    } else {
        output
            .cursor_range
            .filter(|range| range.is_empty())
            .and_then(|range| query(text, range.primary.index))
    };
    if current != session.query {
        session.selected = 0;
        session.dismissed = false;
    }
    session.query = current;
    session.open = (focused || (session.open && pointer_in_popup))
        && session.query.is_some()
        && !session.dismissed;
    session.matches = if let Some(query) = &session.query {
        variables
            .iter()
            .filter(|v| v.name.to_ascii_lowercase().contains(&query.prefix))
            .cloned()
            .collect()
    } else {
        vec![]
    };
    session.selected = session
        .selected
        .min(session.matches.len().saturating_sub(1));
    if session.open {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    tab: !session.matches.is_empty(),
                    escape: true,
                    vertical_arrows: true,
                    horizontal_arrows: true,
                },
            )
        });
        let cursor = output
            .cursor_range
            .map(|range| range.primary)
            .unwrap_or_else(|| CCursor::new(session.query.as_ref().unwrap().caret));
        let caret = output
            .galley
            .pos_from_cursor(cursor)
            .translate(output.galley_pos.to_vec2());
        let position = egui::pos2(
            caret
                .left()
                .clamp(output.response.rect.left(), output.response.rect.right()),
            caret.bottom().min(output.response.rect.bottom()) + 5.0,
        );
        let mut open = true;
        let mut picked = None;
        let popup = egui::Popup::from_response(&output.response)
            .id(key.with("popup"))
            .at_position(position)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(320.0_f32.min(ui.ctx().content_rect().width() - 32.0))
            .frame(
                egui::Frame::popup(ui.style())
                    .fill(SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .inner_margin(8)
                    .corner_radius(8),
            )
            .show(|ui| {
                ui.set_width(320.0_f32.min(ui.ctx().content_rect().width() - 48.0));
                ui.label(crate::theme::text("VARIABLES", FONT_MICRO, DIM));
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        if session.matches.is_empty() {
                            ui.label(crate::theme::text(
                                "No matching variables",
                                FONT_BODY,
                                MUTED,
                            ));
                        }
                        for (index, variable) in session.matches.iter().enumerate() {
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 30.0),
                                egui::Sense::click(),
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    ui.is_enabled(),
                                    format!("{{{{{}}}}}, {}", variable.name, variable.scope),
                                )
                            });
                            let hover = motion(ui, &response, "hover", response.hovered());
                            let selected =
                                motion(ui, &response, "selected", index == session.selected);
                            ui.painter().rect_filled(
                                rect,
                                5,
                                egui::Color32::TRANSPARENT
                                    .lerp_to_gamma(HOVER, hover)
                                    .lerp_to_gamma(ACCENT_BG, selected),
                            );
                            ui.painter()
                                .with_clip_rect(egui::Rect::from_min_max(
                                    rect.min,
                                    egui::pos2(rect.right() - 90.0, rect.bottom()),
                                ))
                                .text(
                                    rect.left_center() + egui::vec2(8.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{{{{{}}}}}", variable.name),
                                    egui::FontId::monospace(RESPONSE_CODE_SIZE),
                                    TEXT,
                                );
                            ui.painter()
                                .with_clip_rect(egui::Rect::from_min_max(
                                    egui::pos2(rect.right() - 86.0, rect.top()),
                                    rect.max,
                                ))
                                .text(
                                    rect.right_center() - egui::vec2(8.0, 0.0),
                                    egui::Align2::RIGHT_CENTER,
                                    &variable.scope,
                                    egui::FontId::proportional(FONT_MICRO),
                                    DIM,
                                );
                            response
                                .clone()
                                .on_hover_text(format!("Scope: {}", variable.scope));
                            if index == session.selected && session.scroll_to_selection {
                                response.scroll_to_me(Some(egui::Align::Center));
                            }
                            if response.clicked() {
                                picked = Some(index);
                            }
                        }
                    });
                ui.separator();
                ui.label(crate::theme::text(
                    "Arrows: navigate    Enter / Tab: insert    Esc: close",
                    FONT_MICRO,
                    DIM,
                ));
            });
        session.scroll_to_selection = false;
        session.rect = popup.map(|p| p.response.rect);
        session.open = open;
        if let Some(index) = picked {
            let caret = insert(
                text,
                session.query.as_ref().unwrap(),
                &session.matches[index].name,
            );
            output
                .state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
            output.state.clone().store(ui.ctx(), id);
            output.response.request_focus();
            output.response.mark_changed();
            session.open = false;
            ui.ctx().request_repaint();
        }
        if !open {
            session.dismissed = true;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, session));
    crate::variable_view::annotate(ui, text, output, variables);
    let size = output
        .galley
        .job
        .sections
        .first()
        .map_or(12.0, |s| s.format.font_id.size);
    if let Some(height) = caret_height {
        crate::editor::paint_caret_height(ui, output, height);
    } else {
        crate::editor::paint_caret(ui, output, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Pair;
    #[test]
    fn suggestions_respect_scope_overrides_and_disabled_variables() {
        let mut workspace = Workspace {
            variables: vec![Pair::new("host", "global"), Pair::new("token", "secret")],
            ..Default::default()
        };
        workspace.variables[1].enabled = false;
        let id = workspace.save_collection(None, "Payments").unwrap();
        workspace.collections[0].variables =
            vec![Pair::new("host", "local"), Pair::new("limit", "20")];
        let result = variables(&workspace, Some(id));
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].scope, "Payments");
        assert_eq!(variables(&workspace, None).len(), 1);
    }
    #[test]
    fn inserting_at_unicode_cursor_replaces_partial_token_without_extra_braces() {
        let mut value = "🌿/{{ho}}/path".to_owned();
        let query = query(&value, 6).unwrap();
        let caret = insert(&mut value, &query, "host");
        assert_eq!(value, "🌿/{{host}}/path");
        assert_eq!(caret, 10);
        assert!(super::query("{{host}}", 8).is_none());
        assert!(super::query("{{invalid name", 14).is_none());
    }
}
