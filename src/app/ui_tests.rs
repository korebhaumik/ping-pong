//! Exercise real egui layout and pointer events without a desktop session.
use super::*;
use crate::model::{AuthKind, Pair};
use egui::{
    Event, PointerButton, Pos2, RawInput, Rect, TextureId,
    epaint::{ClippedPrimitive, Primitive},
};
use std::{collections::HashMap, path::Path};

struct Harness {
    app: PingPong,
    ctx: egui::Context,
    time: f64,
    textures: HashMap<TextureId, egui::ColorImage>,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::setup(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.0);
        Self {
            app: PingPong {
                workspace: Workspace::default(),
                client: Err("Offline layout test".into()),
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
                request_height: 340.0,
                response_collapsed: false,
                response_restore_height: 340.0,
                reveal_auth: false,
                sidebar_collapsed: false,
                response_code: crate::json::CodeDocument::default(),
                body_check: None,
                response_json_error: None,
                wrap_body: false,
                wrap_response: false,
                param_columns: [0.38, 0.76],
                header_columns: [0.38, 0.76],
            },
            ctx,
            time: 0.0,
            textures: HashMap::new(),
        }
    }

    fn frame(&mut self, size: Vec2, events: Vec<Event>) -> (SplitLayout, egui::FullOutput) {
        self.time += 0.05;
        let mut split = None;
        let output = self.ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ctx| {
                self.app.header(ctx);
                self.app.footer(ctx);
                self.app.sidebar(ctx);
                split = Some(self.app.workspace(ctx));
                self.app.dialogs(ctx);
            },
        );
        for (id, delta) in &output.textures_delta.set {
            let egui::ImageData::Color(image) = &delta.image;
            if let Some([x, y]) = delta.pos {
                let atlas = self.textures.get_mut(id).unwrap();
                for row in 0..image.height() {
                    let target = (y + row) * atlas.width() + x;
                    atlas.pixels[target..target + image.width()].copy_from_slice(
                        &image.pixels[row * image.width()..(row + 1) * image.width()],
                    );
                }
            } else {
                self.textures.insert(*id, (**image).clone());
            }
        }
        (split.unwrap(), output)
    }

    fn snapshot(&mut self, size: Vec2, name: &str) {
        let Some(directory) = std::env::var_os("PINGPONG_SNAPSHOTS") else {
            return;
        };
        if std::env::var("PINGPONG_SNAPSHOT_MATCH").is_ok_and(|filter| !name.contains(&filter)) {
            return;
        }
        self.frame(size, vec![]);
        let (_, output) = self.frame(size, vec![]);
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let image = rasterize(size, &primitives, &self.textures);
        std::fs::create_dir_all(&directory).unwrap();
        let file =
            std::fs::File::create(Path::new(&directory).join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, size.x as u32, size.y as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&image)
            .unwrap();
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn response_splitter_moves_both_ways_and_clamps_to_visible_panels() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.frame(size, vec![]);
    let (initial, _) = h.frame(size, vec![]);
    let grip = egui::pos2(initial.request.center().x, initial.request.bottom() + 6.0);
    h.frame(size, vec![Event::PointerMoved(grip), button(grip, true)]);
    let moved = grip + Vec2::new(0.0, 100.0);
    let (smaller, _) = h.frame(size, vec![Event::PointerMoved(moved)]);
    assert!((initial.response.height() - smaller.response.height() - 100.0).abs() < 1.0);
    let moved = grip - Vec2::new(0.0, 35.0);
    let (larger, _) = h.frame(size, vec![Event::PointerMoved(moved)]);
    assert!((larger.response.height() - initial.response.height() - 35.0).abs() < 1.0);
    let top = egui::pos2(grip.x, -500.0);
    let (limit, _) = h.frame(size, vec![Event::PointerMoved(top)]);
    assert!((limit.request.height() - REQUEST_TOOLBAR_HEIGHT).abs() < 1.0);
    h.frame(size, vec![button(top, false)]);
    h.app.request_height = 10_000.0;
    let (limit, _) = h.frame(size, vec![]);
    assert!((limit.response.height() - RESPONSE_BAR_HEIGHT).abs() < 1.0);
}

#[test]
fn sidebar_toggle_restores_width_without_changing_requests() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.frame(size, vec![]);
    let (expanded, _) = h.frame(size, vec![]);
    let requests = h.app.workspace.requests.clone();
    let toggle = egui::pos2(titlebar_inset(&h.ctx) + 14.0, HEADER_HEIGHT / 2.0);
    h.frame(
        size,
        vec![Event::PointerMoved(toggle), button(toggle, true)],
    );
    h.frame(size, vec![button(toggle, false)]);
    let (collapsed, _) = h.frame(size, vec![]);
    assert!(h.app.sidebar_collapsed);
    assert!(collapsed.request.width() > expanded.request.width() + 200.0);
    h.frame(size, vec![button(toggle, true)]);
    h.frame(size, vec![button(toggle, false)]);
    let (restored, _) = h.frame(size, vec![]);
    assert!(!h.app.sidebar_collapsed);
    assert_eq!(restored.request, expanded.request);
    assert_eq!(h.app.workspace.requests, requests);
}

