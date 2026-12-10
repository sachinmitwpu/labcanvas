//! Modal dialogs: templates, export, save/open, credits and help.

use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, FontId, Frame, Id, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

use crate::export;
use crate::model::{self, Doc, Rgb};
use crate::{theme, App, ModalKind};

const EXPORT_DIR: &str = "exports";
const PROJECT_DIR: &str = "projects";

const CANVAS_PRESETS: &[(&str, &str, f32, f32)] = &[
    ("Slide", "16:9 widescreen", 1280.0, 720.0),
    ("Square", "Post or social image", 1080.0, 1080.0),
    ("A4 portrait", "Print-friendly page", 794.0, 1123.0),
    ("A4 landscape", "Print-friendly page", 1123.0, 794.0),
];

const CANVAS_BACKGROUNDS: &[(&str, Rgb)] = &[
    ("White", [255, 255, 255]),
    ("Warm paper", [250, 248, 242]),
    ("Cool mist", [241, 246, 252]),
];

impl App {
    pub fn open_new_canvas(&mut self) {
        self.new_canvas.title = "Untitled figure".into();
        self.modal = Some(ModalKind::NewCanvas);
    }

    pub fn open_export(&mut self) {
        self.export_name = slug(&self.doc.title);
        self.export_scale = self.export_scale.clamp(1, 3);
        self.modal = Some(ModalKind::Export);
    }

    pub fn open_projects(&mut self) {
        self.project_files = list_projects();
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(kind) = app.modal else { return };
    let resp = egui::Modal::new(Id::unique("labcanvas_modal"))
        .backdrop_color(Color32::from_black_alpha(80))
        .frame(
            Frame::new()
                .fill(theme::PANEL)
                .corner_radius(16.0)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(20))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 36,
                    spread: 0,
                    color: Color32::from_black_alpha(60),
                }),
        )
        .show(ctx, |ui| match kind {
            ModalKind::NewCanvas => new_canvas_modal(app, ui, ctx),
            ModalKind::Templates => templates_modal(app, ui, ctx),
            ModalKind::Export => export_modal(app, ui, ctx),
            ModalKind::Save => save_modal(app, ui, ctx),
            ModalKind::Open => open_modal(app, ui, ctx),
            ModalKind::Credits => credits_modal(app, ui),
            ModalKind::Help => help_modal(ui),
        });
    if resp.should_close() {
        app.modal = None;
    }
}

fn title(ui: &mut egui::Ui, heading: &str, sub: &str) {
    ui.label(
        RichText::new(heading)
            .size(19.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.label(RichText::new(sub).size(11.0).color(theme::SUBTLE));
    ui.add_space(12.0);
}

fn close_row(ui: &mut egui::Ui) -> bool {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Button::new(RichText::new("Close").size(11.5)).corner_radius(8.0))
                .clicked()
            {
                return true;
            }
            false
        })
        .inner
    })
    .inner
}

