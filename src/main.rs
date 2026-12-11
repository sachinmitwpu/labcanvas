#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod canvas;
mod dialogs;
mod export;
mod icon_data;
mod library;
mod model;
mod panels;
mod theme;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use egui::{Color32, FontId, Frame, Margin, Pos2, Sense, Stroke, Vec2};

use export::ExportFont;
use library::IconStore;
use model::{Doc, Item, ItemKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Text,
    Arrow,
    Rect,
    Ellipse,
    Triangle,
    Line,
    Pan,
}

impl Tool {
    pub fn name(&self) -> &'static str {
        match self {
            Tool::Select => "Select (V)",
            Tool::Text => "Text (T)",
            Tool::Arrow => "Arrow (A)",
            Tool::Rect => "Rectangle (R)",
            Tool::Ellipse => "Ellipse (O)",
            Tool::Triangle => "Triangle (G)",
            Tool::Line => "Line (L)",
            Tool::Pan => "Pan (H)",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            Tool::Select => "Drag an item to move it · drag empty space to pan · scroll to zoom",
            Tool::Text => "Click on the figure to place a text label",
            Tool::Arrow => "Drag on the figure to draw an arrow",
            Tool::Rect => "Drag on the figure to draw a rectangle",
            Tool::Ellipse => "Drag on the figure to draw an ellipse",
            Tool::Triangle => "Drag on the figure to draw a triangle",
            Tool::Line => "Drag on the figure to draw a line",
            Tool::Pan => "Drag anywhere to move around the figure",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibTab {
    Icons,
    Templates,
    Layers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKind {
    NewCanvas,
    Templates,
    Export,
    Save,
    Open,
    Credits,
    Help,
}

#[derive(Clone, Debug)]
pub struct NewCanvasDraft {
    /// 0–3 are the page presets; 4 is a custom size.
    pub preset: usize,
    pub width: f32,
    pub height: f32,
    pub bg: model::Rgb,
    pub title: String,
    pub grid: bool,
}

impl Default for NewCanvasDraft {
    fn default() -> Self {
        Self {
            preset: 0,
            width: 1280.0,
            height: 720.0,
            bg: [255, 255, 255],
            title: "Untitled figure".into(),
            grid: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Drag {
    None,
    Pan {
        last: Pos2,
    },
    Move {
        id: u64,
        grab: (f32, f32),
        start: (f32, f32),
        pushed: bool,
    },
    Resize {
        id: u64,
        handle: usize,
        start: Item,
        pushed: bool,
    },
    Rotate {
        id: u64,
        center: (f32, f32),
        start_angle: f32,
        start_rot: f32,
        pushed: bool,
    },
    ArrowEnd {
        id: u64,
        end: usize,
        other: (f32, f32),
        pushed: bool,
    },
    Create {
        id: u64,
        start: (f32, f32),
        shape: CreateKind,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateKind {
    Rect,
    Ellipse,
    Triangle,
    Line,
    Arrow,
}

pub struct ShotCfg {
    pub path: PathBuf,
}

pub struct ShotState {
    pub path: PathBuf,
    pub done: Arc<AtomicBool>,
    pub failed: Arc<AtomicBool>,
    pub requested: bool,
    pub started: Instant,
    pub frames: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f32,
}

pub struct App {
    pub doc: Doc,
    pub sel: Option<u64>,
    pub tool: Tool,
    pub zoom: f32,
    pub pan: Vec2,
    pub need_fit: bool,
    pub drag: Drag,
    pub undo: Vec<Doc>,
    pub redo: Vec<Doc>,
    pub undo_key: Option<String>,
    pub undo_time: f64,
    pub icons: IconStore,
    pub export_font: Option<ExportFont>,
    pub font_error: Option<String>,
    pub search: String,
    pub category: Option<&'static str>,
    pub tab: LibTab,
    pub editing_text: Option<u64>,
    pub focus_text_field: bool,
    pub toast: Option<(String, f64)>,
    pub modal: Option<ModalKind>,
    pub new_canvas: NewCanvasDraft,
    pub export_scale: u32,
    pub export_name: String,
    pub save_name: String,
    pub project_files: Vec<PathBuf>,
    pub guides: Vec<Guide>,
    pub shot: Option<ShotState>,
    pub dirty: bool,
    pub show_toolbar_tip: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<ShotCfg>) -> Self {
        theme::install(&cc.egui_ctx);
        let doc = model::starter();
        let mut icons = IconStore::new(theme::INTER.to_vec());
        // Warm the icon cache off the critical path a little.
        for key in ["cell_animal", "membrane_receptor", "chromatin"] {
            let _ = icons.tree(key);
        }
        let export_font = match ExportFont::new(theme::INTER) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("export font unavailable: {e}");
                None
            }
        };
        Self {
            doc,
            sel: None,
            tool: Tool::Select,
            zoom: 0.8,
            pan: Vec2::ZERO,
            need_fit: true,
            drag: Drag::None,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_key: None,
            undo_time: 0.0,
            icons,
            export_font,
            font_error: None,
            search: String::new(),
            category: None,
            tab: LibTab::Icons,
            editing_text: None,
            focus_text_field: false,
            toast: None,
            modal: None,
            new_canvas: NewCanvasDraft::default(),
            export_scale: 2,
            export_name: "figure".into(),
            save_name: "figure".into(),
            project_files: Vec::new(),
            guides: Vec::new(),
            shot: shot.map(|s| ShotState {
                path: s.path,
                done: Arc::new(AtomicBool::new(false)),
                failed: Arc::new(AtomicBool::new(false)),
                requested: false,
                started: Instant::now(),
                frames: 0,
            }),
            dirty: false,
            show_toolbar_tip: true,
        }
    }

    pub fn now(&self, ctx: &egui::Context) -> f64 {
        ctx.input(|i| i.time)
    }

    pub fn notify(&mut self, msg: impl Into<String>, now: f64) {
        self.toast = Some((msg.into(), now));
    }

    pub fn push_undo(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn change_prop(&mut self, key: &str, now: f64) {
        let stale = self.undo_key.as_deref() != Some(key) || now - self.undo_time > 1.2;
        if stale {
            self.push_undo();
            self.undo_key = Some(key.to_string());
        }
        self.undo_time = now;
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.doc.clone());
            self.doc = prev;
            self.sel = None;
            self.editing_text = None;
            self.dirty = true;
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.doc.clone());
            self.doc = next;
            self.sel = None;
            self.editing_text = None;
            self.dirty = true;
        }
    }

    pub fn selected_item(&self) -> Option<&Item> {
        self.sel.and_then(|id| self.doc.find(id))
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.sel {
            self.push_undo();
            self.doc.remove(id);
            self.sel = None;
        }
    }

    pub fn duplicate_selected(&mut self) {
        if let Some(id) = self.sel {
            if let Some(item) = self.doc.find(id).cloned() {
                self.push_undo();
                let mut copy = item;
                copy.cx += 22.0;
                copy.cy += 22.0;
                let new_id = self.doc.push(copy);
                self.sel = Some(new_id);
            }
        }
    }

    pub fn reorder_selected(&mut self, forward: bool) {
        let Some(id) = self.sel else { return };
        let Some(idx) = self.doc.items.iter().position(|i| i.id == id) else {
            return;
        };
        let target = if forward {
            (idx + 1).min(self.doc.items.len().saturating_sub(1))
        } else {
            idx.saturating_sub(1)
        };
        if target != idx {
            self.push_undo();
            let item = self.doc.items.remove(idx);
            self.doc.items.insert(target, item);
        }
    }

    pub fn load_doc(&mut self, doc: Doc) {
        self.doc = doc;
        self.sel = None;
        self.editing_text = None;
        self.need_fit = true;
        self.dirty = false;
    }

    pub fn title_text(&self) -> String {
        self.doc.title.clone()
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        if ctx.input(|i| i.key_pressed(egui::Key::Z)) {
            if cmd && shift {
                self.redo();
            } else if cmd {
                self.undo();
            }
        }
        if cmd && ctx.input(|i| i.key_pressed(egui::Key::N)) {
            self.open_new_canvas();
        }
        if cmd && ctx.input(|i| i.key_pressed(egui::Key::D)) {
            self.duplicate_selected();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            if self.editing_text.is_none() {
                self.delete_selected();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.editing_text.is_some() {
                self.editing_text = None;
            } else {
                self.sel = None;
            }
        }
        let step = if shift { 10.0 } else { 1.0 };
        let mut nudge = Vec2::ZERO;
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            nudge.x -= step;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            nudge.x += step;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            nudge.y -= step;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            nudge.y += step;
        }
        if nudge != Vec2::ZERO {
            if let Some(id) = self.sel {
                self.push_undo();
                if let Some(item) = self.doc.find_mut(id) {
                    item.cx += nudge.x;
                    item.cy += nudge.y;
                }
            }
        }

        let tool_key = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
        if tool_key(egui::Key::V) {
            self.tool = Tool::Select;
        }
        if tool_key(egui::Key::T) {
            self.tool = Tool::Text;
        }
        if tool_key(egui::Key::A) {
            self.tool = Tool::Arrow;
        }
        if tool_key(egui::Key::R) {
            self.tool = Tool::Rect;
        }
        if tool_key(egui::Key::O) {
            self.tool = Tool::Ellipse;
        }
        if tool_key(egui::Key::G) {
            self.tool = Tool::Triangle;
        }
        if tool_key(egui::Key::L) {
            self.tool = Tool::Line;
        }
        if tool_key(egui::Key::H) {
            self.tool = Tool::Pan;
        }
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .exact_size(60.0)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, 11.0, theme::ACCENT);
                    // A small DNA-ish mark: two crossed strands with rungs.
                    let a = rect.center() + Vec2::new(-8.0, -9.0);
                    let b = rect.center() + Vec2::new(-8.0, 9.0);
                    let c = rect.center() + Vec2::new(8.0, -9.0);
                    let d = rect.center() + Vec2::new(8.0, 9.0);
                    let white = Stroke::new(1.6, Color32::WHITE);
                    p.line_segment([a, d], white);
                    p.line_segment([c, b], white);
                    for t in [-0.5f32, 0.0, 0.5] {
                        let y = rect.center().y + t * 12.0;
                        p.line_segment(
                            [
                                Pos2::new(rect.center().x - 5.0, y),
                                Pos2::new(rect.center().x + 5.0, y),
                            ],
                            Stroke::new(1.2, Color32::from_white_alpha(210)),
                        );
                    }

                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new("LabCanvas")
                                .size(17.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            egui::RichText::new("Open science illustrator")
                                .size(10.0)
                                .color(theme::MUTED),
                        );
                    });

                    ui.add_space(10.0);
                    let (sep, _) = ui.allocate_exact_size(Vec2::new(1.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(sep, 0.0, theme::BORDER);
                    ui.add_space(10.0);

                    ui.add(
                        egui::TextEdit::singleline(&mut self.doc.title)
                            .font(FontId::proportional(14.0))
                            .desired_width(250.0)
                            .frame(Frame::NONE)
                            .hint_text("Figure title"),
                    );
                    ui.add_space(2.0);
                    let new_canvas = egui::Button::new(
                        egui::RichText::new("+  New canvas")
                            .size(12.0)
                            .color(theme::ACCENT),
                    )
                    .fill(theme::ACCENT_SOFT)
                    .stroke(Stroke::NONE)
                    .corner_radius(8.0);
                    if ui
                        .add(new_canvas)
                        .on_hover_text("Start over on an empty page (⌘N)")
                        .clicked()
                    {
                        self.open_new_canvas();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Templates")
                                    .size(12.0)
                                    .color(theme::SUBTLE),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Browse ready-made layouts")
                        .clicked()
                    {
                        self.modal = Some(ModalKind::Templates);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let export = egui::Button::new(
                            egui::RichText::new("  Export PNG  ")
                                .size(13.0)
                                .color(Color32::WHITE),
                        )
                        .fill(theme::ACCENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(9.0);
                        if ui.add(export).clicked() {
                            self.open_export();
                        }
                        ui.add_space(2.0);
                        let can_redo = !self.redo.is_empty();
                        let can_undo = !self.undo.is_empty();
                        if ui
                            .add_enabled(
                                can_redo,
                                egui::Button::new(egui::RichText::new("Redo").size(11.5))
                                    .frame(false),
                            )
                            .on_hover_text("Redo (⌘⇧Z)")
                            .clicked()
                        {
                            self.redo();
                        }
                        if ui
                            .add_enabled(
                                can_undo,
                                egui::Button::new(egui::RichText::new("Undo").size(11.5))
                                    .frame(false),
                            )
                            .on_hover_text("Undo (⌘Z)")
                            .clicked()
                        {
                            self.undo();
                        }
                        ui.add_space(2.0);
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Save").size(12.5))
                                    .frame(false),
                            )
                            .on_hover_text("Save the figure as a project file")
                            .clicked()
                        {
                            self.modal = Some(ModalKind::Save);
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Open").size(12.5))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.open_projects();
                            self.modal = Some(ModalKind::Open);
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("?").size(14.0)).frame(false),
                            )
                            .on_hover_text("Quick start and shortcuts")
                            .clicked()
                        {
                            self.modal = Some(ModalKind::Help);
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::bottom("status_bar")
            .exact_size(30.0)
            .frame(
                Frame::new()
                    .fill(theme::SOFT)
                    .inner_margin(Margin::symmetric(14, 0))
                    .stroke(Stroke::new(1.0, theme::BORDER_SOFT)),
            )
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let hint = if let Some(item) = self.selected_item() {
                        let extra = match &item.kind {
                            ItemKind::Icon { icon } => self
                                .icons
                                .find(icon)
                                .map(|d| d.title.to_string())
                                .unwrap_or_else(|| icon.clone()),
                            ItemKind::Text { text, .. } => {
                                format!("\u{201c}{}\u{201d}", first_line(text))
                            }
                            _ => item.type_name().to_string(),
                        };
                        format!("{} selected · {extra}", item.type_name())
                    } else {
                        self.tool.hint().to_string()
                    };
                    ui.label(egui::RichText::new(hint).size(11.0).color(theme::SUBTLE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Fit").size(11.0))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.need_fit = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("+").size(13.0)).frame(false),
                            )
                            .clicked()
                        {
                            self.zoom = (self.zoom * 1.2).min(4.0);
                        }
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                .size(11.0)
                                .color(theme::SUBTLE),
                        );
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("−").size(13.0)).frame(false),
                            )
                            .clicked()
                        {
                            self.zoom = (self.zoom / 1.2).max(0.1);
                        }
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} × {} px · {} objects",
                                self.doc.width as i32,
                                self.doc.height as i32,
                                self.doc.items.len()
                            ))
                            .size(11.0)
                            .color(theme::MUTED),
                        );
                    });
                });
            });
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((msg, at)) = self.toast.clone() else {
            return;
        };
        let now = self.now(ctx);
        let age = now - at;
        if age > 4.2 {
            self.toast = None;
            return;
        }
        let alpha = if age > 3.4 {
            ((4.2 - age) / 0.8).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(screen.center().x - 220.0, screen.bottom() - 92.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        22,
                        32,
                        48,
                        (238.0 * alpha) as u8,
                    ))
                    .corner_radius(12.0)
                    .inner_margin(Margin::symmetric(18, 11))
                    .show(ui, |ui| {
                        ui.set_max_width(440.0);
                        ui.label(
                            egui::RichText::new(msg)
                                .size(12.5)
                                .color(Color32::from_white_alpha((245.0 * alpha) as u8)),
                        );
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    fn shot_ui(&mut self, ctx: &egui::Context) {
        let Some(shot) = self.shot.as_mut() else {
            return;
        };
        shot.frames += 1;
        ctx.request_repaint();
        if shot.done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !shot.requested && shot.frames >= 120 {
            shot.requested = true;
            let path = shot.path.clone();
            let done = shot.done.clone();
            let failed = shot.failed.clone();
            ctx.request_screenshot(move |image| {
                match save_color_image(&image, &path) {
                    Ok(()) => {
                        println!("screenshot saved to {}", path.display());
                    }
                    Err(e) => {
                        eprintln!("screenshot failed: {e}");
                        failed.store(true, Ordering::SeqCst);
                    }
                }
                done.store(true, Ordering::SeqCst);
            });
        }
        if shot.started.elapsed().as_secs_f32() > 40.0 && !shot.requested {
            eprintln!("screenshot timed out before the window drew");
            std::process::exit(1);
        }
    }
}

fn first_line(s: &str) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    if line.chars().count() > 32 {
        let cut: String = line.chars().take(31).collect();
        format!("{cut}…")
    } else {
        line.to_string()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        self.top_bar(ui);
        self.status_bar(ui);
        panels::library_panel(self, ui);
        panels::inspector_panel(self, ui);
        egui::CentralPanel::no_frame()
            .frame(Frame::new().fill(theme::CANVAS_BG).inner_margin(0))
            .show(ui, |ui| {
                self.canvas_ui(ui);
            });
        dialogs::show(self, &ctx);
        self.toast_ui(&ctx);
        self.shot_ui(&ctx);
    }
}

pub fn save_color_image(image: &egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let w = image.width() as u32;
    let h = image.height() as u32;
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for px in image.pixels() {
        data.push(px.r());
        data.push(px.g());
        data.push(px.b());
        data.push(px.a());
    }
    let size =
        resvg::tiny_skia::IntSize::from_wh(w, h).ok_or_else(|| "empty screenshot".to_string())?;
    let pm = resvg::tiny_skia::Pixmap::from_vec(data, size)
        .ok_or_else(|| "bad screenshot size".to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    pm.save_png(path)
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

fn main() -> eframe::Result {
    let mut shot: Option<ShotCfg> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            if let Some(p) = args.next() {
                shot = Some(ShotCfg {
                    path: PathBuf::from(p),
                });
            }
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            shot = Some(ShotCfg {
                path: PathBuf::from(rest),
            });
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LabCanvas — open science illustrator")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([1080.0, 700.0]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let started = shot.is_some();
    let result = eframe::run_native(
        "LabCanvas",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, shot)))),
    );
    if started {
        // A screenshot run is a one-shot tool: never linger after the window closes.
        std::process::exit(match &result {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("LabCanvas failed: {e}");
                1
            }
        });
    }
    result
}