fn sidebar_text_position(output: &egui::FullOutput, value: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if text.pos.x < 248.0 && text.galley.text().starts_with(value) =>
            {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing sidebar item: {value}"))
}

fn drag_sidebar_item(h: &mut Harness, size: Vec2, source: Pos2, target: Pos2) {
    h.frame(
        size,
        vec![Event::PointerMoved(source), button(source, true)],
    );
    h.frame(
        size,
        vec![Event::PointerMoved(source + Vec2::new(8.0, 0.0))],
    );
    h.frame(size, vec![Event::PointerMoved(target)]);
    h.frame(size, vec![button(target, false)]);
}

#[test]
fn sidebar_drag_reorders_requests_and_moves_them_between_collections() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    let collection = h.app.workspace.save_collection(None, "Payments").unwrap();
    h.app.workspace.draft.body = "unsaved edit".into();
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    let source = sidebar_text_position(&output, "Echo a request");
    // The upper half of a row drops before it.
    let target = sidebar_text_position(&output, "Get a post") - Vec2::new(0.0, 6.0);
    drag_sidebar_item(&mut h, size, source, target);
    assert_eq!(h.app.workspace.requests[0].id, 3);
    assert!(h.app.action.is_none());
    let (_, output) = h.frame(size, vec![]);
    let source = sidebar_text_position(&output, "Echo a request");
    let target = sidebar_text_position(&output, "Payments");
    drag_sidebar_item(&mut h, size, source, target);
    assert_eq!(
        h.app
            .workspace
            .requests
            .iter()
            .find(|r| r.id == 3)
            .unwrap()
            .collection_id,
        Some(collection)
    );
    let (_, output) = h.frame(size, vec![]);
    let source = sidebar_text_position(&output, "Echo a request");
    let target = sidebar_text_position(&output, "Unfiled");
    drag_sidebar_item(&mut h, size, source, target);
    assert_eq!(
        h.app
            .workspace
            .requests
            .iter()
            .find(|r| r.id == 3)
            .unwrap()
            .collection_id,
        None
    );
    assert_eq!(h.app.workspace.selected, Some(1));
    assert_eq!(h.app.workspace.draft.body, "unsaved edit");
}

#[test]
fn sidebar_accepts_drops_into_empty_collection_body_and_reveals_empty_unfiled() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    let collection = h.app.workspace.save_collection(None, "Payments").unwrap();
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    drag_sidebar_item(
        &mut h,
        size,
        sidebar_text_position(&output, "Echo a request"),
        sidebar_text_position(&output, "No requests yet"),
    );
    assert_eq!(
        h.app
            .workspace
            .requests
            .iter()
            .find(|r| r.id == 3)
            .unwrap()
            .collection_id,
        Some(collection)
    );
    h.app.workspace.move_request(1, Some(collection));
    h.app.workspace.move_request(2, Some(collection));
    let (_, output) = h.frame(size, vec![]);
    let source = sidebar_text_position(&output, "Echo a request");
    h.frame(
        size,
        vec![Event::PointerMoved(source), button(source, true)],
    );
    let (_, output) = h.frame(
        size,
        vec![Event::PointerMoved(source + Vec2::new(8.0, 0.0))],
    );
    let target = sidebar_text_position(&output, "Unfiled");
    h.frame(size, vec![Event::PointerMoved(target)]);
    h.frame(size, vec![button(target, false)]);
    assert_eq!(
        h.app
            .workspace
            .requests
            .iter()
            .find(|r| r.id == 3)
            .unwrap()
            .collection_id,
        None
    );
}

#[test]
fn sidebar_animation_reaches_the_requested_width_and_stops() {
    let mut h = Harness::new();
    h.ctx.style_mut(|style| style.animation_time = 0.14);
    let size = Vec2::new(1380.0, 900.0);
    h.frame(size, vec![]);
    let (expanded, _) = h.frame(size, vec![]);
    h.app.sidebar_collapsed = true;
    let mut widths = Vec::new();
    for _ in 0..8 {
        widths.push(h.frame(size, vec![]).0.request.width());
    }
    assert!(widths.windows(2).all(|pair| pair[1] >= pair[0]));
    assert!(*widths.last().unwrap() > expanded.request.width() + 200.0);
    assert_eq!(widths[6], widths[7]);
    h.app.sidebar_collapsed = false;
    for _ in 0..8 {
        h.frame(size, vec![]);
    }
    assert_eq!(h.frame(size, vec![]).0.request, expanded.request);
}

#[test]
fn sidebar_slides_without_hiding_or_reflowing_its_contents() {
    let mut h = Harness::new();
    h.ctx.style_mut(|style| style.animation_time = 0.3);
    let size = Vec2::new(1380.0, 900.0);
    h.frame(size, vec![]);
    let (expanded, output) = h.frame(size, vec![]);
    let title = |output: &egui::FullOutput| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Collections" => {
                Some((text.pos, text.galley.size(), shape.clip_rect))
            }
            _ => None,
        })
    };
    let (position, text_size, _) = title(&output).unwrap();
    h.app.sidebar_collapsed = true;
    let mut closing_widths = Vec::new();
    for _ in 0..10 {
        let (layout, output) = h.frame(size, vec![]);
        let width = 248.0 - (layout.request.width() - expanded.request.width());
        closing_widths.push(width);
        if width > 0.0 {
            let (sliding_position, sliding_size, clip) =
                title(&output).expect("Sidebar contents must remain visible during the slide");
            assert_eq!(sliding_size, text_size);
            assert!((sliding_position.x - position.x - (width - 248.0)).abs() < 1.0);
            assert!((clip.right() - width).abs() < 1.0);
        }
    }
    // The final frame should ease into zero, without a leftover margin snapping shut.
    let last_visible = closing_widths
        .iter()
        .rposition(|width| *width > 0.0)
        .unwrap();
    assert!(closing_widths[last_visible] < 12.0, "{closing_widths:?}");
    assert_eq!(*closing_widths.last().unwrap(), 0.0);
    h.app.sidebar_collapsed = false;
    h.frame(size, vec![]);
    h.app.sidebar_collapsed = true;
    let mut previous_width = h.frame(size, vec![]).0.request.width();
    for _ in 0..10 {
        let width = h.frame(size, vec![]).0.request.width();
        assert!(width >= previous_width);
        previous_width = width;
    }
    assert_eq!(previous_width, expanded.request.width() + 248.0);
    h.app.sidebar_collapsed = false;
    for _ in 0..10 {
        h.frame(size, vec![]);
    }
    assert_eq!(h.frame(size, vec![]).0.request, expanded.request);
    h.snapshot(size, "sidebar-slide-expanded");
    h.app.sidebar_collapsed = true;
    h.snapshot(size, "sidebar-slide-closing");
    for _ in 0..10 {
        h.frame(size, vec![]);
    }
    h.snapshot(size, "sidebar-slide-collapsed");
}

