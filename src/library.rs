//! Open-licence scientific icons: SVG parsing, rasterising and caching.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::icon_data::{IconDef, ICONS};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use resvg::usvg;

pub static CATEGORIES: &[&str] = &[
    "Cells",
    "DNA & genes",
    "Proteins & molecules",
    "Organs & body",
    "Microbes",
    "Lab & equipment",
    "Safety",
    "Data & imaging",
    "People & models",
    "Plants & animals",
];

/// Virtual category that shows the artwork added in this release.
pub const NEW_CATEGORY: &str = "New";

pub struct IconStore {
    defs: Vec<IconDef>,
    fonts: Arc<Vec<u8>>,
    trees: HashMap<String, Option<Rc<usvg::Tree>>>,
    textures: HashMap<(String, u32), TextureHandle>,
    failures: Vec<String>,
}

struct SingleFont {
    data: Arc<Vec<u8>>,
}

impl usvg::FontResolver for SingleFont {
    fn select_font(&self, _font: &usvg::Font) -> Option<usvg::FontKey> {
        Some(usvg::FontKey(0))
    }

    fn select_fallback(
        &self,
        _c: char,
        _font: &usvg::Font,
        used: &[usvg::FontKey],
    ) -> Option<usvg::FontKey> {
        if used.is_empty() {
            Some(usvg::FontKey(0))
        } else {
            None
        }
    }

    fn load(&self, _key: usvg::FontKey) -> Option<usvg::FontData> {
        Some(usvg::FontData::new((*self.data).clone(), 0))
    }
}

pub fn bucket_for(px: f32) -> u32 {
    const BUCKETS: &[u32] = &[48, 64, 96, 128, 192, 256, 384, 512, 768, 1024];
    let need = px.ceil().max(16.0) as u32;
    for b in BUCKETS {
        if *b >= need {
            return *b;
        }
    }
    *BUCKETS.last().unwrap()
}

impl IconStore {
    pub fn new(font_bytes: Vec<u8>) -> Self {
        Self {
            defs: ICONS.to_vec(),
            fonts: Arc::new(font_bytes),
            trees: HashMap::new(),
            textures: HashMap::new(),
            failures: Vec::new(),
        }
    }

    pub fn defs(&self) -> &[IconDef] {
        &self.defs
    }

    pub fn find(&self, key: &str) -> Option<&IconDef> {
        self.defs.iter().find(|d| d.key == key)
    }

    pub fn failures(&self) -> &[String] {
        &self.failures
    }

    pub fn tree(&mut self, key: &str) -> Option<Rc<usvg::Tree>> {
        if let Some(entry) = self.trees.get(key) {
            return entry.clone();
        }
        let Some(def) = self.defs.iter().find(|d| d.key == key).copied() else {
            self.trees.insert(key.to_string(), None);
            return None;
        };
        let font = SingleFont {
            data: self.fonts.clone(),
        };
        let opts = usvg::Options::default();
        let resolvers = usvg::Resolvers {
            font: &font,
            ..usvg::Resolvers::default()
        };
        let parsed = usvg::Tree::from_data(def.svg, &opts, &resolvers)
            .map(Rc::new)
            .map_err(|e| format!("{}: {}", key, e));
        match parsed {
            Ok(t) => {
                self.trees.insert(key.to_string(), Some(t.clone()));
                Some(t)
            }
            Err(e) => {
                if !self.failures.contains(&e) {
                    eprintln!("icon failed to parse: {e}");
                    self.failures.push(e);
                }
                self.trees.insert(key.to_string(), None);
                None
            }
        }
    }

    pub fn aspect(&mut self, key: &str) -> f32 {
        if let Some(tree) = self.tree(key) {
            let s = tree.size();
            if s.height() > 0.0 {
                return s.width() / s.height();
            }
        }
        1.0
    }

    pub fn texture(&mut self, ctx: &Context, key: &str, px: f32) -> Option<TextureHandle> {
        let bucket = bucket_for(px);
        if let Some(t) = self.textures.get(&(key.to_string(), bucket)) {
            return Some(t.clone());
        }
        let tree = self.tree(key)?;
        let image = rasterize(&tree, bucket)?;
        if self.textures.len() > 1600 {
            self.textures.clear();
        }
        let tex = ctx.load_texture(
            format!("icon/{key}/{bucket}"),
            image,
            TextureOptions::LINEAR,
        );
        self.textures.insert((key.to_string(), bucket), tex.clone());
        Some(tex)
    }
}

/// Fit an SVG tree into a square RGBA image, keeping its aspect ratio.
pub fn rasterize(tree: &usvg::Tree, px: u32) -> Option<ColorImage> {
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 || px == 0 {
        return None;
    }
    let pad = 2.0;
    let inner = px as f32 - pad * 2.0;
    let scale = (inner / size.width()).min(inner / size.height());
    let w = size.width() * scale;
    let h = size.height() * scale;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let transform =
        resvg::tiny_skia::Transform::from_translate((px as f32 - w) * 0.5, (px as f32 - h) * 0.5)
            .pre_scale(scale, scale);
    resvg::render(tree, transform, &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_unmultiplied(
        [px as usize, px as usize],
        pixmap.data(),
    ))
}

/// Search and filter the library, returning icon indexes.
pub fn filtered<'a>(defs: &'a [IconDef], category: Option<&str>, query: &str) -> Vec<&'a IconDef> {
    let q = query.trim().to_lowercase();
    defs.iter()
        .filter(|d| match category {
            Some(NEW_CATEGORY) => d.is_new,
            Some(c) => d.category == c,
            None => true,
        })
        .filter(|d| {
            q.is_empty()
                || d.title.to_lowercase().contains(&q)
                || d.key.replace('_', " ").contains(&q)
                || d.category.to_lowercase().contains(&q)
                || d.source.to_lowercase().contains(&q)
                || d.author.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn count_in(defs: &[IconDef], category: &str) -> usize {
    if category == NEW_CATEGORY {
        return count_new(defs);
    }
    defs.iter().filter(|d| d.category == category).count()
}

pub fn count_new(defs: &[IconDef]) -> usize {
    defs.iter().filter(|d| d.is_new).count()
}
