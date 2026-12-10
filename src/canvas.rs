//! The figure canvas: drawing, hit-testing and direct manipulation.

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Margin, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use egui::epaint::{Mesh, Vertex};

use crate::model::{self, Align, ArrowHeads, Item, ItemKind, ShapeKind};
use crate::{theme, App, CreateKind, Drag, Guide, Tool};

const HANDLE_R: f32 = 4.0;
const HANDLE_GRAB: f32 = 9.0;
const ROTATE_OFFSET: f32 = 28.0;

#[derive(Clone, Copy, Debug)]
enum Hit {
    Resize(usize),
    Rotate,
    End(usize),
}

fn view_origin(app: &App, rect: Rect) -> Pos2 {
    rect.center() + app.pan - Vec2::new(app.doc.width, app.doc.height) * (0.5 * app.zoom)
}

fn to_screen(app: &App, rect: Rect, x: f32, y: f32) -> Pos2 {
    let o = view_origin(app, rect);
    Pos2::new(o.x + x * app.zoom, o.y + y * app.zoom)
}

fn to_world(app: &App, rect: Rect, p: Pos2) -> (f32, f32) {
    let o = view_origin(app, rect);
    ((p.x - o.x) / app.zoom, (p.y - o.y) / app.zoom)
}

fn with_alpha(c: [u8; 3], opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c[0],
        c[1],
        c[2],
        (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn tint(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn star_points(hw: f32, hh: f32) -> Vec<(f32, f32)> {
    vec![(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
}

fn rounded_points(hw: f32, hh: f32, r: f32) -> Vec<(f32, f32)> {
    let r = r.min(hw).min(hh).max(0.0);
    if r <= 0.4 {
        return star_points(hw, hh);
    }
    let mut pts = Vec::new();
    let arcs = [
        (
            -hw + r,
            -hh + r,
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
        ),
        (
            hw - r,
            -hh + r,
            1.5 * std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        ),
        (hw - r, hh - r, 0.0, 0.5 * std::f32::consts::PI),
        (
            -hw + r,
            hh - r,
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
        ),
    ];
    for (cx, cy, a0, a1) in arcs {
        for i in 0..=8 {
            let a = a0 + (a1 - a0) * (i as f32 / 8.0);
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

fn ellipse_points(hw: f32, hh: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(56);
    let n = 52;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        pts.push((hw * a.cos(), hh * a.sin()));
    }
    pts
}

fn triangle_points(hw: f32, hh: f32) -> Vec<(f32, f32)> {
    vec![(-hw, hh), (hw, hh), (0.0, -hh)]
}

fn quad_point(p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0,
        u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1,
    )
}

/// Where the floating tool strip sits, so canvas input can ignore presses on it.
fn toolbar_rect(canvas: Rect) -> Rect {
    let buttons = 8.0 * 34.0 + 7.0 * 3.0;
    let extras = 56.0;
    let height = buttons + extras + 22.0;
    let min = Pos2::new(canvas.left() + 16.0, canvas.center().y - height * 0.5);
    Rect::from_min_size(min, Vec2::new(46.0, height))
}

impl App {
    pub fn fit_view(&mut self, rect: Rect) {
        let zx = (rect.width() - 150.0) / self.doc.width.max(1.0);
        let zy = (rect.height() - 130.0) / self.doc.height.max(1.0);
        self.zoom = zx.min(zy).clamp(0.08, 1.6);
        self.pan = Vec2::ZERO;
        self.need_fit = false;
    }

    pub fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        if self.need_fit {
            self.fit_view(rect);
        }
        let ctx = ui.ctx().clone();
        let editing_rect = self.text_editor(&ctx, rect);
        let response = ui.interact(rect, Id::unique("canvas_surface"), Sense::click_and_drag());
        self.canvas_input(ui, rect, &response, editing_rect);
        self.measure_texts(&ctx);
        let painter = ui.painter().with_clip_rect(rect);
        self.paint_canvas(&painter, rect, &ctx);
        self.toolbar(&ctx, rect);
    }

    fn measure_texts(&mut self, ctx: &egui::Context) {
        let zoom = self.zoom.max(0.05);
        for item in &mut self.doc.items {
            if let ItemKind::Text {
                text, size, color, ..
            } = &mut item.kind
            {
                let px = (*size * zoom).max(4.0);
                let galley = ctx.fonts_mut(|f| {
                    f.layout_no_wrap(
                        text.clone(),
                        FontId::proportional(px),
                        Color32::from_rgb(color[0], color[1], color[2]),
                    )
                });
                item.w = (galley.size().x / zoom).max(6.0);
                item.h = (galley.size().y / zoom).max(*size * 0.7);
            }
        }
    }

    fn text_editor(&mut self, ctx: &egui::Context, canvas: Rect) -> Option<Rect> {
        let id = self.editing_text?;
        let Some(item) = self.doc.find(id).cloned() else {
            self.editing_text = None;
            return None;
        };
        let ItemKind::Text {
            text,
            size,
            color,
            align,
        } = item.kind.clone()
        else {
            self.editing_text = None;
            return None;
        };
        let mut txt = text.clone();
        let origin = view_origin(self, canvas);
        let zoom = self.zoom;
        let left = match align {
            Align::Left => item.cx,
            Align::Center => item.cx - item.w * 0.5,
            Align::Right => item.cx - item.w,
        };
        let screen = Pos2::new(origin.x + left * zoom, origin.y + item.cy * zoom);
        let width = (item.w * zoom).max(190.0) + 36.0;
        let top = screen.y - item.h * zoom * 0.5 - 12.0;
        let mut commit = false;

        let area = egui::Area::new(Id::unique("text_editor"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(screen.x - 12.0, top));

        let shown = area.show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::PANEL)
                .corner_radius(10.0)
                .stroke(Stroke::new(1.0, theme::ACCENT))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(28),
                })
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(width);
                    let te = egui::TextEdit::multiline(&mut txt)
                        .font(FontId::proportional((size * zoom).clamp(9.0, 72.0)))
                        .text_color(with_alpha(color, 1.0))
                        .desired_width(width)
                        .desired_rows(1)
                        .frame(egui::Frame::NONE)
                        .margin(Margin::same(0));
                    let r = ui.add(te);
                    if self.focus_text_field {
                        r.request_focus();
                        self.focus_text_field = false;
                    }
                    ui.label(
                        egui::RichText::new("Enter for a new line · Esc or click away to finish")
                            .size(9.5)
                            .color(theme::MUTED),
                    );
                })
        });
        let rect_out = shown.response.rect;

        if txt != text {
            if let Some(item) = self.doc.find_mut(id) {
                if let ItemKind::Text { text, .. } = &mut item.kind {
                    *text = txt;
                }
            }
            self.dirty = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            commit = true;
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if !rect_out.contains(p) {
                    commit = true;
                }
            }
        }
        if commit {
            self.editing_text = None;
        }
        Some(rect_out)
    }

    fn canvas_input(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        resp: &egui::Response,
        editor: Option<Rect>,
    ) {
        let ctx = ui.ctx().clone();
        let pos = ctx.input(|i| i.pointer.interact_pos());
        let pressed = ctx.input(|i| i.pointer.primary_pressed());
        let down = ctx.input(|i| i.pointer.primary_down());
        let released = ctx.input(|i| i.pointer.primary_released());
        let shift = ctx.input(|i| i.modifiers.shift);
        let toolbar = toolbar_rect(rect);
        let allowed = resp.hovered()
            && pos.map_or(false, |p| {
                !toolbar.contains(p) && editor.map_or(true, |r| !r.contains(p))
            });

        if allowed {
            let (sx, sy, pinch) = ctx.input(|i| {
                (
                    i.smooth_scroll_delta.x,
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                )
            });
            if (pinch - 1.0).abs() > 0.001 || sy.abs() > 0.4 {
                if shift && (pinch - 1.0).abs() < 0.001 {
                    self.pan.x += sy;
                } else if let Some(p) = pos {
                    let factor = if (pinch - 1.0).abs() > 0.001 {
                        pinch
                    } else {
                        (sy * 0.0022).exp()
                    };
                    let new_zoom = (self.zoom * factor).clamp(0.08, 5.0);
                    if (new_zoom - self.zoom).abs() > 0.0001 {
                        let (wx, wy) = to_world(self, rect, p);
                        self.zoom = new_zoom;
                        let o = view_origin(self, rect);
                        let target = Pos2::new(o.x + wx * self.zoom, o.y + wy * self.zoom);
                        self.pan += p - target;
                    }
                }
            }
            if sx.abs() > 0.4 && shift {
                self.pan.x += sx;
            }
        }

        if pressed && allowed && editor.is_none() {
            let p = pos.unwrap();
            if self.tool == Tool::Text {
                let (wx, wy) = to_world(self, rect, p);
                self.push_undo();
                let mut item = Item::text("Text label", wx, wy, 24.0, model::NAVY, Align::Center);
                item.w = 160.0;
                let id = self.doc.push(item);
                self.sel = Some(id);
                self.editing_text = Some(id);
                self.focus_text_field = true;
                self.tool = Tool::Select;
                self.drag = Drag::None;
                self.dirty = true;
                return;
            }
            if self.tool == Tool::Pan {
                self.drag = Drag::Pan { last: p };
                return;
            }
            if self.tool == Tool::Select {
                if let Some(id) = self.sel {
                    if let Some(hit) = self.handle_hit(rect, id, p) {
                        if let Some(item) = self.doc.find(id).cloned() {
                            self.drag = match hit {
                                Hit::Rotate => {
                                    let c = to_screen(self, rect, item.cx, item.cy);
                                    Drag::Rotate {
                                        id,
                                        center: (item.cx, item.cy),
                                        start_angle: (p.y - c.y).atan2(p.x - c.x),
                                        start_rot: item.rot,
                                        pushed: false,
                                    }
                                }
                                Hit::Resize(h) => Drag::Resize {
                                    id,
                                    handle: h,
                                    start: item,
                                    pushed: false,
                                },
                                Hit::End(end) => {
                                    let half = item.w * 0.5;
                                    let local = if end == 0 { (half, 0.0) } else { (-half, 0.0) };
                                    Drag::ArrowEnd {
                                        id,
                                        end,
                                        other: item.local_to_world(local.0, local.1),
                                        pushed: false,
                                    }
                                }
                            };
                            return;
                        }
                    }
                }
                let (wx, wy) = to_world(self, rect, p);
                if let Some(item) = self.doc.items.iter().rev().find(|i| i.hit(wx, wy)).cloned() {
                    self.sel = Some(item.id);
                    if resp.double_clicked() && item.is_text() {
                        self.editing_text = Some(item.id);
                        self.focus_text_field = true;
                        self.drag = Drag::None;
                        return;
                    }
                    self.drag = Drag::Move {
                        id: item.id,
                        grab: (wx, wy),
                        start: (item.cx, item.cy),
                        pushed: false,
                    };
                } else {
                    self.sel = None;
                    self.drag = Drag::Pan { last: p };
                }
                return;
            }

            let (wx, wy) = to_world(self, rect, p);
            self.push_undo();
            let (kind, item) = match self.tool {
                Tool::Rect => (
                    CreateKind::Rect,
                    Item::shape(ShapeKind::Rect, wx, wy, 2.0, 2.0, model::SOFT_BLUE),
                ),
                Tool::Ellipse => (
                    CreateKind::Ellipse,
                    Item::shape(ShapeKind::Ellipse, wx, wy, 2.0, 2.0, model::SOFT_BLUE),
                ),
                Tool::Triangle => (
                    CreateKind::Triangle,
                    Item::shape(ShapeKind::Triangle, wx, wy, 2.0, 2.0, model::SOFT_BLUE),
                ),
                Tool::Line => (
                    CreateKind::Line,
                    Item::shape(ShapeKind::Line, wx, wy, 2.0, 2.0, model::NAVY),
                ),
                Tool::Arrow => (
                    CreateKind::Arrow,
                    Item::arrow(wx, wy, 2.0, 0.0, model::ACCENT, 3.5),
                ),
                _ => (
                    CreateKind::Rect,
                    Item::shape(ShapeKind::Rect, wx, wy, 2.0, 2.0, model::SOFT_BLUE),
                ),
            };
            let id = self.doc.push(item);
            self.sel = Some(id);
            self.drag = Drag::Create {
                id,
                start: (wx, wy),
                shape: kind,
            };
            self.dirty = true;
        }

        if down {
            let drag = self.drag.clone();
            match drag {
                Drag::Pan { last } => {
                    if let Some(p) = pos {
                        self.pan += p - last;
                        self.drag = Drag::Pan { last: p };
                    }
                }
                Drag::Move {
                    id,
                    grab,
                    start,
                    pushed,
                } => {
                    if let Some(p) = pos {
                        let (wx, wy) = to_world(self, rect, p);
                        let dx = wx - grab.0;
                        let dy = wy - grab.1;
                        let mut pushed_now = pushed;
                        if !pushed_now && (dx * dx + dy * dy).sqrt() > 1.5 {
                            self.push_undo();
                            pushed_now = true;
                        }
                        let (cx, cy) = self.snap_position(id, start.0 + dx, start.1 + dy);
                        if let Some(item) = self.doc.find_mut(id) {
                            item.cx = cx;
                            item.cy = cy;
                        }
                        self.drag = Drag::Move {
                            id,
                            grab,
                            start,
                            pushed: pushed_now,
                        };
                    }
                }
                Drag::Resize {
                    id,
                    handle,
                    start,
                    pushed,
                } => {
                    if let Some(p) = pos {
                        let (wx, wy) = to_world(self, rect, p);
                        if let Some((cx, cy, w, h, font)) = resize_geom(&start, handle, wx, wy) {
                            let mut pushed_now = pushed;
                            if !pushed_now {
                                self.push_undo();
                                pushed_now = true;
                            }
                            if let Some(item) = self.doc.find_mut(id) {
                                item.cx = cx;
                                item.cy = cy;
                                item.w = w;
                                item.h = h;
                                if let ItemKind::Text { size, .. } = &mut item.kind {
                                    *size = (font * *size).clamp(6.0, 220.0);
                                }
                            }
                            self.drag = Drag::Resize {
                                id,
                                handle,
                                start,
                                pushed: pushed_now,
                            };
                        }
                    }
                }
                Drag::Rotate {
                    id,
                    center,
                    start_angle,
                    start_rot,
                    pushed,
                } => {
                    if let Some(p) = pos {
                        let c = to_screen(self, rect, center.0, center.1);
                        let mut ang = (p.y - c.y).atan2(p.x - c.x);
                        if shift {
                            let step = 15f32.to_radians();
                            ang = (ang / step).round() * step;
                        }
                        let mut deg = start_rot + (ang - start_angle).to_degrees();
                        while deg > 180.0 {
                            deg -= 360.0;
                        }
                        while deg <= -180.0 {
                            deg += 360.0;
                        }
                        let mut pushed_now = pushed;
                        if !pushed_now {
                            self.push_undo();
                            pushed_now = true;
                        }
                        if let Some(item) = self.doc.find_mut(id) {
                            item.rot = deg;
                        }
                        self.drag = Drag::Rotate {
                            id,
                            center,
                            start_angle,
                            start_rot,
                            pushed: pushed_now,
                        };
                    }
                }
                Drag::ArrowEnd {
                    id,
                    end,
                    other,
                    pushed,
                } => {
                    if let Some(p) = pos {
                        let (wx, wy) = to_world(self, rect, p);
                        let dx = wx - other.0;
                        let dy = wy - other.1;
                        let len = (dx * dx + dy * dy).sqrt().max(8.0);
                        let cx = (wx + other.0) * 0.5;
                        let cy = (wy + other.1) * 0.5;
                        let rot = dy.atan2(dx).to_degrees();
                        let mut pushed_now = pushed;
                        if !pushed_now {
                            self.push_undo();
                            pushed_now = true;
                        }
                        if let Some(item) = self.doc.find_mut(id) {
                            item.cx = cx;
                            item.cy = cy;
                            item.w = len;
                            item.rot = rot;
                        }
                        self.drag = Drag::ArrowEnd {
                            id,
                            end,
                            other,
                            pushed: pushed_now,
                        };
                    }
                }
                Drag::Create { id, start, shape } => {
                    if let Some(p) = pos {
                        let (wx, wy) = to_world(self, rect, p);
                        let dx = wx - start.0;
                        let dy = wy - start.1;
                        if let Some(item) = self.doc.find_mut(id) {
                            match shape {
                                CreateKind::Line | CreateKind::Arrow => {
                                    item.cx = start.0 + dx * 0.5;
                                    item.cy = start.1 + dy * 0.5;
                                    item.w = (dx * dx + dy * dy).sqrt().max(2.0);
                                    item.rot = dy.atan2(dx).to_degrees();
                                    item.h = 0.0;
                                }
                                _ => {
                                    item.cx = start.0 + dx * 0.5;
                                    item.cy = start.1 + dy * 0.5;
                                    item.w = dx.abs().max(2.0);
                                    item.h = dy.abs().max(2.0);
                                    item.rot = 0.0;
                                }
                            }
                        }
                    }
                }
                Drag::None => {}
            }
        }

        if released {
            if let Drag::Create { id, start, shape } = self.drag.clone() {
                if let Some(item) = self.doc.find_mut(id) {
                    if item.w < 6.0 || (item.h < 6.0 && !item.is_arrow()) {
                        match shape {
                            CreateKind::Line | CreateKind::Arrow => {
                                item.cx = start.0 + 64.0;
                                item.w = 128.0;
                                item.rot = 0.0;
                            }
                            _ => {
                                item.cz_default(start);
                            }
                        }
                    }
                }
            }
            self.guides.clear();
            self.drag = Drag::None;
            self.dirty = true;
        } else if !down {
            self.guides.clear();
        }

        match self.tool {
            Tool::Pan => ctx.set_cursor_icon(egui::CursorIcon::Grab),
            Tool::Select => {
                if allowed {
                    ctx.set_cursor_icon(egui::CursorIcon::Default);
                }
            }
            _ => {
                if allowed {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
        }
    }

    fn handle_hit(&self, rect: Rect, id: u64, p: Pos2) -> Option<Hit> {
        let item = self.doc.find(id)?;
        let hw = item.w * 0.5;
        let hh = if item.is_arrow() { 8.0 } else { item.h * 0.5 };
        if item.is_arrow() {
            for (i, local) in [(-hw, 0.0), (hw, 0.0)].iter().enumerate() {
                let (wx, wy) = item.local_to_world(local.0, local.1);
                let sp = to_screen(self, rect, wx, wy);
                if sp.distance(p) <= HANDLE_GRAB + 2.0 {
                    return Some(Hit::End(i));
                }
            }
        }
        let local = [
            (-hw, -hh),
            (hw, -hh),
            (hw, hh),
            (-hw, hh),
            (0.0, -hh),
            (hw, 0.0),
            (0.0, hh),
            (-hw, 0.0),
        ];
        for (i, l) in local.iter().enumerate() {
            let (wx, wy) = item.local_to_world(l.0, l.1);
            let sp = to_screen(self, rect, wx, wy);
            if sp.distance(p) <= HANDLE_GRAB {
                return Some(Hit::Resize(i));
            }
        }
        let top = item.local_to_world(0.0, -hh);
        let center = (item.cx, item.cy);
        let dir = Vec2::new(top.0 - center.0, top.1 - center.1);
        let len = dir.length().max(0.001);
        let sp = to_screen(self, rect, top.0, top.1)
            + Vec2::new(dir.x / len, dir.y / len) * ROTATE_OFFSET;
        if sp.distance(p) <= HANDLE_GRAB + 1.0 {
            return Some(Hit::Rotate);
        }
        None
    }

    fn snap_position(&mut self, id: u64, cx: f32, cy: f32) -> (f32, f32) {
        self.guides.clear();
        if !self.doc.snap {
            return (cx, cy);
        }
        let grid = 8.0;
        let mut cx = (cx / grid).round() * grid;
        let mut cy = (cy / grid).round() * grid;
        let tol = 7.0 / self.zoom.max(0.2);
        let Some(item) = self.doc.find(id).cloned() else {
            return (cx, cy);
        };
        let hw = item.w * 0.5;
        let hh = if item.is_arrow() { 4.0 } else { item.h * 0.5 };
        let mut vt: Vec<f32> = vec![
            self.doc.width * 0.5,
            self.doc.width / 3.0,
            self.doc.width * 2.0 / 3.0,
        ];
        let mut ht: Vec<f32> = vec![
            self.doc.height * 0.5,
            self.doc.height / 3.0,
            self.doc.height * 2.0 / 3.0,
        ];
        for other in &self.doc.items {
            if other.id == id {
                continue;
            }
            vt.push(other.cx);
            vt.push(other.cx - other.w * 0.5);
            vt.push(other.cx + other.w * 0.5);
            ht.push(other.cy);
            ht.push(other.cy - other.h * 0.5);
            ht.push(other.cy + other.h * 0.5);
        }
        let xs = [cx - hw, cx, cx + hw];
        let ys = [cy - hh, cy, cy + hh];
        let mut best_x: Option<(f32, f32, f32)> = None;
        for x in xs {
            for t in &vt {
                let d = t - x;
                if d.abs() <= tol && best_x.map_or(true, |(bd, _, _)| d.abs() < bd.abs()) {
                    best_x = Some((d, cx + d, *t));
                }
            }
        }
        if let Some((_, ncx, t)) = best_x {
            cx = ncx;
            self.guides.push(Guide {
                vertical: true,
                pos: t,
            });
        }
        let mut best_y: Option<(f32, f32, f32)> = None;
        for y in ys {
            for t in &ht {
                let d = t - y;
                if d.abs() <= tol && best_y.map_or(true, |(bd, _, _)| d.abs() < bd.abs()) {
                    best_y = Some((d, cy + d, *t));
                }
            }
        }
        if let Some((_, ncy, t)) = best_y {
            cy = ncy;
            self.guides.push(Guide {
                vertical: false,
                pos: t,
            });
        }
        (cx, cy)
    }

    fn paint_canvas(&mut self, painter: &egui::Painter, rect: Rect, ctx: &egui::Context) {
        // Dot paper behind the artboard.
        let art = Rect::from_min_size(
            view_origin(self, rect),
            Vec2::new(self.doc.width, self.doc.height) * self.zoom,
        );
        let mut step = 24.0 * self.zoom;
        while step < 13.0 {
            step *= 2.0;
        }
        let dot = Color32::from_rgb(206, 214, 227);
        let ox = (art.left() - rect.left()).rem_euclid(step);
        let oy = (art.top() - rect.top()).rem_euclid(step);
        let mut y = rect.top() + oy;
        while y < rect.bottom() {
            let mut x = rect.left() + ox;
            while x < rect.right() {
                painter.circle_filled(Pos2::new(x, y), 0.9, dot);
                x += step;
            }
            y += step;
        }

        // Artboard with a soft drop shadow.
        let shadow = Color32::from_black_alpha(16);
        painter.rect_filled(
            art.translate(Vec2::new(0.0, 10.0)).expand(6.0),
            12.0,
            Color32::from_black_alpha(6),
        );
        painter.rect_filled(art.translate(Vec2::new(0.0, 5.0)), 8.0, shadow);
        painter.rect_filled(art, 6.0, theme::rgb(self.doc.bg));
        painter.rect_stroke(
            art,
            6.0,
            Stroke::new(1.0, Color32::from_rgb(215, 222, 234)),
            StrokeKind::Inside,
        );

        if self.doc.grid {
            let grid_color = Color32::from_rgba_unmultiplied(46, 107, 246, 18);
            let mut gx = art.left() + 32.0 * self.zoom;
            while gx < art.right() {
                painter.line_segment(
                    [Pos2::new(gx, art.top()), Pos2::new(gx, art.bottom())],
                    Stroke::new(1.0, grid_color),
                );
                gx += 32.0 * self.zoom;
            }
            let mut gy = art.top() + 32.0 * self.zoom;
            while gy < art.bottom() {
                painter.line_segment(
                    [Pos2::new(art.left(), gy), Pos2::new(art.right(), gy)],
                    Stroke::new(1.0, grid_color),
                );
                gy += 32.0 * self.zoom;
            }
        }

        if self.doc.items.is_empty() {
            let c = art.center();
            let icon_c = c - Vec2::new(0.0, 30.0);
            painter.circle_filled(icon_c, 23.0, theme::ACCENT_SOFT);
            painter.circle_stroke(
                icon_c,
                23.0,
                Stroke::new(1.0, Color32::from_rgb(199, 216, 250)),
            );
            let plus = Stroke::new(2.0, theme::ACCENT);
            painter.line_segment(
                [icon_c + Vec2::new(-8.0, 0.0), icon_c + Vec2::new(8.0, 0.0)],
                plus,
            );
            painter.line_segment(
                [icon_c + Vec2::new(0.0, -8.0), icon_c + Vec2::new(0.0, 8.0)],
                plus,
            );
            painter.text(
                c + Vec2::new(0.0, 4.0),
                Align2::CENTER_TOP,
                "Blank canvas",
                FontId::proportional(16.0),
                Color32::from_rgb(99, 114, 136),
            );
            painter.text(
                c + Vec2::new(0.0, 25.0),
                Align2::CENTER_TOP,
                "Click an icon in the library, or press T to add a label",
                FontId::proportional(11.0),
                Color32::from_rgb(150, 161, 177),
            );
        }

        let clip = painter.with_clip_rect(art.intersect(rect));
        let zoom = self.zoom;
        let origin = view_origin(self, rect);
        let place = |x: f32, y: f32| Pos2::new(origin.x + x * zoom, origin.y + y * zoom);

        for item in &self.doc.items {
            if item.opacity <= 0.002 {
                continue;
            }
            if self.editing_text == Some(item.id) {
                continue;
            }
            match item.kind.clone() {
                ItemKind::Icon { icon } => {
                    let px = (item.w.max(item.h) * zoom * 1.2).clamp(32.0, 1024.0);
                    if let Some(tex) = self.icons.texture(ctx, &icon, px) {
                        let hw = item.w * 0.5;
                        let hh = item.h * 0.5;
                        let (s, c) = item.rot.to_radians().sin_cos();
                        let local = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
                        let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                        let mut mesh = Mesh::with_texture(tex.id());
                        for i in 0..4 {
                            let (x, y) = local[i];
                            let wx = item.cx + x * c - y * s;
                            let wy = item.cy + x * s + y * c;
                            mesh.vertices.push(Vertex {
                                pos: place(wx, wy),
                                uv: Pos2::new(uv[i].0, uv[i].1),
                                color: tint(item.opacity),
                            });
                        }
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(0, 2, 3);
                        clip.add(Shape::mesh(mesh));
                    }
                }
                ItemKind::Text {
                    text,
                    size,
                    color,
                    align,
                } => {
                    if text.is_empty() {
                        continue;
                    }
                    let galley = ctx.fonts_mut(|f| {
                        f.layout_no_wrap(
                            text.clone(),
                            FontId::proportional((size * zoom).max(4.0)),
                            with_alpha(color, item.opacity),
                        )
                    });
                    let anchor = place(item.cx, item.cy);
                    let left = match align {
                        Align::Left => anchor.x,
                        Align::Center => anchor.x - galley.size().x * 0.5,
                        Align::Right => anchor.x - galley.size().x,
                    };
                    let top = anchor.y - galley.size().y * 0.5;
                    let fade = if item.opacity < 0.999 {
                        Some(galley.clone())
                    } else {
                        None
                    };
                    if let Some(g) = fade {
                        let pos = Pos2::new(left, top);
                        clip.galley_with_override_text_color(
                            pos,
                            g,
                            with_alpha(color, item.opacity),
                        );
                    } else {
                        clip.galley(Pos2::new(left, top), galley, with_alpha(color, 1.0));
                    }
                }
                ItemKind::Shape {
                    shape,
                    fill,
                    stroke,
                    stroke_width,
                    radius,
                } => {
                    let hw = item.w * 0.5;
                    let hh = item.h * 0.5;
                    if shape == ShapeKind::Line {
                        let (s, c) = item.rot.to_radians().sin_cos();
                        let p0 = (-hw, 0.0);
                        let p1 = (hw, 0.0);
                        let a = place(item.cx + p0.0 * c - p0.1 * s, item.cy + p0.0 * s + p0.1 * c);
                        let b = place(item.cx + p1.0 * c - p1.1 * s, item.cy + p1.0 * s + p1.1 * c);
                        clip.line_segment(
                            [a, b],
                            Stroke::new(
                                (stroke_width * zoom).max(0.8),
                                with_alpha(fill, item.opacity),
                            ),
                        );
                        continue;
                    }
                    let local = match shape {
                        ShapeKind::Rect => rounded_points(hw, hh, radius),
                        ShapeKind::Ellipse => ellipse_points(hw, hh),
                        ShapeKind::Triangle => triangle_points(hw, hh),
                        ShapeKind::Line => unreachable!(),
                    };
                    let mut pts = Vec::with_capacity(local.len());
                    for (x, y) in local {
                        let (wx, wy) = item.local_to_world(x, y);
                        pts.push(place(wx, wy));
                    }
                    if pts.len() >= 3 {
                        let stroke_style = stroke
                            .map(|sc| {
                                Stroke::new(
                                    (stroke_width * zoom).max(1.0),
                                    with_alpha(sc, item.opacity),
                                )
                            })
                            .unwrap_or(Stroke::NONE);
                        clip.add(Shape::convex_polygon(
                            pts.clone(),
                            with_alpha(fill, item.opacity),
                            stroke_style,
                        ));
                    }
                }
                ItemKind::Arrow {
                    color,
                    width,
                    heads,
                    dashed,
                    curve,
                } => {
                    let half = item.w * 0.5;
                    let ctrl = (0.0, -2.0 * curve * item.w);
                    let head_len = (width * 3.2).clamp(9.0, 30.0);
                    let head_half = (width * 1.45).clamp(4.5, 13.0);
                    let trim = (head_len * 0.8) / item.w.max(1.0);
                    let t_start = if heads == ArrowHeads::Both { trim } else { 0.0 };
                    let t_end = 1.0 - trim;
                    let mut pts = Vec::with_capacity(30);
                    for i in 0..=28 {
                        let t = t_start + (t_end - t_start) * (i as f32 / 28.0);
                        let (x, y) = quad_point((-half, 0.0), ctrl, (half, 0.0), t);
                        let (wx, wy) = item.local_to_world(x, y);
                        pts.push(place(wx, wy));
                    }
                    let stroke =
                        Stroke::new((width * zoom).max(1.0), with_alpha(color, item.opacity));
                    if dashed {
                        let dash = (width * 3.0).max(5.0) * zoom * 0.6;
                        let gap = (width * 2.2).max(4.0) * zoom * 0.6;
                        clip.extend(Shape::dashed_line(&pts, stroke, dash, gap));
                    } else {
                        clip.add(Shape::line(pts, stroke));
                    }
                    let head = |at_t: f32, tangent: (f32, f32)| {
                        let n = (tangent.0 * tangent.0 + tangent.1 * tangent.1)
                            .sqrt()
                            .max(0.001);
                        let dir = (tangent.0 / n, tangent.1 / n);
                        let tip = quad_point((-half, 0.0), ctrl, (half, 0.0), at_t);
                        let base = (tip.0 - dir.0 * head_len, tip.1 - dir.1 * head_len);
                        let perp = (-dir.1, dir.0);
                        let a = (base.0 + perp.0 * head_half, base.1 + perp.1 * head_half);
                        let b = (base.0 - perp.0 * head_half, base.1 - perp.1 * head_half);
                        let mut tri = Vec::with_capacity(3);
                        for (x, y) in [tip, a, b] {
                            let (wx, wy) = item.local_to_world(x, y);
                            tri.push(place(wx, wy));
                        }
                        clip.add(Shape::convex_polygon(
                            tri,
                            with_alpha(color, item.opacity),
                            Stroke::NONE,
                        ));
                    };
                    head(1.0, (half - ctrl.0, -ctrl.1));
                    if heads == ArrowHeads::Both {
                        head(0.0, (-half - ctrl.0, -ctrl.1));
                    }
                }
            }
        }

        // Snap guides.
        for g in &self.guides {
            let color = Color32::from_rgb(236, 72, 153);
            if g.vertical {
                let x = origin.x + g.pos * zoom;
                clip.extend(Shape::dashed_line(
                    &[Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0, color),
                    6.0,
                    4.0,
                ));
            } else {
                let y = origin.y + g.pos * zoom;
                clip.extend(Shape::dashed_line(
                    &[Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.0, color),
                    6.0,
                    4.0,
                ));
            }
        }

        // Selection.
        if let Some(id) = self.sel {
            if let Some(item) = self.doc.find(id) {
                let hw = item.w * 0.5;
                let hh = if item.is_arrow() { 8.0 } else { item.h * 0.5 };
                let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
                let mut pts = Vec::with_capacity(4);
                for (x, y) in corners {
                    let (wx, wy) = item.local_to_world(x, y);
                    pts.push(place(wx, wy));
                }
                clip.add(Shape::closed_line(pts, Stroke::new(1.4, theme::ACCENT)));

                if self.editing_text != Some(id) {
                    let accent = theme::ACCENT;
                    if item.is_arrow() {
                        for local in [(-hw, 0.0), (hw, 0.0)] {
                            let (wx, wy) = item.local_to_world(local.0, local.1);
                            let p = place(wx, wy);
                            clip.circle_filled(p, 5.0, Color32::WHITE);
                            clip.circle_stroke(p, 5.0, Stroke::new(1.6, accent));
                        }
                    } else {
                        let local = [
                            (-hw, -hh),
                            (hw, -hh),
                            (hw, hh),
                            (-hw, hh),
                            (0.0, -hh),
                            (hw, 0.0),
                            (0.0, hh),
                            (-hw, 0.0),
                        ];
                        for (x, y) in local {
                            let (wx, wy) = item.local_to_world(x, y);
                            let p = place(wx, wy);
                            let r = Rect::from_center_size(p, Vec2::splat(HANDLE_R * 2.0));
                            clip.rect_filled(r, 1.5, Color32::WHITE);
                            clip.rect_stroke(r, 1.5, Stroke::new(1.3, accent), StrokeKind::Inside);
                        }
                        // Rotation handle.
                        let top = item.local_to_world(0.0, -hh);
                        let tp = place(top.0, top.1);
                        let dir = Vec2::new(top.0 - item.cx, top.1 - item.cy);
                        let len = dir.length().max(0.001);
                        let rp = tp + Vec2::new(dir.x / len, dir.y / len) * ROTATE_OFFSET;
                        clip.line_segment([tp, rp], Stroke::new(1.2, accent));
                        clip.circle_filled(rp, 5.0, Color32::WHITE);
                        clip.circle_stroke(rp, 5.0, Stroke::new(1.6, accent));
                    }
                }
            }
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context, canvas: Rect) {
        let rect = toolbar_rect(canvas);
        egui::Area::new(Id::unique("canvas_toolbar"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .corner_radius(14.0)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(26),
                    })
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(34.0);
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 3.0);
                        let tools = [
                            Tool::Select,
                            Tool::Text,
                            Tool::Arrow,
                            Tool::Rect,
                            Tool::Ellipse,
                            Tool::Triangle,
                            Tool::Line,
                            Tool::Pan,
                        ];
                        for tool in tools {
                            let selected = self.tool == tool;
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            if selected {
                                ui.painter().rect_filled(r, 9.0, theme::ACCENT);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(r, 9.0, theme::HOVER);
                            }
                            paint_tool_icon(
                                ui.painter(),
                                r,
                                tool,
                                if selected {
                                    Color32::WHITE
                                } else {
                                    theme::TEXT
                                },
                            );
                            if resp.clicked() {
                                self.tool = tool;
                            }
                            resp.on_hover_text(tool.name());
                        }
                        ui.add_space(4.0);
                        let (line, _) =
                            ui.allocate_exact_size(Vec2::new(34.0, 1.0), Sense::hover());
                        ui.painter().rect_filled(line, 0.0, theme::BORDER);
                        ui.add_space(4.0);
                        for (kind, label, active) in [
                            (ToggleIcon::Grid, "Show grid", self.doc.grid),
                            (ToggleIcon::Snap, "Snap to guides", self.doc.snap),
                        ] {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            if active {
                                ui.painter().rect_filled(r, 9.0, theme::ACCENT_SOFT);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(r, 9.0, theme::HOVER);
                            }
                            paint_toggle_icon(
                                ui.painter(),
                                r,
                                kind,
                                if active { theme::ACCENT } else { theme::SUBTLE },
                            );
                            if resp.clicked() {
                                match kind {
                                    ToggleIcon::Grid => self.doc.grid = !self.doc.grid,
                                    ToggleIcon::Snap => self.doc.snap = !self.doc.snap,
                                }
                            }
                            resp.on_hover_text(label);
                        }
                    });
            });
    }
}