#[test]
fn render_authorization_and_editor_polish() {
    let mut h = Harness::new();
    h.app.request_tab = RequestTab::Authorization;
    h.app.request_height = 480.0;
    for (kind, name) in [
        (AuthKind::None, "none"),
        (AuthKind::Bearer, "bearer"),
        (AuthKind::Basic, "basic"),
        (AuthKind::ApiKey, "api-key"),
    ] {
        h.app.workspace.draft.auth.kind = kind;
        h.snapshot(Vec2::new(1380.0, 900.0), &format!("auth-polish-{name}"));
    }
    h.app.request_tab = RequestTab::Body;
    h.app.workspace.draft.body_kind = BodyKind::Json;
    h.app.workspace.draft.body = "{\n  \"hello\": \"world\"\n}".into();
    h.snapshot(Vec2::new(960.0, 680.0), "auth-polish-body");
    h.app.request_height = 340.0;
    h.app.request_tab = RequestTab::Params;
    h.app.workspace.draft.params = vec![Pair::new("symbol", "AAPL"), Pair::default()];
    h.app.workspace.draft.params[0].description = "Ticker symbol".into();
    h.snapshot(Vec2::new(960.0, 680.0), "editor-polish-params");
    h.app.request_tab = RequestTab::Headers;
    h.snapshot(Vec2::new(960.0, 680.0), "editor-polish-headers");
}

#[test]
fn table_columns_resize_clamp_and_reset_without_changing_request_data() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.workspace.draft.params = vec![Pair::new("symbol", "AAPL"), Pair::default()];
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    let header = |label| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some((text.pos, text.galley.size()))
                }
                _ => None,
            })
            .unwrap()
    };
    let (value, value_size) = header("Value");
    let (description, _) = header("Description");
    let width = (description.x - value.x) / (0.76 - 0.38);
    let left = value.x - 12.0 - width * 0.38;
    let grip = egui::pos2(value.x - 12.0, value.y + value_size.y / 2.0);
    let params = h.app.workspace.draft.params.clone();
    h.frame(size, vec![Event::PointerMoved(grip), button(grip, true)]);
    let moved = grip + Vec2::new(80.0, 0.0);
    h.frame(size, vec![Event::PointerMoved(moved)]);
    assert!((h.app.param_columns[0] * width - (width * 0.38 + 80.0)).abs() < 1.0);
    assert_eq!(h.app.header_columns, [0.38, 0.76]);
    let outside = egui::pos2(-1000.0, grip.y);
    h.frame(size, vec![Event::PointerMoved(outside)]);
    assert!((h.app.param_columns[0] * width - 140.0).abs() < 1.0);
    h.frame(size, vec![button(outside, false)]);
    let grip = egui::pos2(left + 140.0, grip.y);
    for _ in 0..2 {
        h.frame(size, vec![Event::PointerMoved(grip), button(grip, true)]);
        h.frame(size, vec![button(grip, false)]);
    }
    assert_eq!(h.app.param_columns, [0.38, 0.76]);
    assert_eq!(h.app.workspace.draft.params, params);
}

#[test]
fn blank_json_editor_has_no_validation_error_and_uses_an_instructional_placeholder() {
    let mut h = Harness::new();
    h.app.request_tab = RequestTab::Body;
    h.app.workspace.draft.body_kind = BodyKind::Json;
    h.app.workspace.draft.body.clear();
    let (_, output) = h.frame(Vec2::new(1380.0, 900.0), vec![]);
    assert!(h.app.body_check.as_ref().unwrap().1.is_ok());
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "No request body")));
    h.snapshot(Vec2::new(1380.0, 900.0), "polish-empty-json");
    h.app.request_tab = RequestTab::Params;
    h.app.param_columns = [0.25, 0.80];
    h.snapshot(Vec2::new(1380.0, 900.0), "polish-resized-columns");
    h.app.open_variables(None);
    h.snapshot(Vec2::new(1380.0, 900.0), "polish-workspace-variables");
    let id = h
        .app
        .workspace
        .save_collection(None, "Payments API")
        .unwrap();
    h.app.open_variables(Some(id));
    h.snapshot(Vec2::new(1380.0, 900.0), "polish-collection-variables");
}

#[test]
fn variable_completion_filters_and_accepts_with_arrow_keys_and_tab() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.workspace.variables = vec![
        Pair::new("base_url", "https://api.example.com"),
        Pair::new("token", "secret"),
    ];
    h.app.workspace.draft.url.clear();
    h.app.focus_url = true;
    h.frame(size, vec![]);
    h.frame(size, vec![Event::Text("{{".into())]);
    h.frame(size, vec![key(egui::Key::ArrowDown)]);
    h.frame(size, vec![key(egui::Key::Tab)]);
    assert_eq!(h.app.workspace.draft.url, "{{token}}");
    h.frame(size, vec![Event::Text("/{{b".into())]);
    h.frame(size, vec![key(egui::Key::Escape)]);
    h.frame(size, vec![Event::Text("ase".into())]);
    h.frame(size, vec![key(egui::Key::Enter)]);
    assert_eq!(h.app.workspace.draft.url, "{{token}}/{{base_url}}");
}

