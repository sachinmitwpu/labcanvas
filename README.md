# LabCanvas

LabCanvas is a free, open desktop tool for drawing life-science figures: pick
scientific icons from a built-in library, arrange them on a page with arrows and
labels, and export a high-resolution PNG. It's built for researchers and students
who need clear figures without a paid subscription.

## What it does

- **Icon library** with 241 openly licensed science icons (cells, organs,
  molecules, lab equipment, and more), searchable and filterable by category.
- **Templates** and a **New canvas** dialog with slide, square, A4 and custom
  page sizes, plus background colours and an optional grid.
- **Shapes and connectors**: rectangles, ellipses, lines, arrows and text.
- **Editing**: move, resize and rotate objects, duplicate, undo and redo,
  layers, and snapping to guides.
- **Export** to PNG at 1×, 2× or 3× resolution, rendered offscreen at full
  quality.
- **Save and open** your figures as project files.

## Installation

LabCanvas is written in Rust. You need the Rust toolchain, which includes
`cargo` (the build tool).

1. Install Rust from <https://rustup.rs> and follow the prompts.
2. Get the code:
   ```sh
   git clone https://github.com/sachinmitwpu/labcanvas.git
   cd labcanvas
   ```
3. Build and run:
   ```sh
   cargo run --release
   ```
   The first build downloads and compiles the dependencies, so it can take a
   few minutes. Later runs are fast.

To run the automated tests:

```sh
cargo test
```

### Requirements

- A recent stable Rust toolchain (install with rustup).
- A desktop that can open a window; the app is drawn with `eframe`.
- Tested on macOS only so far. Windows and Linux have not been checked.

## Usage

1. **Start a figure.** Click **+ New canvas** (or press ⌘N) and choose a page
   size and background, or open a template from the **Templates** tab.
2. **Add icons.** Use the **Icons** tab on the left: search or pick a category,
   then click an icon to place it on the page.
3. **Arrange and connect.** Drag to move, use the corner handles to resize and
   the round handle above an object to rotate. Choose the arrow tool to connect
   two items.
4. **Label it.** Use the text tool for captions and labels.
5. **Export.** Click **Export PNG** in the top bar and pick 1×, 2× or 3×.

### Keyboard shortcuts

| Keys | Action |
| --- | --- |
| ⌘N | New blank canvas |
| V · T · A · R · O · L · H | Select, text, arrow, rectangle, ellipse, line, pan |
| ⌘Z / ⌘⇧Z | Undo and redo |
| ⌘D | Duplicate the selection |
| Delete | Remove the selection |
| Arrow keys | Nudge by 1 px (hold Shift for 10 px) |
| Scroll | Zoom around the pointer |
| Shift + scroll | Pan sideways |
| Esc | Finish text, or deselect |

### Screenshot option (for testing)

```sh
cargo run -- --screenshot shot.png
```

Starts the app without taking focus, saves a PNG of the window after about 120
frames, and exits.

## Icon credits and licences

The icons come from three open libraries:

- **Bioicons** (CC0 1.0 — public domain dedication, no attribution required).
- **Reactome Icon Library** (CC BY 4.0). © CSHL, OICR and EBI.
- **DBCLS Togo Picture Gallery** (CC BY 4.0). © 2016 DBCLS TogoTV.

The font, Inter, is licensed under the SIL Open Font License 1.1. Full details
are in `assets/icons/CREDITS.md` and in the app under the **Image credits**
button in the Inspector panel.

## Project layout

- `src/` — application code (canvas, panels, dialogs, export).
- `assets/icons/` — the bundled SVG icons and their credits.
- `assets/fonts/` — the bundled Inter typeface and its licence.

## Status and limitations

- Early version: the core features work, but the interface is still being refined.
- Icons are simplified schematics, not scientifically exact depictions.
- The LabCanvas code is released under the MIT License (see `LICENSE`). The
  icons and font keep their own licences listed above.