fn resize_geom(start: &Item, handle: usize, wx: f32, wy: f32) -> Option<(f32, f32, f32, f32, f32)> {
    let (lx, ly) = start.to_local(wx, wy);
    let hw = start.w * 0.5;
    let hh = start.h * 0.5;
    let (ax, ay, sx, sy) = match handle {
        0 => (hw, hh, -1.0, -1.0),
        1 => (-hw, hh, 1.0, -1.0),
        2 => (-hw, -hh, 1.0, 1.0),
        3 => (hw, -hh, -1.0, 1.0),
        4 => (0.0, hh, 0.0, -1.0),
        5 => (-hw, 0.0, 1.0, 0.0),
        6 => (0.0, -hh, 0.0, 1.0),
        _ => (hw, 0.0, -1.0, 0.0),
    };
    let mut w = if sx == 0.0 {
        start.w.max(4.0)
    } else {
        ((lx - ax) * sx).max(4.0)
    };
    let mut h = if sy == 0.0 {
        start.h.max(4.0)
    } else {
        ((ly - ay) * sy).max(4.0)
    };
    let mut font = 1.0;
    if handle < 4 {
        let fx = w / start.w.max(1.0);
        let fy = h / start.h.max(1.0);
        let f = ((fx + fy) * 0.5).max(0.06);
        w = start.w * f;
        h = start.h * f;
        font = f;
    } else if start.is_text() {
        font = if sx != 0.0 {
            w / start.w.max(1.0)
        } else {
            h / start.h.max(1.0)
        };
    }
    let cx_local = if sx == 0.0 { 0.0 } else { ax + sx * w * 0.5 };
    let cy_local = if sy == 0.0 { 0.0 } else { ay + sy * h * 0.5 };
    let (cx, cy) = start.local_to_world(cx_local, cy_local);
    Some((cx, cy, w, h, font))
}