#[test]
fn variable_suggestion_can_be_selected_with_the_mouse() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.workspace.variables = vec![Pair::new("host", "https://api.example.com")];
    h.app.workspace.draft.url.clear();
    h.app.focus_url = true;
    h.frame(size, vec![]);
    h.frame(size, vec![Event::Text("{{ho".into())]);
    let (_, output) = h.frame(size, vec![]);
    let position = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "{{host}}" => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("Expected the variable suggestion");
    h.frame(
        size,
        vec![Event::PointerMoved(position), button(position, true)],
    );
    h.frame(size, vec![button(position, false)]);
    assert_eq!(h.app.workspace.draft.url, "{{host}}");
    h.frame(size, vec![Event::Text("/items".into())]);
    assert_eq!(h.app.workspace.draft.url, "{{host}}/items");
}

#[test]
fn render_request_tools() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.client = model::http_client();
    h.app.workspace.variables = vec![
        Pair::new("base_url", "https://api.example.com"),
        Pair::new("base_path", "v1"),
    ];
    h.app.workspace.draft.url.clear();
    h.app.focus_url = true;
    h.frame(size, vec![]);
    h.frame(size, vec![Event::Text("{{base".into())]);
    h.snapshot(size, "tools-variable-suggestions");
    h.frame(size, vec![key(egui::Key::Escape)]);
    h.app.workspace.draft.url = "{{base_url}}/v1/items".into();
    h.app.preview_curl(&h.app.workspace.draft.clone());
    h.snapshot(Vec2::new(960.0, 680.0), "tools-curl-preview");
    h.app.dialog = None;
    h.ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
    let body = crate::json::format(
        &format!(
            "{{\"symbol\":\"AAPL\",\"description\":\"{}\",\"url\":\"https://api.example.com/{}\"}}",
            "Long JSON content that should wrap without changing the actual data. ".repeat(5),
            "long-path-segment/".repeat(12)
        ),
        false,
    )
    .unwrap();
    h.app.workspace.draft.body_kind = BodyKind::Json;
    h.app.workspace.draft.body = body.clone();
    h.app.request_tab = RequestTab::Body;
    h.app.wrap_body = true;
    h.app.wrap_response = true;
    h.app.request_height = 420.0;
    h.app.response_json = true;
    h.app.response_text = body.clone();
    h.app.response = Some(Response {
        status: 200,
        reason: "OK".into(),
        headers: vec![],
        elapsed_ms: 120,
        size: body.len(),
        body,
        truncated: false,
        binary: false,
        redirected: false,
        final_url: "https://api.example.com/v1/items".into(),
    });
    h.snapshot(Vec2::new(960.0, 800.0), "tools-json-wrap");
}

#[test]
fn curl_preview_resolves_variables_and_does_not_copy_until_requested() {
    let mut h = Harness::new();
    h.app.client = model::http_client();
    h.app.workspace.variables = vec![Pair::new("host", "https://api.example.com")];
    h.app.workspace.draft.url = "{{host}}/items".into();
    h.app.preview_curl(&h.app.workspace.draft.clone());
    let Some(Dialog::Curl {
        command: Ok(command),
        ..
    }) = &h.app.dialog
    else {
        panic!("Expected a cURL preview");
    };
    assert!(command.contains("https://api.example.com/items"));
    assert!(!command.contains("{{host}}"));
    let expected = command.clone();
    let (_, output) = h.frame(Vec2::new(960.0, 680.0), vec![]);
    assert!(
        !output
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(_)))
    );
    let size = Vec2::new(960.0, 680.0);
    let (_, output) = h.frame(size, vec![]);
    let position = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Copy cURL" => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("Expected a Copy cURL button");
    h.frame(
        size,
        vec![Event::PointerMoved(position), button(position, true)],
    );
    let (_, output) = h.frame(size, vec![button(position, false)]);
    assert!(output.platform_output.commands.iter().any(
        |command| matches!(command, egui::OutputCommand::CopyText(value) if *value == expected)
    ));
    h.frame(size, vec![key(egui::Key::Escape)]);
    assert!(h.app.dialog.is_none());
}

#[test]
fn response_wrapping_fits_long_lines_and_preserves_the_document() {
    let ctx = egui::Context::default();
    theme::setup(&ctx);
    let text = format!("{{\"description\":\"{}\"}}", "long JSON value ".repeat(40));
    let mut document = crate::json::CodeDocument::default();
    document.update(&text, true);
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 800.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| code_view(ui, &mut document, true));
        },
    );
    let galley = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text().contains("description") => {
                Some(&text.galley)
            }
            _ => None,
        })
        .expect("Expected the wrapped code to be painted");
    assert!(galley.rows.len() > 5);
    assert!(
        galley
            .rows
            .iter()
            .skip(1)
            .all(|row| row.glyphs[0].pos.x > 10.0)
    );
    assert!(galley.size().x < 346.0);
    assert_eq!(document.line(0), text);
}

