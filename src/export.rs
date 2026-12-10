//! High resolution PNG rendering of a figure (independent of the window).

use std::path::Path;

use resvg::tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path as SkPath, PathBuilder, Pixmap, Rect, Stroke,
    StrokeDash, Transform,
};

use crate::library::IconStore;
use crate::model::{Align, ArrowHeads, Doc, Item, ItemKind, Rgb, ShapeKind};

pub struct ExportFont {
    font: fontdue::Font,
}

impl ExportFont {
    pub fn new(bytes: &[u8]) -> Result<Self, String> {
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map_err(|e| format!("font: {e}"))?;
        Ok(Self { font })
    }

    pub fn font(&self) -> &fontdue::Font {
        &self.font
    }
}

fn paint(c: Rgb, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.shader = resvg::tiny_skia::Shader::SolidColor(Color::from_rgba8(
        c[0],
        c[1],
        c[2],
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    ));
    p.anti_alias = true;
    p
}

fn rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Option<SkPath> {
    let r = r.clamp(0.0, (x1 - x0).abs().min((y1 - y0).abs()) * 0.5);
    if r <= 0.05 {
        return Some(PathBuilder::from_rect(Rect::from_ltrb(x0, y0, x1, y1)?));
    }
    let k = 0.5523 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

fn item_transform(item: &Item, scale: f32) -> Transform {
    let cx = item.cx * scale;
    let cy = item.cy * scale;
    Transform::from_scale(scale, scale)
        .post_translate(cx, cy)
        .post_rotate_at(item.rot, cx, cy)
}

fn draw_shape(pm: &mut Pixmap, item: &Item, scale: f32) {
    let ItemKind::Shape {
        shape,
        fill,
        stroke,
        stroke_width,
        radius,
    } = &item.kind
    else {
        return;
    };
    let hw = item.w * 0.5;
    let hh = item.h * 0.5;
    let path = match shape {
        ShapeKind::Rect => rounded_rect(-hw, -hh, hw, hh, *radius),
        ShapeKind::Ellipse => {
            let r = Rect::from_ltrb(-hw, -hh, hw, hh);
            r.and_then(PathBuilder::from_oval)
        }
        ShapeKind::Triangle => {
            let mut pb = PathBuilder::new();
            pb.move_to(-hw, hh);
            pb.line_to(hw, hh);
            pb.line_to(0.0, -hh);
            pb.close();
            pb.finish()
        }
        ShapeKind::Line => {
            let mut pb = PathBuilder::new();
            pb.move_to(-hw, 0.0);
            pb.line_to(hw, 0.0);
            pb.finish()
        }
    };
    let Some(path) = path else { return };
    let Some(path) = path.transform(item_transform(item, scale)) else {
        return;
    };
    if *shape == ShapeKind::Line {
        let p = paint(*fill, item.opacity);
        let st = Stroke {
            width: stroke_width.max(1.0) * scale,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        pm.stroke_path(&path, &p, &st, Transform::identity(), None);
        return;
    }
    pm.fill_path(
        &path,
        &paint(*fill, item.opacity),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    if let Some(sc) = stroke {
        let st = Stroke {
            width: stroke_width.max(0.5) * scale,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pm.stroke_path(
            &path,
            &paint(*sc, item.opacity * 0.95),
            &st,
            Transform::identity(),
            None,
        );
    }
}

fn quad_point(p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0,
        u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1,
    )
}

fn draw_arrow(pm: &mut Pixmap, item: &Item, scale: f32) {
    let ItemKind::Arrow {
        color,
        width,
        heads,
        dashed,
        curve,
    } = &item.kind
    else {
        return;
    };
    let half = item.w * 0.5;
    let p0 = (-half, 0.0f32);
    let p1 = (half, 0.0f32);
    let ctrl = (0.0, -2.0 * curve * item.w);
    let head_len = (width * 3.2).clamp(9.0, 30.0);
    let head_half = (width * 1.45).clamp(4.5, 13.0);

    // Shaft, shortened so it doesn't stick out past the tips.
    let trim = (head_len * 0.82) / item.w.max(1.0);
    let t_start = if *heads == ArrowHeads::Both {
        trim
    } else {
        0.0
    };
    let t_end = 1.0 - trim;
    let mut pb = PathBuilder::new();
    let mut first = true;
    let steps = 28;
    for i in 0..=steps {
        let t = t_start + (t_end - t_start) * (i as f32 / steps as f32);
        let (x, y) = quad_point(p0, ctrl, p1, t);
        if first {
            pb.move_to(x, y);
            first = false;
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        if let Some(path) = path.transform(item_transform(item, scale)) {
            let st = Stroke {
                width: width.max(0.5) * scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                dash: if *dashed {
                    StrokeDash::new(vec![width * 3.0, width * 2.2], 0.0)
                } else {
                    None
                },
                ..Default::default()
            };
            pm.stroke_path(
                &path,
                &paint(*color, item.opacity),
                &st,
                Transform::identity(),
                None,
            );
        }
    }

    let mut head = |at_t: f32, tangent: (f32, f32)| {
        let n = (tangent.0 * tangent.0 + tangent.1 * tangent.1)
            .sqrt()
            .max(0.001);
        let dir = (tangent.0 / n, tangent.1 / n);
        let tip = quad_point(p0, ctrl, p1, at_t);
        let base = (tip.0 - dir.0 * head_len, tip.1 - dir.1 * head_len);
        let perp = (-dir.1, dir.0);
        let a = (base.0 + perp.0 * head_half, base.1 + perp.1 * head_half);
        let b = (base.0 - perp.0 * head_half, base.1 - perp.1 * head_half);
        let mut pb = PathBuilder::new();
        pb.move_to(tip.0, tip.1);
        pb.line_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        pb.close();
        if let Some(path) = pb.finish() {
            if let Some(path) = path.transform(item_transform(item, scale)) {
                pm.fill_path(
                    &path,
                    &paint(*color, item.opacity),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    };
    let d_end = (p1.0 - ctrl.0, p1.1 - ctrl.1);
    head(1.0, d_end);
    if *heads == ArrowHeads::Both {
        let d_start = (p0.0 - ctrl.0, p0.1 - ctrl.1);
        head(0.0, d_start);
    }
}

fn draw_icon(pm: &mut Pixmap, item: &Item, scale: f32, store: &mut IconStore) {
    let Some(key) = item.icon_key() else { return };
    let Some(tree) = store.tree(key) else { return };
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return;
    }
    let fit = (item.w / size.width()).min(item.h / size.height());
    let cx = item.cx * scale;
    let cy = item.cy * scale;
    let top_left = (
        cx - item.w * 0.5 * scale + (item.w * scale - size.width() * fit * scale) * 0.5,
        cy - item.h * 0.5 * scale + (item.h * scale - size.height() * fit * scale) * 0.5,
    );
    let t = Transform::from_translate(top_left.0, top_left.1)
        .pre_scale(fit * scale, fit * scale)
        .post_rotate_at(item.rot, cx, cy);

    if item.opacity >= 0.999 {
        resvg::render(&tree, t, &mut pm.as_mut());
        return;
    }

    // Render into a small temporary pixmap so the whole icon fades evenly.
    let mut corners = [(0.0f32, 0.0f32); 4];
    let corners_local = [
        (-item.w * 0.5, -item.h * 0.5),
        (item.w * 0.5, -item.h * 0.5),
        (item.w * 0.5, item.h * 0.5),
        (-item.w * 0.5, item.h * 0.5),
    ];
    let (s, c) = item.rot.to_radians().sin_cos();
    for (i, (x, y)) in corners_local.iter().enumerate() {
        corners[i] = (
            (item.cx + x * c - y * s) * scale,
            (item.cy + x * s + y * c) * scale,
        );
    }
    let min_x = corners.iter().map(|p| p.0).fold(f32::MAX, f32::min) - 2.0;
    let min_y = corners.iter().map(|p| p.1).fold(f32::MAX, f32::min) - 2.0;
    let max_x = corners.iter().map(|p| p.0).fold(f32::MIN, f32::max) + 2.0;
    let max_y = corners.iter().map(|p| p.1).fold(f32::MIN, f32::max) + 2.0;
    let tw = (max_x - min_x).ceil().max(1.0) as u32;
    let th = (max_y - min_y).ceil().max(1.0) as u32;
    let Some(mut tmp) = Pixmap::new(tw, th) else {
        return;
    };
    let shifted = Transform::from_translate(-min_x, -min_y).post_concat(t);
    resvg::render(&tree, shifted, &mut tmp.as_mut());

    let src = tmp.data();
    let w = pm.width() as i32;
    let h = pm.height() as i32;
    let dst = pm.data_mut();
    let ox = min_x.round() as i32;
    let oy = min_y.round() as i32;
    let alpha = item.opacity.clamp(0.0, 1.0);
    for y in 0..th as i32 {
        for x in 0..tw as i32 {
            let dx = ox + x;
            let dy = oy + y;
            if dx < 0 || dy < 0 || dx >= w || dy >= h {
                continue;
            }
            let si = ((y * tw as i32 + x) * 4) as usize;
            let sa = src[si + 3] as f32 / 255.0 * alpha;
            if sa <= 0.0 {
                continue;
            }
            let di = ((dy * w + dx) * 4) as usize;
            let inv = 1.0 - sa;
            for ch in 0..3 {
                let s = src[si + ch] as f32 * alpha;
                dst[di + ch] = (s + dst[di + ch] as f32 * inv).min(255.0) as u8;
            }
            dst[di + 3] = ((sa + dst[di + 3] as f32 / 255.0 * inv) * 255.0).min(255.0) as u8;
        }
    }
}

fn draw_text(pm: &mut Pixmap, item: &Item, scale: f32, ef: &ExportFont) {
    let ItemKind::Text {
        text,
        size,
        color,
        align,
    } = &item.kind
    else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let px = (*size * scale).max(1.0);
    let mut layout = fontdue::layout::Layout::new(fontdue::layout::CoordinateSystem::PositiveYDown);
    let settings = fontdue::layout::LayoutSettings {
        x: (item.cx - item.w * 0.5) * scale,
        y: (item.cy - item.h * 0.5) * scale,
        max_width: Some(item.w * scale + 2.0),
        horizontal_align: match align {
            Align::Left => fontdue::layout::HorizontalAlign::Left,
            Align::Center => fontdue::layout::HorizontalAlign::Center,
            Align::Right => fontdue::layout::HorizontalAlign::Right,
        },
        wrap_hard_breaks: true,
        ..Default::default()
    };
    layout.reset(&settings);
    layout.append(&[ef.font()], &fontdue::layout::TextStyle::new(text, px, 0));

    let font = ef.font();
    let w = pm.width() as i32;
    let h = pm.height() as i32;
    let data = pm.data_mut();
    let alpha = item.opacity.clamp(0.0, 1.0);
    for g in layout.glyphs() {
        let (metrics, bitmap) = font.rasterize_indexed(g.key.glyph_index, g.key.px);
        if metrics.width == 0 || metrics.height == 0 {
            continue;
        }
        let gx = g.x.round() as i32;
        let gy = g.y.round() as i32;
        for row in 0..metrics.height {
            for col in 0..metrics.width {
                let cov = bitmap[row * metrics.width + col] as f32 / 255.0 * alpha;
                if cov <= 0.0 {
                    continue;
                }
                let x = gx + col as i32;
                let y = gy + row as i32;
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                let di = ((y * w + x) * 4) as usize;
                let inv = 1.0 - cov;
                for ch in 0..3 {
                    data[di + ch] =
                        (color[ch] as f32 * cov + data[di + ch] as f32 * inv).min(255.0) as u8;
                }
                data[di + 3] = ((cov + data[di + 3] as f32 / 255.0 * inv) * 255.0).min(255.0) as u8;
            }
        }
    }
}

pub fn export_png(
    doc: &Doc,
    scale: f32,
    path: &Path,
    store: &mut IconStore,
    ef: &ExportFont,
) -> Result<(u32, u32), String> {
    let w = (doc.width * scale).round().max(1.0) as u32;
    let h = (doc.height * scale).round().max(1.0) as u32;
    let mut pm = Pixmap::new(w, h).ok_or_else(|| "figure is too large to export".to_string())?;
    pm.fill(Color::from_rgba8(doc.bg[0], doc.bg[1], doc.bg[2], 255));
    for item in &doc.items {
        if item.opacity <= 0.001 {
            continue;
        }
        match &item.kind {
            ItemKind::Shape { .. } => draw_shape(&mut pm, item, scale),
            ItemKind::Arrow { .. } => draw_arrow(&mut pm, item, scale),
            ItemKind::Icon { .. } => draw_icon(&mut pm, item, scale, store),
            ItemKind::Text { .. } => draw_text(&mut pm, item, scale, ef),
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    pm.save_png(path)
        .map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{rasterize, IconStore};
    use crate::model;
    use crate::theme;

    #[test]
    fn every_icon_rasterizes() {
        let mut store = IconStore::new(theme::INTER.to_vec());
        for def in store.defs().to_vec() {
            let tree = store
                .tree(def.key)
                .unwrap_or_else(|| panic!("icon {} failed to parse", def.key));
            let image = rasterize(&tree, 64)
                .unwrap_or_else(|| panic!("icon {} failed to rasterize", def.key));
            assert!(
                image.pixels().iter().any(|p| p.a() > 8),
                "icon {} rasterised to a blank image",
                def.key
            );
        }
        assert!(store.failures().is_empty(), "{:?}", store.failures());
    }

    #[test]
    fn starter_exports_at_full_size() {
        let mut store = IconStore::new(theme::INTER.to_vec());
        let ef = ExportFont::new(theme::INTER).unwrap();
        let doc = model::starter();
        let dir = std::env::temp_dir().join("labcanvas-tests");
        let path = dir.join("starter.png");
        let (w, h) = export_png(&doc, 1.0, &path, &mut store, &ef).unwrap();
        assert_eq!((w, h), (doc.width as u32, doc.height as u32));
        let bytes = std::fs::metadata(&path).unwrap().len();
        assert!(bytes > 20_000, "export looks empty ({bytes} bytes)");
        let (w2, h2) = export_png(&doc, 2.0, &dir.join("starter@2x.png"), &mut store, &ef).unwrap();
        assert_eq!((w2, h2), (w * 2, h * 2));
        let _ = std::fs::remove_dir_all(dir);
    }
}