impl Item {
    fn cz_default(&mut self, start: (f32, f32)) {
        self.cx = start.0 + 80.0;
        self.cy = start.1 + 50.0;
        self.w = 160.0;
        self.h = 100.0;
        self.rot = 0.0;
    }
}

#[derive(Clone, Copy)]
enum ToggleIcon {
    Grid,
    Snap,
}

fn paint_tool_icon(painter: &egui::Painter, r: Rect, tool: Tool, color: Color32) {
    let c = r.center();
    let s = 9.0;
    let stroke = Stroke::new(1.6, color);
    match tool {
        Tool::Select => {
            let pts = vec![
                c + Vec2::new(-4.0, -7.0),
                c + Vec2::new(4.8, 2.0),
                c + Vec2::new(0.4, 2.6),
                c + Vec2::new(2.8, 7.4),
                c + Vec2::new(0.6, 8.4),
                c + Vec2::new(-1.7, 3.6),
                c + Vec2::new(-4.6, 6.2),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Tool::Text => {
            painter.text(
                c + Vec2::new(0.0, -0.5),
                Align2::CENTER_CENTER,
                "T",
                FontId::proportional(15.0),
                color,
            );
        }
        Tool::Arrow => {
            painter.line_segment([c + Vec2::new(-7.0, 6.0), c + Vec2::new(6.0, -5.0)], stroke);
            let tip = c + Vec2::new(6.0, -5.0);
            painter.add(Shape::convex_polygon(
                vec![tip, tip + Vec2::new(-5.4, -0.2), tip + Vec2::new(-0.8, 4.6)],
                color,
                Stroke::NONE,
            ));
        }
        Tool::Rect => {
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(s * 1.5)),
                2.0,
                stroke,
                StrokeKind::Inside,
            );
        }
        Tool::Ellipse => {
            painter.circle_stroke(c, s * 0.8, stroke);
        }
        Tool::Triangle => {
            painter.add(Shape::closed_line(
                vec![
                    c + Vec2::new(-8.0, 6.0),
                    c + Vec2::new(8.0, 6.0),
                    c + Vec2::new(0.0, -7.0),
                ],
                stroke,
            ));
        }
        Tool::Line => {
            painter.line_segment([c + Vec2::new(-7.0, 7.0), c + Vec2::new(7.0, -7.0)], stroke);
        }
        Tool::Pan => {
            for (dx, dy) in [(0.0, -1.0f32), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                let a = c + Vec2::new(dx, dy) * 4.0;
                let b = c + Vec2::new(dx, dy) * 8.0;
                painter.line_segment([a, b], stroke);
                let perp = Vec2::new(-dy, dx) * 2.4;
                painter.add(Shape::convex_polygon(
                    vec![
                        b + Vec2::new(dx, dy) * 1.2,
                        b - Vec2::new(dx, dy) * 2.0 + perp,
                        b - Vec2::new(dx, dy) * 2.0 - perp,
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
        }
    }
}

fn paint_toggle_icon(painter: &egui::Painter, r: Rect, kind: ToggleIcon, color: Color32) {
    let c = r.center();
    let stroke = Stroke::new(1.4, color);
    match kind {
        ToggleIcon::Grid => {
            for i in -1..=1 {
                let off = i as f32 * 5.0;
                painter.line_segment(
                    [c + Vec2::new(-7.0, off), c + Vec2::new(7.0, off)],
                    Stroke::new(1.0, color.gamma_multiply(0.7)),
                );
                painter.line_segment(
                    [c + Vec2::new(off, -7.0), c + Vec2::new(off, 7.0)],
                    Stroke::new(1.0, color.gamma_multiply(0.7)),
                );
            }
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(14.0)),
                2.0,
                stroke,
                StrokeKind::Inside,
            );
        }
        ToggleIcon::Snap => {
            painter.line_segment([c + Vec2::new(-7.0, 6.0), c + Vec2::new(7.0, -6.0)], stroke);
            painter.rect_filled(
                Rect::from_center_size(c + Vec2::new(-5.0, -4.0), Vec2::splat(4.0)),
                1.0,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(c + Vec2::new(5.0, 4.0), Vec2::splat(4.0)),
                1.0,
                color,
            );
        }
    }
}
