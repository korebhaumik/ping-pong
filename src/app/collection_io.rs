//! Collection transfer dialogs with a non-blocking native macOS file chooser.
use crate::{collection, model::Workspace, theme::*};
use eframe::egui::{self, Align, FontId, Layout, TextEdit, Vec2};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

enum Mode {
    Import,
    Export(Option<u64>),
}
pub(super) struct Transfer {
    mode: Mode,
    pub path: String,
    pub content: String,
    pub error: Option<String>,
    postman: bool,
    picker: Option<Receiver<Result<Option<PathBuf>, String>>>,
}
impl Transfer {
    pub fn import() -> Self {
        Self {
            mode: Mode::Import,
            path: String::new(),
            content: String::new(),
            error: None,
            postman: false,
            picker: None,
        }
    }
    pub fn export(workspace: &Workspace, id: Option<u64>) -> Self {
        let name = workspace
            .collection_name(id)
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>();
        let mut dialog = Self::import();
        dialog.mode = Mode::Export(id);
        let filename = format!("{name}.pingpong.json");
        dialog.path = std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|p| p.join("Downloads"))
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .join(filename)
            .display()
            .to_string();
        dialog.refresh(workspace);
        dialog
    }
    pub fn is_import(&self) -> bool {
        matches!(self.mode, Mode::Import)
    }
    fn refresh(&mut self, workspace: &Workspace) {
        if let Mode::Export(id) = self.mode {
            match collection::export(workspace, id, self.postman) {
                Ok(content) => {
                    self.content = content;
                    self.error = None;
                }
                Err(error) => {
                    self.content.clear();
                    self.error = Some(error);
                }
            }
        }
    }
    fn browse(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let save = !self.is_import();
        let path = self.path.clone();
        let ctx = ctx.clone();
        match std::thread::Builder::new()
            .name("pingpong-file-picker".into())
            .spawn(move || {
                let _ = tx.send(choose_file(save, &path));
                ctx.request_repaint();
            }) {
            Ok(_) => self.picker = Some(rx),
            Err(e) => self.error = Some(format!("Could not open the file chooser: {e}")),
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, workspace: &mut Workspace) -> (bool, Option<String>) {
        if let Some(picker) = &self.picker {
            match picker.try_recv() {
                Ok(result) => {
                    self.picker = None;
                    match result {
                        Ok(Some(path)) => {
                            self.path = path.display().to_string();
                            if self.is_import() {
                                match read_file(&self.path) {
                                    Ok(value) => {
                                        self.content = value;
                                        self.error = None;
                                    }
                                    Err(e) => {
                                        self.content.clear();
                                        self.error = Some(e);
                                    }
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.content.clear();
                            self.error = Some(e);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.picker = None;
                    self.error = Some("The file chooser closed unexpectedly.".into());
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after_secs(0.1);
                }
            }
        }
        ui.label(text(
            if self.is_import() {
                "File path (or paste JSON below)"
            } else {
                "Save as"
            },
            FONT_BODY,
            MUTED,
        ));
        ui.horizontal(|ui| {
            let output = TextEdit::singleline(&mut self.path)
                .font(FontId::monospace(BODY_CODE_SIZE))
                .margin(egui::Margin::symmetric(10, 7))
                .vertical_align(Align::Center)
                .min_size(Vec2::new(0.0, CONTROL_HEIGHT_COMPACT))
                .desired_width((ui.available_width() - 96.0).max(100.0))
                .hint_text("/path/to/collection.json")
                .show(ui);
            crate::editor::paint_caret(ui, &output, BODY_CODE_SIZE);
            if ui
                .add_enabled(
                    self.picker.is_none(),
                    egui::Button::new(text("Choose…", FONT_BODY, TEXT))
                        .min_size(Vec2::new(84.0, CONTROL_HEIGHT_COMPACT))
                        .corner_radius(6),
                )
                .clicked()
            {
                self.browse(ui.ctx());
            }
        });
        if self.is_import() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(text("Load file", FONT_SMALL, MUTED))
                            .min_size(Vec2::new(0.0, 26.0))
                            .corner_radius(5),
                    )
                    .clicked()
                {
                    match read_file(&self.path) {
                        Ok(value) => {
                            self.content = value;
                            self.error = None;
                        }
                        Err(e) => {
                            self.content.clear();
                            self.error = Some(e);
                        }
                    }
                }
                ui.label(text(
                    "PingPong or Postman v2 JSON · nested folders become request name prefixes.",
                    FONT_SMALL,
                    DIM,
                ));
            });
        } else {
            ui.add_space(2.0);
            if ui
                .checkbox(
                    &mut self.postman,
                    text("Postman v2.1 format", FONT_BODY, MUTED),
                )
                .changed()
            {
                if self.postman {
                    if let Some(base) = self.path.strip_suffix(".pingpong.json") {
                        self.path = format!("{base}.postman_collection.json");
                    }
                } else if let Some(base) = self.path.strip_suffix(".postman_collection.json") {
                    self.path = format!("{base}.pingpong.json");
                }
                self.refresh(workspace);
            }
            ui.label(text(
                "Saved requests and collection variables, including credentials. Workspace variables stay here.",
                FONT_SMALL,
                DIM,
            ));
        }
        ui.add_space(4.0);
        let editable = self.is_import();
        egui::Frame::new()
            .fill(SIDE)
            .stroke(egui::Stroke::new(1.0_f32, BORDER))
            .corner_radius(7)
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("collection_json")
                    .max_height((ui.ctx().content_rect().height() - 370.0).clamp(100.0, 310.0))
                    .show(ui, |ui| {
                        let output = TextEdit::multiline(&mut self.content)
                            .font(FontId::monospace(RESPONSE_CODE_SIZE))
                            .code_editor()
                            .frame(false)
                            .margin(egui::Margin::ZERO)
                            .desired_width(ui.available_width())
                            .desired_rows(9)
                            .interactive(editable)
                            .hint_text("Paste collection JSON here")
                            .show(ui);
                        crate::editor::paint_caret(ui, &output, RESPONSE_CODE_SIZE);
                    });
            });
        if let Some(error) = &self.error {
            ui.add_space(4.0);
            ui.label(text(error, FONT_BODY, RED));
        }
        super::dialogs::footer_rule(ui);
        let mut close = false;
        let mut message = None;
        ui.horizontal(|ui| {
            if super::dialogs::modal_button(ui, "Cancel", false, false).clicked() {
                close = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.is_import() {
                    "Import collection"
                } else if std::path::Path::new(&self.path).exists() {
                    "Replace file"
                } else {
                    "Export collection"
                };
                let ready = self.picker.is_none() && (self.is_import() || !self.content.is_empty());
                if ui
                    .add_enabled_ui(ready, |ui| {
                        super::dialogs::modal_button(ui, label, true, false)
                    })
                    .inner
                    .clicked()
                {
                    let result = if self.is_import() {
                        collection::parse(&self.content)
                            .and_then(|d| collection::import(workspace, d))
                            .map(|(_, count)| format!("Imported {count} requests"))
                    } else {
                        write_export(&self.path, &self.content, label == "Replace file")
                            .map(|()| "Collection exported".into())
                    };
                    match result {
                        Ok(value) => {
                            close = true;
                            message = Some(value);
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                if !self.is_import()
                    && super::dialogs::modal_button(ui, "Copy JSON", false, false).clicked()
                {
                    ui.ctx().copy_text(self.content.clone());
                }
            });
        });
        (close, message)
    }
}
fn read_file(path: &str) -> Result<String, String> {
    let mut content = String::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Could not open collection: {e}"))?
        .take((collection::MAX_IMPORT_BYTES + 1) as u64)
        .read_to_string(&mut content)
        .map_err(|e| format!("Could not read collection: {e}"))?;
    if content.len() > collection::MAX_IMPORT_BYTES {
        return Err("Collection files must be 8 MB or smaller.".into());
    }
    Ok(content)
}
fn write_export(path: &str, content: &str, replace: bool) -> Result<(), String> {
    if !replace {
        return write_file(path, content);
    }
    let destination = std::path::Path::new(path);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = destination.with_file_name(format!(
        ".pingpong-export-{}-{stamp}.tmp",
        std::process::id()
    ));
    let temporary_name = temporary.to_str().ok_or("Choose a UTF-8 file path.")?;
    write_file(temporary_name, content)?;
    let result = std::fs::rename(&temporary, destination)
        .map_err(|e| format!("Could not replace collection file: {e}"));
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

fn write_file(path: &str, content: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Choose a destination file.".into());
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            format!("Could not create file: {e}. Use a new filename to keep existing files intact.")
        })?;
    if let Err(error) = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(format!("Could not export collection: {error}"));
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn choose_file(save: bool, path: &str) -> Result<Option<PathBuf>, String> {
    let script = if save {
        "on run argv\nset chosen to choose file name with prompt \"Export collection\" default name (item 1 of argv)\nreturn POSIX path of chosen\nend run"
    } else {
        "on run argv\nset chosen to choose file with prompt \"Import collection JSON\"\nreturn POSIX path of chosen\nend run"
    };
    let filename = std::path::Path::new(path)
        .file_name()
        .and_then(|p| p.to_str())
        .unwrap_or("collection.json");
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script, "--", filename])
        .output()
        .map_err(|e| format!("Could not open chooser: {e}"))?;
    if output.status.success() {
        Ok(Some(PathBuf::from(
            String::from_utf8_lossy(&output.stdout).trim_end_matches(['\r', '\n']),
        )))
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        if message.contains("-128") {
            Ok(None)
        } else {
            Err(format!("File chooser failed: {message}"))
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn choose_file(_save: bool, _path: &str) -> Result<Option<PathBuf>, String> {
    Err("Enter a file path directly; the native chooser is currently available on macOS.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_reads_back_and_never_overwrites_an_existing_file() {
        let directory = std::env::temp_dir().join(format!(
            "pingpong-collection-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("collection.json");
        let path = path.to_str().unwrap();
        let source = collection::export(&Workspace::default(), None, false).unwrap();
        write_file(path, &source).unwrap();
        let loaded = read_file(path).unwrap();
        assert_eq!(loaded, source);
        assert_eq!(collection::parse(&loaded).unwrap().requests.len(), 3);
        assert!(write_file(path, "replacement").is_err());
        assert_eq!(read_file(path).unwrap(), source);
        write_export(path, "replacement", true).unwrap();
        assert_eq!(read_file(path).unwrap(), "replacement");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
