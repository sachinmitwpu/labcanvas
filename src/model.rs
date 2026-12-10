//! The document model: a figure is a page with a list of drawn items.

use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

pub const NAVY: Rgb = [22, 33, 58];
pub const SLATE: Rgb = [100, 116, 139];
pub const MUTED: Rgb = [140, 152, 168];
pub const ACCENT: Rgb = [46, 107, 246];
pub const BORDER: Rgb = [226, 232, 243];
pub const CARD: Rgb = [247, 249, 253];
pub const SOFT_BLUE: Rgb = [222, 236, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Default for Align {
    fn default() -> Self {
        Align::Center
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Triangle,
    Line,
}

impl ShapeKind {
    pub fn label(&self) -> &'static str {
        match self {
            ShapeKind::Rect => "Rectangle",
            ShapeKind::Ellipse => "Ellipse",
            ShapeKind::Triangle => "Triangle",
            ShapeKind::Line => "Line",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowHeads {
    End,
    Both,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemKind {
    Icon {
        icon: String,
    },
    Text {
        text: String,
        size: f32,
        color: Rgb,
        #[serde(default)]
        align: Align,
    },
    Shape {
        shape: ShapeKind,
        fill: Rgb,
        #[serde(default)]
        stroke: Option<Rgb>,
        #[serde(default = "one")]
        stroke_width: f32,
        #[serde(default)]
        radius: f32,
    },
    Arrow {
        color: Rgb,
        #[serde(default = "three")]
        width: f32,
        #[serde(default = "heads_end")]
        heads: ArrowHeads,
        #[serde(default)]
        dashed: bool,
        /// Sideways bow of the arrow, as a fraction of its length.
        #[serde(default)]
        curve: f32,
    },
}

fn one() -> f32 {
    1.0
}
fn three() -> f32 {
    3.0
}
fn heads_end() -> ArrowHeads {
    ArrowHeads::End
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub kind: ItemKind,
    /// Centre of the item, in figure coordinates.
    pub cx: f32,
    pub cy: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rot: f32,
    #[serde(default = "one")]
    pub opacity: f32,
}

impl Item {
    pub fn icon(key: &str, cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self {
            id: 0,
            kind: ItemKind::Icon {
                icon: key.to_string(),
            },
            cx,
            cy,
            w,
            h,
            rot: 0.0,
            opacity: 1.0,
        }
    }

    pub fn text(text: &str, x: f32, y: f32, size: f32, color: Rgb, align: Align) -> Self {
        let lines = text.lines().count().max(1) as f32;
        Self {
            id: 0,
            kind: ItemKind::Text {
                text: text.to_string(),
                size,
                color,
                align,
            },
            cx: x,
            cy: y,
            w: 120.0,
            h: size * 1.25 * lines,
            rot: 0.0,
            opacity: 1.0,
        }
    }

    pub fn shape(kind: ShapeKind, cx: f32, cy: f32, w: f32, h: f32, fill: Rgb) -> Self {
        Self {
            id: 0,
            kind: ItemKind::Shape {
                shape: kind,
                fill,
                stroke: None,
                stroke_width: 1.0,
                radius: 0.0,
            },
            cx,
            cy,
            w,
            h,
            rot: 0.0,
            opacity: 1.0,
        }
    }

    pub fn arrow(cx: f32, cy: f32, len: f32, rot: f32, color: Rgb, width: f32) -> Self {
        Self {
            id: 0,
            kind: ItemKind::Arrow {
                color,
                width,
                heads: ArrowHeads::End,
                dashed: false,
                curve: 0.0,
            },
            cx,
            cy,
            w: len,
            h: 0.0,
            rot,
            opacity: 1.0,
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self.kind, ItemKind::Text { .. })
    }

    pub fn is_arrow(&self) -> bool {
        matches!(self.kind, ItemKind::Arrow { .. })
    }

    pub fn icon_key(&self) -> Option<&str> {
        match &self.kind {
            ItemKind::Icon { icon } => Some(icon.as_str()),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match &self.kind {
            ItemKind::Icon { .. } => "Icon",
            ItemKind::Text { .. } => "Text",
            ItemKind::Shape { shape, .. } => shape.label(),
            ItemKind::Arrow { .. } => "Arrow",
        }
    }

    /// Rotate a point in figure space into this item's local, unrotated space.
    pub fn to_local(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, c) = (-self.rot).to_radians().sin_cos();
        let dx = x - self.cx;
        let dy = y - self.cy;
        (dx * c - dy * s, dx * s + dy * c)
    }

    pub fn local_to_world(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, c) = self.rot.to_radians().sin_cos();
        (self.cx + x * c - y * s, self.cy + x * s + y * c)
    }

    pub fn half(&self) -> (f32, f32) {
        // Arrows have no height to speak of, but need a little grab area.
        if self.is_arrow() {
            (self.w * 0.5, 8.0)
        } else {
            (self.w * 0.5, self.h * 0.5)
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> bool {
        if self.is_arrow() {
            return self.arrow_hit(x, y);
        }
        let (lx, ly) = self.to_local(x, y);
        let (hw, hh) = self.half();
        lx.abs() <= hw.max(6.0) && ly.abs() <= hh.max(6.0)
    }

    fn arrow_hit(&self, x: f32, y: f32) -> bool {
        let (lx, ly) = self.to_local(x, y);
        let half = self.w * 0.5;
        if lx < -half - 6.0 || lx > half + 6.0 {
            return false;
        }
        // Distance to the bowed centre line, roughly.
        let curve = match &self.kind {
            ItemKind::Arrow { curve, .. } => *curve,
            _ => 0.0,
        };
        let t = ((lx + half) / self.w).clamp(0.0, 1.0);
        let curve_y = -curve * self.w * 4.0 * t * (1.0 - t);
        (ly - curve_y).abs() <= (self.arrow_width().max(8.0) * 0.5 + 4.0)
    }

    pub fn arrow_width(&self) -> f32 {
        match &self.kind {
            ItemKind::Arrow { width, .. } => *width,
            _ => 3.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub bg: Rgb,
    #[serde(default)]
    pub grid: bool,
    #[serde(default = "yes")]
    pub snap: bool,
    pub items: Vec<Item>,
    #[serde(default)]
    pub next_id: u64,
}

fn yes() -> bool {
    true
}

impl Doc {
    pub fn blank() -> Self {
        Self::blank_canvas(1280.0, 720.0, [255, 255, 255])
    }

    /// A genuinely empty page. The editor draws a short welcome hint over it,
    /// but the hint is never part of the document or an exported PNG.
    pub fn blank_canvas(width: f32, height: f32, bg: Rgb) -> Self {
        Self {
            title: "Untitled figure".into(),
            width: width.max(120.0).round(),
            height: height.max(120.0).round(),
            bg,
            grid: false,
            snap: true,
            items: Vec::new(),
            next_id: 1,
        }
    }

    pub fn push(&mut self, mut item: Item) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        item.id = id;
        self.items.push(item);
        id
    }

    pub fn find(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        self.items.len() != before
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        serde_json::from_str::<Doc>(s).map_err(|e| e.to_string())
    }
}

fn card(cx: f32, cy: f32, w: f32, h: f32) -> Item {
    let mut it = Item::shape(ShapeKind::Rect, cx, cy, w, h, CARD);
    if let ItemKind::Shape {
        stroke,
        radius,
        fill,
        ..
    } = &mut it.kind
    {
        *stroke = Some(BORDER);
        *radius = 18.0;
        it.w = w;
        let _ = fill;
    }
    it
}

fn band(cx: f32, cy: f32, w: f32, h: f32, color: Rgb) -> Item {
    let mut it = Item::shape(ShapeKind::Rect, cx, cy, w, h, color);
    if let ItemKind::Shape { radius, .. } = &mut it.kind {
        *radius = h * 0.5;
    }
    it
}

fn rule(cx: f32, cy: f32, w: f32, color: Rgb) -> Item {
    Item::shape(ShapeKind::Rect, cx, cy, w, 1.0, color)
}

fn arrow(cx: f32, cy: f32, len: f32, rot: f32) -> Item {
    Item::arrow(cx, cy, len, rot, ACCENT, 3.5)
}

pub fn starter() -> Doc {
    let mut d = Doc::blank();
    d.title = "Receptor signalling".into();
    d.items.clear();
    d.next_id = 1;

    d.push(Item::text(
        "How a cell reads a growth signal",
        640.0,
        84.0,
        38.0,
        NAVY,
        Align::Center,
    ));
    d.push(Item::text(
        "Receptor activation, kinase cascade and gene expression in a tumour cell",
        640.0,
        122.0,
        15.0,
        SLATE,
        Align::Center,
    ));
    d.push(band(640.0, 146.0, 56.0, 4.0, ACCENT));

    for cx in [240.0f32, 640.0, 1040.0] {
        d.push(card(cx, 372.0, 330.0, 300.0));
    }
    d.push(Item::text("01", 105.0, 256.0, 12.0, ACCENT, Align::Left));
    d.push(Item::text("02", 505.0, 256.0, 12.0, ACCENT, Align::Left));
    d.push(Item::text("03", 905.0, 256.0, 12.0, ACCENT, Align::Left));

    d.push(band(640.0, 322.0, 236.0, 16.0, SOFT_BLUE));
    d.push(Item::icon("cell_animal", 240.0, 326.0, 176.0, 122.0));
    d.push(Item::icon("membrane_receptor", 640.0, 320.0, 84.0, 132.0));
    d.push(Item::icon("chromatin", 1040.0, 320.0, 158.0, 132.0));

    let labels = ["Signal arrives", "Receptor activates", "Genes switch on"];
    let captions = [
        "A growth factor binds to\nthe receptor on the membrane",
        "The receptor triggers the\nMAPK kinase cascade",
        "Transcription factors switch\non proliferation genes",
    ];
    for (i, cx) in [240.0f32, 640.0, 1040.0].iter().enumerate() {
        d.push(Item::text(labels[i], *cx, 436.0, 21.0, NAVY, Align::Center));
        d.push(Item::text(
            captions[i],
            *cx,
            484.0,
            13.0,
            SLATE,
            Align::Center,
        ));
    }

    d.push(arrow(440.0, 372.0, 54.0, 0.0));
    d.push(arrow(840.0, 372.0, 54.0, 0.0));

    d.push(rule(640.0, 592.0, 1024.0, BORDER));
    d.push(Item::text(
        "LabCanvas · open science illustration · icons from Bioicons, CC0",
        128.0,
        632.0,
        12.0,
        MUTED,
        Align::Left,
    ));
    d.push(Item::text(
        "Schematic, not to scale",
        1152.0,
        632.0,
        12.0,
        MUTED,
        Align::Right,
    ));
    d
}

fn crispr() -> Doc {
    let mut d = Doc::blank();
    d.title = "CRISPR workflow".into();
    d.items.clear();
    d.push(Item::text(
        "CRISPR–Cas9 editing workflow",
        640.0,
        86.0,
        36.0,
        NAVY,
        Align::Center,
    ));
    d.push(Item::text(
        "From target selection to a validated cell line",
        640.0,
        124.0,
        15.0,
        SLATE,
        Align::Center,
    ));
    d.push(band(640.0, 148.0, 56.0, 4.0, ACCENT));

    let xs = [210.0f32, 500.0, 790.0, 1080.0];
    for cx in xs {
        d.push(card(cx, 384.0, 250.0, 300.0));
    }
    d.push(Item::icon("dna_helix", 210.0, 334.0, 150.0, 110.0));
    d.push(Item::icon("crispr_cas9", 500.0, 334.0, 128.0, 128.0));
    d.push(Item::icon("dna_single", 790.0, 334.0, 96.0, 128.0));
    d.push(Item::icon("cell_group", 1080.0, 334.0, 150.0, 116.0));

    let labels = [
        "1 · Choose target",
        "2 · Cut DNA",
        "3 · Repair",
        "4 · Validate",
    ];
    let captions = [
        "Pick a gene and design\na guide RNA",
        "Cas9 creates a\ndouble-strand break",
        "The cell repairs the break\nwith a new sequence",
        "Sequence and sort\nthe edited cells",
    ];
    for (i, cx) in xs.iter().enumerate() {
        d.push(Item::text(labels[i], *cx, 444.0, 18.0, NAVY, Align::Center));
        d.push(Item::text(
            captions[i],
            *cx,
            490.0,
            12.5,
            SLATE,
            Align::Center,
        ));
    }
    for cx in [355.0f32, 645.0, 935.0] {
        d.push(arrow(cx, 384.0, 34.0, 0.0));
    }

    d.push(rule(640.0, 596.0, 1024.0, BORDER));
    d.push(Item::text(
        "LabCanvas · icons from Bioicons, CC0",
        128.0,
        634.0,
        12.0,
        MUTED,
        Align::Left,
    ));
    d
}

fn bench() -> Doc {
    let mut d = Doc::blank();
    d.title = "Bench setup".into();
    d.items.clear();
    d.push(Item::text(
        "Bench setup for a reporter assay",
        640.0,
        88.0,
        36.0,
        NAVY,
        Align::Center,
    ));
    d.push(Item::text(
        "A typical day-one workflow, from imaging to reading fluorescence",
        640.0,
        126.0,
        15.0,
        SLATE,
        Align::Center,
    ));
    d.push(band(640.0, 150.0, 56.0, 4.0, ACCENT));
    d.push(Item::text(
        "Protocol · Day 1",
        1152.0,
        200.0,
        12.0,
        MUTED,
        Align::Right,
    ));

    d.push(rule(640.0, 560.0, 1040.0, BORDER));

    let xs = [190.0f32, 415.0, 640.0, 865.0, 1090.0];
    let icons = [
        ("microscope", 150.0, 150.0),
        ("beakers", 118.0, 118.0),
        ("pipette", 94.0, 118.0),
        ("plate_96", 140.0, 104.0),
        ("qpcr_machine", 132.0, 130.0),
    ];
    for (i, cx) in xs.iter().enumerate() {
        let (key, w, h) = icons[i];
        d.push(Item::icon(key, *cx, 426.0, w, h));
    }
    d.push(band(640.0, 300.0, 900.0, 10.0, SOFT_BLUE));
    let labels = [
        "Microscope",
        "Beakers",
        "Pipette",
        "96-well plate",
        "qPCR machine",
    ];
    let captions = [
        "Image the cells",
        "Prepare reagents",
        "Transfer samples",
        "Seed 100 µL per well",
        "Read fluorescence",
    ];
    for (i, cx) in xs.iter().enumerate() {
        d.push(Item::text(labels[i], *cx, 590.0, 16.0, NAVY, Align::Center));
        d.push(Item::text(
            captions[i],
            *cx,
            618.0,
            12.0,
            SLATE,
            Align::Center,
        ));
    }
    d.push(Item::text(
        "LabCanvas · icons from Bioicons, CC0",
        128.0,
        676.0,
        12.0,
        MUTED,
        Align::Left,
    ));
    d
}

fn disease() -> Doc {
    let mut d = Doc::blank();
    d.title = "Liver disease stages".into();
    d.items.clear();
    d.push(Item::text(
        "Stages of liver disease",
        640.0,
        88.0,
        36.0,
        NAVY,
        Align::Center,
    ));
    d.push(Item::text(
        "Healthy tissue, fibrosis and cirrhosis",
        640.0,
        126.0,
        15.0,
        SLATE,
        Align::Center,
    ));
    d.push(band(640.0, 150.0, 56.0, 4.0, ACCENT));

    d.push(Item::icon("liver_healthy", 250.0, 338.0, 210.0, 156.0));
    d.push(Item::icon("liver_fibrotic", 640.0, 338.0, 210.0, 156.0));
    d.push(Item::icon("liver_cirrhotic", 1030.0, 338.0, 210.0, 156.0));

    let labels = ["Healthy", "Fibrosis", "Cirrhosis"];
    let captions = [
        "Regular tissue\narchitecture",
        "Scar tissue builds up\naround the vessels",
        "Extensive scarring,\nreduced function",
    ];
    for (i, cx) in [250.0f32, 640.0, 1030.0].iter().enumerate() {
        d.push(Item::text(labels[i], *cx, 458.0, 22.0, NAVY, Align::Center));
        d.push(Item::text(
            captions[i],
            *cx,
            508.0,
            13.0,
            SLATE,
            Align::Center,
        ));
    }
    d.push(arrow(430.0, 338.0, 96.0, 0.0));
    d.push(arrow(820.0, 338.0, 96.0, 0.0));

    d.push(card(640.0, 622.0, 720.0, 74.0));
    d.push(Item::icon("drugs", 330.0, 622.0, 62.0, 56.0));
    d.push(Item::text(
        "Early detection of fibrosis can prevent cirrhosis",
        375.0,
        622.0,
        15.0,
        NAVY,
        Align::Left,
    ));
    d.push(Item::text(
        "LabCanvas · icons from Bioicons, CC0",
        128.0,
        692.0,
        11.0,
        MUTED,
        Align::Left,
    ));
    d
}

pub fn template(index: usize) -> Doc {
    match index {
        0 => starter(),
        1 => crispr(),
        2 => bench(),
        3 => disease(),
        _ => Doc::blank(),
    }
}

pub fn template_infos() -> &'static [(&'static str, &'static str)] {
    &[
        ("Receptor signalling", "Three-step cell signalling poster"),
        ("CRISPR workflow", "Four steps from guide to edited cells"),
        ("Bench setup", "Imaging and assay equipment row"),
        ("Liver disease stages", "Healthy, fibrosis and cirrhosis"),
        ("Blank canvas", "An empty page with no labels or artwork"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_canvas_is_empty_and_survives_a_round_trip() {
        let doc = Doc::blank_canvas(1080.0, 1080.0, [250, 248, 242]);
        assert!(doc.items.is_empty());
        assert_eq!(doc.width, 1080.0);
        assert_eq!(doc.height, 1080.0);
        assert_eq!(doc.bg, [250, 248, 242]);

        let reopened = Doc::from_json(&doc.to_json()).expect("blank project should reload");
        assert!(reopened.items.is_empty());
        assert_eq!(reopened.bg, [250, 248, 242]);
    }
}