#[test]
fn wrapped_response_layout_tracks_width_source_and_display_scale() {
    fn render(
        ctx: &egui::Context,
        document: &mut crate::json::CodeDocument,
        width: f32,
    ) -> std::sync::Arc<egui::Galley> {
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 800.0))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| code_view(ui, document, true));
            },
        );
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text().contains("description") => {
                    Some(text.galley.clone())
                }
                _ => None,
            })
            .expect("Wrapped response should be painted")
    }
    let ctx = egui::Context::default();
    theme::setup(&ctx);
    let source = format!("{{\"description\":\"{}\"}}", "long value ".repeat(60));
    let mut document = crate::json::CodeDocument::default();
    document.update(&source, true);
    let narrow = render(&ctx, &mut document, 400.0);
    let wide = render(&ctx, &mut document, 800.0);
    assert!(wide.rows.len() < narrow.rows.len());
    document.update(&source.replace("long", "new"), true);
    let changed = render(&ctx, &mut document, 800.0);
    assert!(changed.text().contains("new value"));
    ctx.set_pixels_per_point(2.0);
    let scaled = render(&ctx, &mut document, 800.0);
    assert_eq!(scaled.pixels_per_point, 2.0);
    assert_eq!(scaled.text(), changed.text());
}

#[test]
fn url_caret_is_taller_than_code_text_without_filling_the_input() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.focus_url = true;
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    let heights: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.width == 1.0 && stroke.color == TEXT && points[0].x == points[1].x =>
            {
                Some((points[1].y - points[0].y).abs())
            }
            _ => None,
        })
        .collect();
    assert_eq!(heights, vec![18.0]);
    h.snapshot(size, "polish-url-caret");
}

#[test]
fn json_gutter_click_folds_and_restores_the_document() {
    let ctx = egui::Context::default();
    theme::setup(&ctx);
    let mut document = crate::json::CodeDocument::default();
    document.update("{\n  \"items\": [1, 2]\n}", true);
    let mut frame = |events| {
        let mut fold = Pos2::ZERO;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    fold = ui.next_widget_position() + Vec2::new(43.0, RESPONSE_LINE_HEIGHT / 2.0);
                    code_view(ui, &mut document, false);
                });
            },
        );
        (fold, document.visible.len())
    };
    let (fold, _) = frame(vec![]);
    frame(vec![Event::PointerMoved(fold), button(fold, true)]);
    let (_, count) = frame(vec![button(fold, false)]);
    assert_eq!(count, 1);
    frame(vec![button(fold, true)]);
    let (_, count) = frame(vec![button(fold, false)]);
    assert_eq!(count, 3);
}

#[test]
fn render_json_layout_states() {
    let mut h = Harness::new();
    let body = crate::json::format(r#"{"data":[{"symbol":"AAPL","market_hours":{"is_open":true,"next_close":1793044800},"price":123.456,"description":"APPLE INC / US DOLLAR"},{"symbol":"MSFT","market_hours":{"is_open":false,"next_open":1793021400},"price":456.789,"description":"MICROSOFT CORP / US DOLLAR"}],"meta":{"count":2,"cursor":null}}"#, false).unwrap();
    h.app.response = Some(Response {
        status: 200,
        reason: "OK".into(),
        body: body.clone(),
        headers: vec![("content-type".into(), "application/json".into())],
        elapsed_ms: 142,
        size: body.len(),
        truncated: false,
        binary: false,
        redirected: false,
        final_url: h.app.workspace.draft.url.clone(),
    });
    h.app.response_json = true;
    h.app.response_text = body;
    h.app.request_height = REQUEST_TOOLBAR_HEIGHT;
    h.app.sidebar_collapsed = true;
    h.snapshot(Vec2::new(1380.0, 900.0), "json-response-expanded");
    h.app.response_code.toggle(1);
    h.snapshot(Vec2::new(1380.0, 900.0), "json-response-folded");
    h.app.sidebar_collapsed = false;
    h.app.request_height = 435.0;
    h.app.request_tab = RequestTab::Body;
    h.app.workspace.draft.body_kind = BodyKind::Json;
    h.app.workspace.draft.body =
        "{\n  \"symbol\": \"AAPL\",\n  \"limit\": {{limit}},\n  \"include_details\": true\n}"
            .into();
    h.snapshot(Vec2::new(1380.0, 900.0), "json-body-template");
    h.app.workspace.draft.body = "{\n  \"symbol\": \"AAPL\",\n  \"limit\": 20,\n}".into();
    h.snapshot(Vec2::new(960.0, 680.0), "json-body-error");
}

#[test]
fn layouts_fit_small_windows_and_long_content() {
    let mut h = Harness::new();
    let size = Vec2::new(960.0, 680.0);
    h.app.workspace.draft.params = (0..25)
        .map(|i| Pair::new(&format!("key_{i}"), "value"))
        .collect();
    for tab in [
        RequestTab::Params,
        RequestTab::Authorization,
        RequestTab::Headers,
        RequestTab::Body,
    ] {
        h.app.request_tab = tab;
        h.app.workspace.draft.body_kind = BodyKind::Json;
        h.app.workspace.draft.body = "{\n  \"hello\": \"world\"\n}".repeat(100);
        let (layout, _) = h.frame(size, vec![]);
        assert!(layout.response.height() >= RESPONSE_BAR_HEIGHT);
        assert!(layout.request.bottom() < layout.response.top());
        assert!(layout.response.bottom() <= size.y);
    }
}

#[test]
fn splitter_double_click_restores_the_default_height() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.app.request_height = 430.0;
    h.frame(size, vec![]);
    let (layout, _) = h.frame(size, vec![]);
    let grip = egui::pos2(layout.request.center().x, layout.request.bottom() + 6.0);
    for _ in 0..2 {
        h.frame(size, vec![Event::PointerMoved(grip), button(grip, true)]);
        h.frame(size, vec![button(grip, false)]);
    }
    assert_eq!(h.app.request_height, 340.0);
}