fn new_canvas_modal(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_width(604.0);
    title(
        ui,
        "New blank canvas",
        "Choose a page size and background. You can add openly licensed icons, shapes and text straight away.",
    );

    ui.label(RichText::new("Page size").size(10.0).color(theme::SUBTLE));
    ui.add_space(4.0);
    let mut chosen: Option<usize> = None;
    egui::Grid::new("new_canvas_presets")
        .num_columns(2)
        .spacing(Vec2::new(10.0, 8.0))
        .show(ui, |ui| {
            for (i, (name, desc, w, h)) in CANVAS_PRESETS.iter().enumerate() {
                if canvas_preset_card(ui, name, desc, *w, *h, app.new_canvas.preset == i) {
                    chosen = Some(i);
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
            if canvas_preset_card(
                ui,
                "Custom",
                "Set your own width and height",
                app.new_canvas.width,
                app.new_canvas.height,
                app.new_canvas.preset == 4,
            ) {
                chosen = Some(4);
            }
        });
    if let Some(i) = chosen {
        app.new_canvas.preset = i;
        if i < CANVAS_PRESETS.len() {
            let (_, _, w, h) = CANVAS_PRESETS[i];
            app.new_canvas.width = w;
            app.new_canvas.height = h;
        }
    }

    if app.new_canvas.preset == 4 {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Width").size(10.0).color(theme::SUBTLE));
            ui.add(
                egui::DragValue::new(&mut app.new_canvas.width)
                    .speed(10.0)
                    .range(240.0..=4096.0)
                    .suffix(" px"),
            );
            ui.add_space(10.0);
            ui.label(RichText::new("Height").size(10.0).color(theme::SUBTLE));
            ui.add(
                egui::DragValue::new(&mut app.new_canvas.height)
                    .speed(10.0)
                    .range(240.0..=4096.0)
                    .suffix(" px"),
            );
        });
    }

    ui.add_space(12.0);
    ui.label(RichText::new("Background").size(10.0).color(theme::SUBTLE));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        for (name, color) in CANVAS_BACKGROUNDS {
            if background_swatch(ui, name, *color, app.new_canvas.bg == *color) {
                app.new_canvas.bg = *color;
            }
        }
    });

    ui.add_space(12.0);
    ui.label(
        RichText::new("Figure title")
            .size(10.0)
            .color(theme::SUBTLE),
    );
    ui.add(
        egui::TextEdit::singleline(&mut app.new_canvas.title)
            .desired_width(f32::INFINITY)
            .hint_text("Untitled figure"),
    );
    ui.add_space(6.0);
    ui.checkbox(
        &mut app.new_canvas.grid,
        RichText::new("Show a light alignment grid").size(10.5),
    );

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let create = egui::Button::new(
            RichText::new("Create blank canvas")
                .size(12.5)
                .color(Color32::WHITE),
        )
        .fill(theme::ACCENT)
        .stroke(Stroke::NONE)
        .corner_radius(9.0)
        .min_size(Vec2::new(170.0, 34.0));
        if ui.add(create).clicked() {
            app.push_undo();
            let mut doc = Doc::blank_canvas(
                app.new_canvas.width,
                app.new_canvas.height,
                app.new_canvas.bg,
            );
            let typed = app.new_canvas.title.trim();
            if !typed.is_empty() {
                doc.title = typed.to_string();
            }
            doc.grid = app.new_canvas.grid;
            app.load_doc(doc);
            app.tab = crate::LibTab::Icons;
            app.modal = None;
            let now = app.now(ctx);
            app.notify(
                "Blank canvas ready — click an icon or press T to add text",
                now,
            );
            return;
        }
        ui.label(
            RichText::new("Everything stays editable, and ⌘Z brings the old figure back.")
                .size(9.5)
                .color(theme::MUTED),
        );
    });

    if close_row(ui) {
        app.modal = None;
    }
}

fn canvas_preset_card(
    ui: &mut egui::Ui,
    name: &str,
    desc: &str,
    page_w: f32,
    page_h: f32,
    selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(286.0, 76.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let fill = if selected {
        theme::ACCENT_SOFT
    } else if hovered {
        theme::HOVER
    } else {
        Color32::WHITE
    };
    p.rect_filled(rect, 10.0, fill);
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(
            if selected { 1.5 } else { 1.0 },
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER
            },
        ),
        StrokeKind::Inside,
    );

    let max = Vec2::new(40.0, 52.0);
    let scale = (max.x / page_w.max(1.0)).min(max.y / page_h.max(1.0));
    let pv = Vec2::new(page_w * scale, page_h * scale);
    let pv_rect = Rect::from_center_size(Pos2::new(rect.left() + 32.0, rect.center().y), pv);
    p.rect_filled(pv_rect, 2.0, Color32::WHITE);
    p.rect_stroke(
        pv_rect,
        2.0,
        Stroke::new(1.0, Color32::from_rgb(203, 212, 226)),
        StrokeKind::Inside,
    );
    let inset = pv_rect.shrink(4.0);
    if inset.width() > 8.0 && inset.height() > 10.0 {
        p.rect_filled(
            Rect::from_min_size(inset.min, Vec2::new(inset.width() * 0.55, 3.0)),
            1.0,
            theme::ACCENT.gamma_multiply(0.55),
        );
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(inset.left(), inset.top() + 8.0),
                Vec2::new(inset.width() * 0.78, 2.0),
            ),
            1.0,
            Color32::from_rgb(218, 225, 236),
        );
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(inset.left(), inset.top() + 13.0),
                Vec2::new(inset.width() * 0.62, 2.0),
            ),
            1.0,
            Color32::from_rgb(218, 225, 236),
        );
    }

    p.text(
        Pos2::new(rect.left() + 62.0, rect.top() + 16.0),
        egui::Align2::LEFT_TOP,
        name,
        FontId::proportional(12.5),
        theme::TEXT,
    );
    p.text(
        Pos2::new(rect.left() + 62.0, rect.top() + 35.0),
        egui::Align2::LEFT_TOP,
        desc,
        FontId::proportional(9.5),
        theme::SUBTLE,
    );
    p.text(
        Pos2::new(rect.left() + 62.0, rect.top() + 51.0),
        egui::Align2::LEFT_TOP,
        format!("{} × {} px", page_w.round() as i32, page_h.round() as i32),
        FontId::proportional(9.5),
        theme::MUTED,
    );

    if selected {
        let c = Pos2::new(rect.right() - 15.0, rect.top() + 15.0);
        p.circle_filled(c, 7.0, theme::ACCENT);
        p.line_segment(
            [c + Vec2::new(-3.0, 0.1), c + Vec2::new(-0.7, 2.6)],
            Stroke::new(1.5, Color32::WHITE),
        );
        p.line_segment(
            [c + Vec2::new(-0.7, 2.6), c + Vec2::new(3.2, -2.4)],
            Stroke::new(1.5, Color32::WHITE),
        );
    }

    resp.clicked()
}

