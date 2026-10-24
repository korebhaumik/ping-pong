//! Code layout, indentation guides, and carets independent of editor padding.
use eframe::egui::{self, widgets::text_edit::TextEditOutput};
use std::sync::Arc;

/// Soft-wrap logical lines without adding characters to the document. Each first
/// row uses the full width; continuations keep the source indent plus two spaces.
/// Keeping this in the galley also keeps cursor movement and selection in sync.
pub fn layout_wrapped_code(
    ui: &egui::Ui,
    mut job: egui::text::LayoutJob,
    width: f32,
) -> Arc<egui::Galley> {
    job.wrap.max_width = width;
    job.wrap.break_anywhere = false;
    let font = job.sections.first().map_or_else(
        || egui::FontId::monospace(crate::theme::BODY_CODE_SIZE),
        |section| section.format.font_id.clone(),
    );
    let space = ui.fonts_mut(|fonts| fonts.glyph_width(&font, ' '));
    let mut start = 0;
    let mut lines = Vec::new();
    for line in job.text.split('\n') {
        let line_job = slice_job(&job, start..start + line.len());
        start += line.len() + 1;
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(line_job.clone()));
        if galley.rows.len() <= 1 {
            lines.push(galley);
            continue;
        }
        let first_count = galley.rows[0].glyphs.len();
        let split = line
            .char_indices()
            .nth(first_count)
            .map_or(line.len(), |(i, _)| i);
        if split == 0 || split == line.len() {
            lines.push(galley);
            continue;
        }
        let indent = ((indent_columns(line) + 2) as f32 * space).min(width * 0.4);
        let first = ui.fonts_mut(|fonts| fonts.layout_job(slice_job(&line_job, 0..split)));
        let mut rest_job = slice_job(&line_job, split..line.len());
        rest_job.wrap.max_width = (width - indent).max(1.0);
        let mut rest = (*ui.fonts_mut(|fonts| fonts.layout_job(rest_job))).clone();
        for placed in &mut rest.rows {
            // TextEdit's cursor coordinates use glyph offsets directly, so the
            // visual indent must live in the row rather than PlacedRow::pos.
            let row = Arc::make_mut(&mut placed.row);
            for glyph in &mut row.glyphs {
                glyph.pos.x += indent;
            }
            for vertex in &mut row.visuals.mesh.vertices {
                vertex.pos.x += indent;
            }
            row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(egui::vec2(indent, 0.0));
            row.size.x += indent;
        }
        let mut combined = egui::Galley::concat(
            Arc::new(line_job),
            &[first.clone(), Arc::new(rest)],
            ui.pixels_per_point(),
        );
        // concat normally joins paragraphs; these two pieces are one source line.
        Arc::make_mut(&mut combined.rows[first.rows.len() - 1].row).ends_with_newline = false;
        lines.push(Arc::new(combined));
    }
    Arc::new(egui::Galley::concat(
        Arc::new(job),
        &lines,
        ui.pixels_per_point(),
    ))
}

fn slice_job(job: &egui::text::LayoutJob, range: std::ops::Range<usize>) -> egui::text::LayoutJob {
    let mut sliced = egui::text::LayoutJob {
        text: job.text[range.clone()].to_owned(),
        wrap: job.wrap.clone(),
        first_row_min_height: job.first_row_min_height,
        break_on_newline: job.break_on_newline,
        halign: job.halign,
        justify: job.justify,
        round_output_to_gui: job.round_output_to_gui,
        sections: Vec::new(),
    };
    let first = job
        .sections
        .partition_point(|section| section.byte_range.end <= range.start);
    sliced.sections = job.sections[first..]
        .iter()
        .take_while(|section| section.byte_range.start < range.end)
        .filter_map(|section| {
            let start = section.byte_range.start.max(range.start);
            let end = section.byte_range.end.min(range.end);
            (start < end).then(|| {
                let mut section = section.clone();
                section.byte_range = start - range.start..end - range.start;
                section
            })
        })
        .collect();
    if sliced.sections.is_empty() {
        let mut section = job
            .sections
            .get(first)
            .or_else(|| job.sections.first())
            .cloned()
            .unwrap_or_else(|| egui::text::LayoutSection {
                leading_space: 0.0,
                byte_range: 0..0,
                format: egui::TextFormat {
                    font_id: egui::FontId::monospace(crate::theme::BODY_CODE_SIZE),
                    line_height: Some(crate::theme::BODY_LINE_HEIGHT),
                    ..Default::default()
                },
            });
        section.byte_range = 0..0;
        sliced.sections.push(section);
    }
    sliced
}