#[test]
fn response_collapses_to_header_and_restores_with_its_button() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.frame(size, vec![]);
    let (layout, _) = h.frame(size, vec![]);
    let toggle = egui::pos2(layout.response.right() - 30.0, layout.response.top() + 18.0);
    h.frame(
        size,
        vec![Event::PointerMoved(toggle), button(toggle, true)],
    );
    h.frame(size, vec![button(toggle, false)]);
    let (collapsed, _) = h.frame(size, vec![]);
    assert!(h.app.response_collapsed);
    assert_eq!(collapsed.response.height(), RESPONSE_BAR_HEIGHT);
    let toggle = egui::pos2(
        collapsed.response.right() - 30.0,
        collapsed.response.top() + 18.0,
    );
    h.frame(
        size,
        vec![Event::PointerMoved(toggle), button(toggle, true)],
    );
    h.frame(size, vec![button(toggle, false)]);
    let (expanded, _) = h.frame(size, vec![]);
    assert!(!h.app.response_collapsed);
    assert_eq!(expanded.request.height(), layout.request.height());
}

#[test]
fn collapsed_response_stays_small_on_resize_and_can_be_dragged_open() {
    let mut h = Harness::new();
    h.app.response_collapsed = true;
    h.frame(Vec2::new(1380.0, 900.0), vec![]);
    let size = Vec2::new(960.0, 680.0);
    let (layout, _) = h.frame(size, vec![]);
    assert_eq!(layout.response.height(), RESPONSE_BAR_HEIGHT);
    let grip = egui::pos2(layout.request.center().x, layout.request.bottom() + 6.0);
    h.frame(size, vec![Event::PointerMoved(grip), button(grip, true)]);
    let (opened, _) = h.frame(
        size,
        vec![Event::PointerMoved(grip - Vec2::new(0.0, 140.0))],
    );
    assert!(!h.app.response_collapsed);
    assert_eq!(opened.response.height(), RESPONSE_BAR_HEIGHT + 140.0);
}

#[test]
fn render_workspace_states() {
    let mut h = Harness::new();
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-empty");
    let body = "{\n  \"userId\": 1,\n  \"id\": 1,\n  \"title\": \"Hello, PingPong\",\n  \"body\": \"A little request goes a long way.\"\n}";
    h.app.response_text = body.into();
    h.app.response_json = true;
    h.app.response = Some(Response {
        status: 200,
        reason: "OK".into(),
        body: body.into(),
        headers: vec![
            (
                "content-type".into(),
                "application/json; charset=utf-8".into(),
            ),
            ("cache-control".into(), "max-age=43200".into()),
        ],
        elapsed_ms: 142,
        size: body.len(),
        truncated: false,
        binary: false,
        redirected: false,
        final_url: h.app.workspace.draft.url.clone(),
    });
    h.app.request_tab = RequestTab::Headers;
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-response");
    h.app.request_height = 300.0;
    h.snapshot(Vec2::new(960.0, 680.0), "workspace-compact");
    h.app.request_tab = RequestTab::Body;
    h.app.workspace.draft = h.app.workspace.requests[1].clone();
    h.app.workspace.selected = Some(2);
    h.app.request_height = 380.0;
    h.app.response.as_mut().unwrap().final_url = h.app.workspace.draft.url.clone();
    h.app.response_tab = ResponseTab::Headers;
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-body");
    h.app.response_collapsed = true;
    h.app.request_tab = RequestTab::Params;
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-collapsed");
    h.app.sidebar_tab = SidebarTab::History;
    let request = h.app.workspace.draft.clone();
    for status in [Some(201), Some(404), None] {
        h.app.workspace.record(request.clone(), status);
    }
    h.app.request_tab = RequestTab::Authorization;
    h.app.workspace.draft.auth.kind = AuthKind::Bearer;
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-authorization");
    h.app.response = None;
    h.app.response_collapsed = false;
    h.app.request_height = 340.0;
    h.app.error = Some("Could not connect to the server.\nerror sending request for url (https://jsonplaceholder.typicode.com/posts/1)\nclient error (Connect)\ndns error\nfailed to lookup address information: nodename nor servname provided, or not known".into());
    h.snapshot(Vec2::new(960.0, 680.0), "workspace-network-error");
    h.app.error = None;
    let (_sender, receiver) = mpsc::channel();
    h.app.pending = Some(Pending {
        receiver,
        request: h.app.workspace.draft.clone(),
        started: Instant::now() - Duration::from_millis(300),
    });
    h.ctx.style_mut(|style| style.animation_time = 0.14);
    h.snapshot(Vec2::new(1380.0, 900.0), "workspace-sending");
    h.app.pending = None;
    h.app.dialog = Some(Dialog::About);
    h.snapshot(Vec2::new(960.0, 680.0), "dialog-about");
}