fn background_swatch(ui: &mut egui::Ui, name: &str, color: Rgb, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(86.0, 42.0), Sense::click());
    let p = ui.painter();
    let chip = Rect::from_min_size(rect.min, Vec2::new(34.0, 34.0));
    p.rect_filled(chip, 8.0, theme::rgb(color));
    p.rect_stroke(
        chip,
        8.0,
        Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER
            },
        ),
        StrokeKind::Inside,
    );
    p.text(
        Pos2::new(chip.right() + 7.0, rect.top() + 5.0),
        egui::Align2::LEFT_TOP,
        name,
        FontId::proportional(9.5),
        if selected { theme::TEXT } else { theme::SUBTLE },
    );
    resp.clicked()
}

fn templates_modal(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_width(650.0);
    title(
        ui,
        "Start from a template",
        "Every element is editable. Templates use the same open icons as the library.",
    );
    let mut chosen: Option<usize> = None;
    egui::Grid::new("modal_templates")
        .num_columns(2)
        .spacing(Vec2::new(10.0, 10.0))
        .show(ui, |ui| {
            for (i, (name, desc)) in model::template_infos().iter().enumerate() {
                Frame::new()
                    .fill(theme::SOFT)
                    .corner_radius(11.0)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(280.0);
                        ui.label(RichText::new(*name).size(12.5).strong().color(theme::TEXT));
                        ui.label(RichText::new(*desc).size(10.0).color(theme::SUBTLE));
                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Use template").size(10.5))
                                    .fill(Color32::WHITE)
                                    .corner_radius(7.0),
                            )
                            .clicked()
                        {
                            chosen = Some(i);
                        }
                    });
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    if let Some(i) = chosen {
        let name = model::template_infos()[i].0;
        let doc = model::template(i);
        app.push_undo();
        app.load_doc(doc);
        app.modal = None;
        let now = app.now(ctx);
        app.notify(
            format!("Loaded the “{name}” template — edit anything you like"),
            now,
        );
        return;
    }
    if close_row(ui) {
        app.modal = None;
    }
}