fn indent_columns(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

pub fn paint_indent_guides(
    ui: &egui::Ui,
    galley: &egui::Galley,
    origin: egui::Pos2,
    clip: egui::Rect,
) {
    let Some(section) = galley.job.sections.first() else {
        return;
    };
    let space = ui.fonts_mut(|fonts| fonts.glyph_width(&section.format.font_id, ' '));
    let mut lines = galley.text().split('\n');
    let mut indent = indent_columns(lines.next().unwrap_or_default());
    let painter = ui.painter().with_clip_rect(clip);
    let first_column = (((clip.left() - origin.x).max(0.0) / space) as usize / 2) * 2;
    let last_column = ((clip.right() - origin.x).max(0.0) / space).ceil() as usize;
    for row in &galley.rows {
        let top = origin.y + row.pos.y;
        let bottom = top + row.size.y;
        if top <= clip.bottom() && bottom >= clip.top() {
            for column in (first_column..indent.min(last_column)).step_by(2) {
                painter.vline(
                    origin.x + column as f32 * space,
                    top..=bottom,
                    egui::Stroke::new(1.0_f32, crate::theme::BORDER),
                );
            }
        }
        if row.ends_with_newline {
            indent = indent_columns(lines.next().unwrap_or_default());
        }
    }
}

#[derive(Clone)]
struct CaretState {
    cursor: usize,
    interacted_at: f64,
}

pub fn paint_caret(ui: &egui::Ui, output: &TextEditOutput, font_size: f32) {
    paint_caret_height(ui, output, font_size * 1.05);
}

pub fn paint_caret_height(ui: &egui::Ui, output: &TextEditOutput, height: f32) {
    if !output.response.has_focus() || !ui.is_enabled() || !ui.input(|i| i.focused) {
        return;
    }
    let Some(cursor) = output.cursor_range.map(|range| range.primary) else {
        return;
    };
    let now = ui.input(|input| input.time);
    let id = output.response.id.with("caret_blink");
    let previous = ui.ctx().data_mut(|data| data.get_temp::<CaretState>(id));
    let interacted = output.response.changed() || ui.input(|input| input.pointer.any_pressed());
    let state = match previous {
        Some(state) if state.cursor == cursor.index && !interacted => state,
        _ => CaretState {
            cursor: cursor.index,
            interacted_at: now,
        },
    };
    let phase = (now - state.interacted_at).rem_euclid(1.0);
    if phase < 0.55 {
        let rect = output
            .galley
            .pos_from_cursor(cursor)
            .translate(output.galley_pos.to_vec2());
        let center = rect.center();
        ui.painter()
            .with_clip_rect(output.text_clip_rect)
            .line_segment(
                [
                    egui::pos2(center.x, center.y - height / 2.0),
                    egui::pos2(center.x, center.y + height / 2.0),
                ],
                egui::Stroke::new(1.0_f32, crate::theme::TEXT),
            );
    }
    ui.ctx().request_repaint_after_secs(if phase < 0.55 {
        (0.55 - phase) as f32
    } else {
        (1.0 - phase) as f32
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, state));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indentation_guides_only_paint_visible_rows_and_columns() {
        let ctx = egui::Context::default();
        crate::theme::setup(&ctx);
        let source = format!("{}1\n{}", " ".repeat(2000), "  2\n".repeat(500));
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let galley =
                    ui.fonts_mut(|fonts| fonts.layout_job(crate::theme::code_job(&source, true)));
                let origin = egui::pos2(8.0, 8.0);
                let clip = egui::Rect::from_min_size(origin, egui::vec2(160.0, 41.0));
                paint_indent_guides(ui, &galley, origin, clip);
            });
        });
        let guides = output.shapes.iter().filter(|shape| matches!(shape.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == crate::theme::BORDER)).count();
        assert!(
            guides > 0 && guides < 24,
            "Only a viewport's worth of guides should be submitted, got {guides}"
        );
    }

    #[test]
    fn hanging_wrap_preserves_text_colors_and_cursor_positions() {
        let ctx = egui::Context::default();
        crate::theme::setup(&ctx);
        let source = format!(
            "{{\n\n    \"description\": \"{}\",\n    \"url\": \"https://example.com/{}\"\n}}\n",
            "café 🏓 JSON content ".repeat(12),
            "long-segment/".repeat(15)
        );
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for (font_size, line_height) in [(12.0, 21.0), (11.5, 19.0)] {
                    let job = crate::theme::code_job_sized(&source, true, font_size, line_height);
                    let galley = layout_wrapped_code(ui, job, 320.0);
                    assert_eq!(galley.text(), source);
                    assert_eq!(
                        galley
                            .rows
                            .iter()
                            .filter(|row| row.ends_with_newline)
                            .count(),
                        source.matches('\n').count()
                    );
                    let mut reconstructed = String::new();
                    let mut first = true;
                    let space = ui.fonts_mut(|fonts| {
                        fonts.glyph_width(&egui::FontId::monospace(font_size), ' ')
                    });
                    for row in &galley.rows {
                        if !first {
                            assert!((row.glyphs[0].pos.x - 6.0 * space).abs() < 1.1);
                        }
                        assert!(row.pos.x + row.size.x <= 321.0);
                        reconstructed.extend(row.glyphs.iter().map(|glyph| glyph.chr));
                        if row.ends_with_newline {
                            reconstructed.push('\n');
                        }
                        first = row.ends_with_newline;
                    }
                    assert_eq!(reconstructed, source);
                    // Every character keeps its logical offset after the visual indent.
                    for index in 0..=source.chars().count() {
                        let cursor = egui::text::CCursor::new(index);
                        let position = galley.pos_from_cursor(cursor).center();
                        assert_eq!(
                            galley.cursor_from_pos(position.to_vec2()).index,
                            index,
                            "cursor {index} at {position:?}"
                        );
                    }
                    let continuation = galley
                        .rows
                        .iter()
                        .find(|row| row.glyphs.first().is_some_and(|glyph| glyph.pos.x > 40.0))
                        .unwrap();
                    assert!(
                        continuation
                            .visuals
                            .mesh
                            .vertices
                            .iter()
                            .any(|vertex| vertex.color == crate::theme::ACCENT)
                    );
                }
            });
        });
    }

    #[test]
    fn caret_height_follows_font_instead_of_editor_line_spacing() {
        let ctx = egui::Context::default();
        crate::theme::setup(&ctx);
        let mut text = "hello".to_owned();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let id = ui.make_persistent_id("caret_test");
                    ui.memory_mut(|memory| memory.request_focus(id));
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _width: f32| {
                        ui.fonts_mut(|fonts| {
                            fonts.layout_job(crate::theme::code_job_sized(
                                text.as_str(),
                                false,
                                12.0,
                                32.0,
                            ))
                        })
                    };
                    let output = egui::TextEdit::multiline(&mut text)
                        .id(id)
                        .font(egui::FontId::monospace(12.0))
                        .layouter(&mut layouter)
                        .show(ui);
                    paint_caret(ui, &output, 12.0);
                });
            },
        );
        let lengths: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.width == 1.0 && stroke.color == crate::theme::TEXT =>
                {
                    Some((points[1].y - points[0].y).abs())
                }
                _ => None,
            })
            .collect();
        assert!(!lengths.is_empty());
        assert!(lengths.iter().all(|height| *height <= 13.0));
    }
}