fn key(key: egui::Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn collection_dialog_submits_with_enter_and_cancel_discards_variable_edits() {
    let mut h = Harness::new();
    let size = Vec2::new(960.0, 680.0);
    h.app.dialog = Some(Dialog::collection(None, ""));
    h.frame(size, vec![]);
    h.frame(size, vec![Event::Text("Payments".into())]);
    h.frame(size, vec![key(egui::Key::Enter)]);
    assert_eq!(h.app.workspace.collections.len(), 1);
    assert_eq!(h.app.workspace.collections[0].name, "Payments");
    assert!(h.app.dialog.is_none());
    h.app.open_variables(None);
    if let Some(Dialog::Variables(draft)) = &mut h.app.dialog {
        draft.global.push(Pair::new("not_saved", "value"));
    }
    h.frame(size, vec![]);
    h.frame(size, vec![key(egui::Key::Escape)]);
    assert!(h.app.dialog.is_none());
    assert!(h.app.workspace.variables.is_empty());
}

#[test]
fn save_dialog_keeps_the_collection_and_template_when_submitted_with_enter() {
    let mut h = Harness::new();
    let size = Vec2::new(960.0, 680.0);
    let id = h.app.workspace.save_collection(None, "Payments").unwrap();
    h.app.apply_action(Action::New(Some(id)));
    h.app.workspace.draft.name = "Create a payment".into();
    h.app.workspace.draft.url = "{{base_url}}/payments".into();
    h.app.save_request();
    h.frame(size, vec![]);
    h.frame(size, vec![key(egui::Key::Enter)]);
    assert!(h.app.dialog.is_none());
    assert_eq!(h.app.workspace.requests.len(), 4);
    let saved = h.app.workspace.requests.last().unwrap();
    assert_eq!(saved.collection_id, Some(id));
    assert_eq!(saved.url, "{{base_url}}/payments");
    assert_eq!(saved.name, "Create a payment");
    assert!(!h.app.workspace.dirty());
}

#[test]
fn render_dialog_states() {
    let mut h = Harness::new();
    let id = h
        .app
        .workspace
        .save_collection(None, "Payments API")
        .unwrap();
    h.app.workspace.move_request(1, Some(id));
    h.app.workspace.variables = vec![
        Pair::new("base_url", "https://api.example.com"),
        Pair::new("api_version", "v1"),
    ];
    h.app.workspace.collections[0].variables =
        vec![Pair::new("base_url", "https://payments.example.com")];
    h.snapshot(Vec2::new(1380.0, 900.0), "collections-workspace");
    h.app.dialog = Some(Dialog::collection(None, ""));
    h.snapshot(Vec2::new(1380.0, 900.0), "dialog-collection");
    h.app.dialog = None;
    h.app.open_variables(None);
    h.snapshot(Vec2::new(1380.0, 900.0), "dialog-variables");
    h.app.dialog = Some(Dialog::SaveRequest {
        name: "Create a payment".into(),
        collection: Some(id),
        error: None,
        fresh: true,
    });
    h.snapshot(Vec2::new(960.0, 680.0), "dialog-save");
    h.app.dialog = None;
    h.app.action = Some(Action::New(None));
    h.snapshot(Vec2::new(960.0, 680.0), "dialog-unsaved");
}

// Small software renderer for layout snapshots. Uses the actual egui meshes and
// font atlas; it never captures the desktop or requires a graphics context.
fn rasterize(
    size: Vec2,
    primitives: &[ClippedPrimitive],
    textures: &HashMap<TextureId, egui::ColorImage>,
) -> Vec<u8> {
    let width = size.x as usize;
    let height = size.y as usize;
    let mut rgba = vec![0u8; width * height * 4];
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&BG.to_array());
    }
    for primitive in primitives {
        let Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        let Some(texture) = textures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = primitive
            .clip_rect
            .intersect(Rect::from_min_size(Pos2::ZERO, size));
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let vertices = [
                mesh.vertices[triangle[0] as usize],
                mesh.vertices[triangle[1] as usize],
                mesh.vertices[triangle[2] as usize],
            ];
            let [a, b, c] = vertices.map(|v| v.pos);
            let area = cross(b - a, c - a);
            if area.abs() < 0.0001 {
                continue;
            }
            let min_x = a.x.min(b.x).min(c.x).floor().max(clip.left()).max(0.0) as usize;
            let max_x = a.x.max(b.x).max(c.x).ceil().min(clip.right()).min(size.x) as usize;
            let min_y = a.y.min(b.y).min(c.y).floor().max(clip.top()).max(0.0) as usize;
            let max_y = a.y.max(b.y).max(c.y).ceil().min(clip.bottom()).min(size.y) as usize;
            for y in min_y..max_y {
                for x in min_x..max_x {
                    let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let weights = [
                        cross(b - p, c - p) / area,
                        cross(c - p, a - p) / area,
                        cross(a - p, b - p) / area,
                    ];
                    if weights.iter().any(|w| *w < -0.00001) {
                        continue;
                    }
                    let uv = vertices
                        .iter()
                        .zip(weights)
                        .fold(Vec2::ZERO, |uv, (v, w)| uv + v.uv.to_vec2() * w);
                    let tx = (uv.x * texture.width() as f32 - 0.5)
                        .clamp(0.0, (texture.width() - 1) as f32);
                    let ty = (uv.y * texture.height() as f32 - 0.5)
                        .clamp(0.0, (texture.height() - 1) as f32);
                    let x0 = tx as usize;
                    let y0 = ty as usize;
                    let x1 = (x0 + 1).min(texture.width() - 1);
                    let y1 = (y0 + 1).min(texture.height() - 1);
                    let fx = tx.fract();
                    let fy = ty.fract();
                    let pixels = [
                        texture[(x0, y0)],
                        texture[(x1, y0)],
                        texture[(x0, y1)],
                        texture[(x1, y1)],
                    ];
                    let tex_weights = [
                        (1.0 - fx) * (1.0 - fy),
                        fx * (1.0 - fy),
                        (1.0 - fx) * fy,
                        fx * fy,
                    ];
                    let mut source = [0.0; 4];
                    for (channel, source_channel) in source.iter_mut().enumerate() {
                        let color = vertices
                            .iter()
                            .zip(weights)
                            .map(|(v, w)| v.color.to_array()[channel] as f32 * w)
                            .sum::<f32>()
                            / 255.0;
                        let texel = pixels
                            .iter()
                            .zip(tex_weights)
                            .map(|(p, w)| p.to_array()[channel] as f32 * w)
                            .sum::<f32>();
                        *source_channel = color * texel;
                    }
                    let target = &mut rgba[(y * width + x) * 4..][..4];
                    let inverse = 1.0 - source[3] / 255.0;
                    for channel in 0..3 {
                        target[channel] = (source[channel] + target[channel] as f32 * inverse)
                            .clamp(0.0, 255.0) as u8;
                    }
                    target[3] = 255;
                }
            }
        }
    }
    rgba
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn button_text_position(output: &egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .next_back()
        .unwrap_or_else(|| panic!("Missing UI label: {label}"))
}