fn export_modal(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_width(430.0);
    title(
        ui,
        "Export PNG",
        "Rendered offscreen at full resolution, independent of the window size.",
    );

    ui.label(RichText::new("Resolution").size(10.0).color(theme::SUBTLE));
    ui.horizontal(|ui| {
        for scale in 1..=3 {
            if theme::chip(ui, &format!("{scale}×"), app.export_scale == scale).clicked() {
                app.export_scale = scale;
            }
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "{} × {} px",
                (app.doc.width * app.export_scale as f32).round() as i32,
                (app.doc.height * app.export_scale as f32).round() as i32
            ))
            .size(10.0)
            .color(theme::MUTED),
        );
    });
    ui.add_space(8.0);

    ui.label(RichText::new("File name").size(10.0).color(theme::SUBTLE));
    ui.add(
        egui::TextEdit::singleline(&mut app.export_name)
            .desired_width(f32::INFINITY)
            .hint_text("figure"),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "Saves to {}/{}",
            EXPORT_DIR,
            export_file_name(&app.export_name, app.export_scale)
        ))
        .size(10.0)
        .color(theme::MUTED),
    );

    ui.add_space(12.0);
    if ui
        .add(
            egui::Button::new(RichText::new("Export PNG").size(12.5).color(Color32::WHITE))
                .fill(theme::ACCENT)
                .stroke(Stroke::NONE)
                .corner_radius(9.0)
                .min_size(Vec2::new(130.0, 32.0)),
        )
        .clicked()
    {
        match export_now(app) {
            Ok((path, w, h)) => {
                let now = app.now(ctx);
                app.notify(format!("Exported {w} × {h} PNG to {}", path.display()), now);
                app.modal = None;
                return;
            }
            Err(e) => {
                let now = app.now(ctx);
                app.notify(format!("Could not export: {e}"), now);
            }
        }
    }

    if close_row(ui) {
        app.modal = None;
    }
}

fn export_now(app: &mut App) -> Result<(PathBuf, u32, u32), String> {
    let Some(ef) = app.export_font.as_ref() else {
        return Err("the bundled Inter font could not be loaded".into());
    };
    let doc = app.doc.clone();
    let scale = app.export_scale.max(1) as f32;
    let path = PathBuf::from(EXPORT_DIR).join(export_file_name(&app.export_name, app.export_scale));
    let (w, h) = export::export_png(&doc, scale, &path, &mut app.icons, ef)?;
    Ok((path, w, h))
}

fn save_modal(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_width(420.0);
    title(
        ui,
        "Save project",
        "Project files are portable JSON. Keep them next to your figures.",
    );
    ui.label(RichText::new("File name").size(10.0).color(theme::SUBTLE));
    ui.add(
        egui::TextEdit::singleline(&mut app.save_name)
            .desired_width(f32::INFINITY)
            .hint_text("figure"),
    );
    let name = format!("{}.json", slug(&app.save_name));
    ui.label(
        RichText::new(format!("Saves to {PROJECT_DIR}/{name}"))
            .size(10.0)
            .color(theme::MUTED),
    );
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(
                    RichText::new("Save project")
                        .size(12.0)
                        .color(Color32::WHITE),
                )
                .fill(theme::ACCENT)
                .stroke(Stroke::NONE)
                .corner_radius(9.0)
                .min_size(Vec2::new(130.0, 30.0)),
            )
            .clicked()
        {
            let result = (|| -> Result<PathBuf, String> {
                std::fs::create_dir_all(PROJECT_DIR).map_err(|e| format!("{PROJECT_DIR}: {e}"))?;
                let path = PathBuf::from(PROJECT_DIR).join(&name);
                std::fs::write(&path, app.doc.to_json())
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(path)
            })();
            match result {
                Ok(path) => {
                    let now = app.now(ctx);
                    app.notify(format!("Saved project to {}", path.display()), now);
                    app.modal = None;
                    return;
                }
                Err(e) => {
                    let now = app.now(ctx);
                    app.notify(format!("Could not save: {e}"), now);
                }
            }
        }
        if ui
            .add(egui::Button::new(
                RichText::new("Browse saved projects").size(10.5),
            ))
            .clicked()
        {
            app.open_projects();
            app.modal = Some(ModalKind::Open);
        }
    });
    if close_row(ui) {
        app.modal = None;
    }
}

