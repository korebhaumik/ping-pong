//! Highlight references without modifying text layout, cursor positions, or masked text.
use crate::{completion::Variable, theme::*};
use eframe::egui::{self, widgets::text_edit::TextEditOutput};
use std::{collections::HashMap, ops::Range};

fn references(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut references = Vec::new();
    let mut offset = 0;
    while let Some(start) = text[offset..].find("{{") {
        let start = offset + start;
        let Some(end) = text[start + 2..].find("}}") else {
            break;
        };
        let end = start + 2 + end + 2;
        references.push((start..end, text[start + 2..end - 2].trim()));
        offset = end;
    }
    references
}
pub fn annotate(ui: &egui::Ui, text: &str, output: &TextEditOutput, variables: &[Variable]) {
    let references = references(text);
    if references.is_empty() {
        return;
    }
    let painter = ui
        .painter()
        .with_clip_rect(output.text_clip_rect.intersect(ui.clip_rect()));
    let names: HashMap<_, _> = variables
        .iter()
        .map(|value| (value.name.as_str(), value))
        .collect();
    let mut previous_byte = 0;
    let mut previous_char = 0;
    let mut row_start = 0;
    let mut first_row = 0;
    for (range, name) in references {
        // References are ordered: walk source and visual rows once, rather than
        // rescanning the whole document for every reference in a large body.
        let first = previous_char + text[previous_byte..range.start].chars().count();
        let end = first + text[range.clone()].chars().count();
        previous_byte = range.end;
        previous_char = end;
        while let Some(row) = output.galley.rows.get(first_row) {
            let count = row.glyphs.len() + usize::from(row.ends_with_newline);
            if row_start + count > first {
                break;
            }
            row_start += count;
            first_row += 1;
        }
        let variable = names.get(name).copied();
        let color = if variable.is_some() { AMBER } else { RED };
        let mut offset = row_start;
        for (row_index, row) in output.galley.rows.iter().enumerate().skip(first_row) {
            if offset >= end {
                break;
            }
            let count = row.glyphs.len();
            let a = first.max(offset);
            let b = end.min(offset + count);
            if a < b {
                let left = row.x_offset(a - offset) + row.pos.x + output.galley_pos.x;
                let right = row.x_offset(b - offset) + row.pos.x + output.galley_pos.x;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(left, output.galley_pos.y + row.pos.y),
                    egui::pos2(right, output.galley_pos.y + row.pos.y + row.size.y),
                )
                .intersect(output.text_clip_rect)
                .intersect(ui.clip_rect());
                if rect.is_positive() {
                    painter.rect_filled(rect, 2, color.gamma_multiply(0.08));
                    painter.hline(
                        rect.x_range(),
                        rect.bottom() - 1.0,
                        egui::Stroke::new(1.0_f32, color),
                    );
                    ui.interact(
                        rect,
                        output
                            .response
                            .id
                            .with(("variable_reference", first, row_index)),
                        egui::Sense::hover(),
                    )
                    .on_hover_ui(|ui| {
                        ui.set_max_width(360.0);
                        ui.label(mono(format!("{{{{{name}}}}}"), FONT_BODY, color));
                        if let Some(variable) = variable {
                            ui.label(crate::theme::text(&variable.scope, FONT_SMALL, DIM));
                            let values: HashMap<_, _> = variables
                                .iter()
                                .map(|v| (v.name.clone(), v.value.clone()))
                                .collect();
                            match crate::template::render(&format!("{{{{{name}}}}}"), &values) {
                                Ok(value) => {
                                    let mut preview = value.chars().take(512).collect::<String>();
                                    if value.chars().count() > 512 {
                                        preview.push('…');
                                    }
                                    ui.label(mono(
                                        if preview.is_empty() {
                                            "(empty)"
                                        } else {
                                            &preview
                                        },
                                        FONT_BODY,
                                        TEXT,
                                    ));
                                }
                                Err(error) => {
                                    ui.label(crate::theme::text(error, FONT_SMALL, RED));
                                }
                            }
                        } else {
                            ui.label(crate::theme::text(
                                "Not defined in this collection or workspace.",
                                FONT_SMALL,
                                RED,
                            ));
                        }
                    });
                }
            }
            offset += count + usize::from(row.ends_with_newline);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn references_preserve_utf8_and_include_nested_json_strings() {
        let input = "🏓 {{ host }} / {\"token\":\"{{token}}\"}";
        let refs = references(input);
        assert_eq!(
            refs.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
            vec!["host", "token"]
        );
        assert_eq!(&input[refs[0].0.clone()], "{{ host }}");
    }
}