#[test]
fn pasting_curl_replaces_request_fields_without_sending_or_losing_collection() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    let collection = h.app.workspace.save_collection(None, "API").unwrap();
    h.app.workspace.draft.collection_id = Some(collection);
    let name = h.app.workspace.draft.name.clone();
    let id = h.app.workspace.draft.id;
    h.app.focus_url = true;
    h.frame(size, vec![]);
    h.frame(size,vec![Event::Paste("curl -X POST 'https://example.com/items?q=a' -H 'Content-Type: application/json' --data-raw '{\"hello\":\"world\"}'".into())]);
    assert_eq!(h.app.workspace.draft.method, "POST");
    assert_eq!(h.app.workspace.draft.body, "{\"hello\":\"world\"}");
    assert_eq!(h.app.workspace.draft.url, "https://example.com/items?q=a");
    assert_eq!(h.app.workspace.draft.params[0].value, "a");
    assert_eq!(h.app.workspace.draft.collection_id, Some(collection));
    assert_eq!(h.app.workspace.draft.name, name);
    assert_eq!(h.app.workspace.draft.id, id);
    assert!(h.app.pending.is_none());
    assert_eq!(h.app.request_tab as u8, RequestTab::Body as u8);
    let previous = h.app.workspace.draft.clone();
    h.frame(
        size,
        vec![Event::Paste("curl https://example.com -k".into())],
    );
    assert_eq!(h.app.workspace.draft, previous);
}

#[test]
fn variable_hover_shows_collection_value_and_badges_align_without_local_label() {
    let mut h = Harness::new();
    let size = Vec2::new(1380.0, 900.0);
    h.ctx
        .style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let id = h
        .app
        .workspace
        .save_collection(None, "API variables")
        .unwrap();
    h.app.workspace.variables = vec![Pair::new("base_url", "https://workspace.example")];
    h.app.workspace.collections[0].variables =
        vec![Pair::new("base_url", "https://collection.example")];
    h.app.workspace.draft.collection_id = Some(id);
    h.app.workspace.draft.url = "{{base_url}}/posts".into();
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    assert!(!output.shapes.iter().any(
        |shape| matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text()=="LOCAL")
    ));
    let badge = button_text_position(&output, "Unsaved");
    let save = button_text_position(&output, "Save");
    assert!(
        (badge.y - save.y).abs() < 1.5,
        "Unsaved should be centered with actions: {badge:?} vs {save:?}"
    );
    let url = button_text_position(&output, "{{base_url}}/posts");
    let hover = url - egui::vec2(35.0, 0.0);
    h.frame(size, vec![Event::PointerMoved(hover)]);
    let (_, output) = h.frame(size, vec![]);
    assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text()=="https://collection.example")),"Variable tooltip should show the effective collection override");
    h.snapshot(size, "features-variable-tooltip");
}

#[test]
fn collection_import_dialog_adds_requests_and_leaves_current_draft_intact() {
    let mut h = Harness::new();
    let size = Vec2::new(960.0, 680.0);
    h.app.workspace.draft.body = "unfinished body".into();
    let draft = h.app.workspace.draft.clone();
    let mut dialog = super::collection_io::Transfer::import();
    dialog.content = crate::collection::export(&h.app.workspace, None, false).unwrap();
    h.app.dialog = Some(Dialog::Transfer(Box::new(dialog)));
    h.snapshot(size, "features-import-collection");
    h.frame(size, vec![]);
    let (_, output) = h.frame(size, vec![]);
    let button_pos = button_text_position(&output, "Import collection");
    h.frame(
        size,
        vec![Event::PointerMoved(button_pos), button(button_pos, true)],
    );
    h.frame(size, vec![button(button_pos, false)]);
    assert!(h.app.dialog.is_none());
    assert_eq!(h.app.workspace.requests.len(), 6);
    assert_eq!(h.app.workspace.draft, draft);
    assert_eq!(h.app.workspace.collections.len(), 1);
    h.app.dialog = Some(Dialog::Transfer(Box::new(
        super::collection_io::Transfer::export(
            &h.app.workspace,
            Some(h.app.workspace.collections[0].id),
        ),
    )));
    h.snapshot(size, "features-export-collection");
    let (_, output) = h.frame(size, vec![]);
    let format_toggle = button_text_position(&output, "Postman v2.1 format");
    h.frame(
        size,
        vec![
            Event::PointerMoved(format_toggle),
            button(format_toggle, true),
        ],
    );
    h.frame(size, vec![button(format_toggle, false)]);
    let Some(Dialog::Transfer(export)) = &h.app.dialog else {
        panic!("Export dialog should stay open while switching format");
    };
    let exported: serde_json::Value = serde_json::from_str(&export.content).unwrap();
    assert!(
        exported["info"]["schema"]
            .as_str()
            .unwrap()
            .contains("v2.1.0")
    );
    assert!(export.path.ends_with(".postman_collection.json"));
}