fn open_modal(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.set_width(470.0);
    title(
        ui,
        "Open a project",
        "Saved figures live in the projects folder next to the app.",
    );
    app.open_projects();
    if app.project_files.is_empty() {
        Frame::new()
            .fill(theme::SOFT)
            .corner_radius(10.0)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("No saved projects yet.")
                        .size(12.0)
                        .color(theme::SUBTLE),
                );
                ui.label(
                    RichText::new("Use the Save button to write your first .json figure.")
                        .size(10.0)
                        .color(theme::MUTED),
                );
            });
    } else {
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                let mut load: Option<PathBuf> = None;
                for path in &app.project_files {
                    Frame::new()
                        .fill(Color32::WHITE)
                        .corner_radius(9.0)
                        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(
                                        path.file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default(),
                                    )
                                    .size(11.5)
                                    .color(theme::TEXT),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(RichText::new("Open").size(10.5))
                                                    .fill(theme::ACCENT_SOFT)
                                                    .corner_radius(6.0),
                                            )
                                            .clicked()
                                        {
                                            load = Some(path.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }
                if let Some(path) = load {
                    match std::fs::read_to_string(&path).map_err(|e| e.to_string()) {
                        Ok(text) => match Doc::from_json(&text) {
                            Ok(doc) => {
                                let name = doc.title.clone();
                                app.load_doc(doc);
                                app.save_name = slug(&name);
                                app.modal = None;
                                let now = app.now(ctx);
                                app.notify(format!("Opened “{name}”"), now);
                            }
                            Err(e) => {
                                let now = app.now(ctx);
                                app.notify(
                                    format!("That file is not a LabCanvas project: {e}"),
                                    now,
                                );
                            }
                        },
                        Err(e) => {
                            let now = app.now(ctx);
                            app.notify(format!("Could not read {}: {e}", path.display()), now);
                        }
                    }
                }
            });
    }
    if close_row(ui) {
        app.modal = None;
    }
}

fn credits_modal(app: &mut App, ui: &mut egui::Ui) {
    ui.set_width(600.0);
    title(
        ui,
        "Image credits",
        "LabCanvas ships only openly licensed artwork. Thank you to the people who share their work.",
    );
    ui.horizontal(|ui| {
        icon_badge(ui, "CC0 1.0", "Public domain dedication");
        icon_badge(ui, "CC BY 4.0", "Attribution required");
        icon_badge(ui, "3 libraries", "Bioicons · Reactome · TogoTV");
        icon_badge(ui, "OFL 1.1", "Inter typeface");
    });
    ui.add_space(12.0);
    ui.label(
        RichText::new(format!(
            "{} scientific icons from three open libraries",
            crate::icon_data::ICONS.len()
        ))
        .size(12.0)
        .strong()
        .color(theme::TEXT),
    );
    ui.label(
        RichText::new(
            "CC0 artwork may be copied and remixed without attribution. CC BY 4.0 artwork stays open as long as the credit below travels with it. Every icon names its own source and licence in the library tooltip and the inspector.",
        )
        .size(10.0)
        .color(theme::SUBTLE),
    );
    ui.add_space(10.0);

    let mut by_source: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_author: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for def in crate::icon_data::ICONS {
        *by_source.entry(def.source).or_insert(0) += 1;
        *by_author.entry((def.source, def.author)).or_insert(0) += 1;
    }

    egui::Grid::new("credits_sources")
        .num_columns(3)
        .spacing(Vec2::new(14.0, 5.0))
        .show(ui, |ui| {
            ui.label(RichText::new("Source").size(9.0).strong().color(theme::MUTED));
            ui.label(RichText::new("Licence").size(9.0).strong().color(theme::MUTED));
            ui.label(RichText::new("Icons").size(9.0).strong().color(theme::MUTED));
            ui.end_row();
            for (source, count) in &by_source {
                ui.label(RichText::new(*source).size(10.5).strong().color(theme::TEXT));
                let licence = if *source == "Bioicons" {
                    "CC0 1.0"
                } else {
                    "CC BY 4.0"
                };
                ui.label(RichText::new(licence).size(10.0).color(theme::SUBTLE));
                ui.label(RichText::new(count.to_string()).size(10.0).color(theme::MUTED));
                ui.end_row();
            }
        });

    ui.add_space(8.0);
    Frame::new()
        .fill(theme::SOFT)
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.label(
                RichText::new("Required credit lines")
                    .size(9.5)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(
                    "Bioicons — bioicons.com (CC0 1.0; individual contributors listed below).",
                )
                .size(9.0)
                .color(theme::SUBTLE),
            );
            ui.label(
                RichText::new(
                    "Reactome Icon Library — reactome.org/icon-lib (CC BY 4.0), © CSHL, OICR and EBI.",
                )
                .size(9.0)
                .color(theme::SUBTLE),
            );
            ui.label(
                RichText::new(
                    "DBCLS Togo Picture Gallery — © 2016 DBCLS TogoTV / CC-BY-4.0.",
                )
                .size(9.0)
                .color(theme::SUBTLE),
            );
        });
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .id_salt("credits_authors")
        .max_height(190.0)
        .show(ui, |ui| {
            egui::Grid::new("credits_authors_grid")
                .num_columns(3)
                .spacing(Vec2::new(20.0, 4.0))
                .show(ui, |ui| {
                    for ((source, author), count) in &by_author {
                        ui.label(RichText::new(*author).size(10.0).color(theme::TEXT));
                        ui.label(RichText::new(*source).size(9.0).color(theme::MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{count} icons"))
                                    .size(9.0)
                                    .color(theme::MUTED),
                            );
                        });
                        ui.end_row();
                    }
                });
        });

    ui.add_space(8.0);
    ui.separator();
    ui.label(
        RichText::new(
            "Typeface: Inter by Rasmus Andersson (SIL Open Font License 1.1). SVG rendering: resvg. UI: egui and eframe. Built with Rust.",
        )
        .size(9.5)
        .color(theme::MUTED),
    );
    if close_row(ui) {
        app.modal = None;
    }
}

fn icon_badge(ui: &mut egui::Ui, heading: &str, sub: &str) {
    Frame::new()
        .fill(theme::SOFT)
        .corner_radius(9.0)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.label(
                RichText::new(heading)
                    .size(12.0)
                    .strong()
                    .color(theme::ACCENT),
            );
            ui.label(RichText::new(sub).size(9.0).color(theme::SUBTLE));
        });
}

fn help_modal(ui: &mut egui::Ui) {
    ui.set_width(560.0);
    title(
        ui,
        "Quick start",
        "A short tour of the editor. Nothing here is destructive — undo with ⌘Z.",
    );
    let steps = [
        ("1", "Pick an icon", "Browse the library, search for a cell or a protein and click a tile to drop it on the figure."),
        ("2", "Arrange the story", "Drag to move, use the corner handles to resize, and the round handle above to rotate."),
        ("3", "Add connectors", "Choose the arrow tool and drag between two ideas. Bow it in the inspector."),
        ("4", "Explain it", "Use the text tool for labels and captions. Text stays upright for readability."),
        ("5", "Export", "Export a 1×, 2× or 3× PNG. The export is rendered offscreen at full resolution."),
    ];
    for (num, head, body) in steps {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(r.center(), 11.0, theme::ACCENT_SOFT);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                num,
                FontId::proportional(10.5),
                theme::ACCENT,
            );
            ui.vertical(|ui| {
                ui.label(RichText::new(head).size(11.5).strong().color(theme::TEXT));
                ui.label(RichText::new(body).size(10.0).color(theme::SUBTLE));
            });
        });
        ui.add_space(5.0);
    }
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(4.0);
    egui::Grid::new("help_shortcuts")
        .num_columns(2)
        .spacing(Vec2::new(18.0, 4.0))
        .show(ui, |ui| {
            for (keys, what) in [
                ("⌘N", "Start a new blank canvas"),
                (
                    "V · T · A · R · O · L · H",
                    "Select, text, arrow, rect, ellipse, line, pan",
                ),
                ("⌘Z / ⌘⇧Z", "Undo and redo"),
                ("⌘D", "Duplicate the selection"),
                ("Delete", "Remove the selection"),
                ("Arrow keys", "Nudge by 1 px (Shift for 10 px)"),
                ("Scroll", "Zoom around the pointer"),
                ("Shift + scroll", "Pan sideways"),
                ("Esc", "Finish text or deselect"),
            ] {
                ui.label(RichText::new(keys).size(10.0).strong().color(theme::TEXT));
                ui.label(RichText::new(what).size(10.0).color(theme::SUBTLE));
                ui.end_row();
            }
        });
}

fn list_projects() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(PROJECT_DIR) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn export_file_name(name: &str, scale: u32) -> String {
    let base = slug(name);
    if scale > 1 {
        format!("{base}@{scale}x.png")
    } else {
        format!("{base}.png")
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "figure".into()
    } else {
        trimmed
    }
}

#[allow(dead_code)]
fn hairline(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::BORDER);
    ui.painter()
        .rect_stroke(r, 0.0, Stroke::NONE, StrokeKind::Inside);
}
