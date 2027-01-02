//! Renders the real interface to PNG files without a window, for visual
//! review: egui runs headlessly and its tessellated output is rasterised on
//! the CPU (egui's own blending, in gamma space). Not a pixel-exact copy of the
//! GPU renderer, but layout, text, colours and clipping are the same.
//!
//! ```sh
//! KOETA_UI_SNAPSHOTS=/tmp/ui HOME=$(mktemp -d) \
//!   cargo test -p studio-desktop ui_snapshot -- --ignored --nocapture
//! ```
use crate::{settings, shell::test_views, InspectorTab, Studio};
use eframe::egui::{self, epaint, Color32};
use std::{collections::HashMap, path::Path, time::Duration};

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
    linear: bool,
}

struct Screen {
    ctx: egui::Context,
    size: egui::Vec2,
    time: f64,
    textures: HashMap<egui::TextureId, Texture>,
    output: Option<egui::FullOutput>,
}

impl Screen {
    fn new(size: egui::Vec2, theme: settings::ThemeChoice) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let settings = settings::Settings {
            theme,
            follow_system_accessibility: false,
            reduce_motion: true,
            ..Default::default()
        };
        settings::apply(&ctx, &settings);
        Self {
            ctx,
            size,
            time: 0.0,
            textures: HashMap::new(),
            output: None,
        }
    }

    fn frame(&mut self, studio: &mut Studio, events: Vec<egui::Event>) {
        self.time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        studio.poll();
        let output = self.ctx.run(input, |ctx| {
            studio.workspace_ui(ctx);
            studio.character_builder_ui(ctx);
            studio.svg_import_ui(ctx);
            studio.unsaved_ui(ctx);
            studio.recovery_ui(ctx);
        });
        for (id, delta) in &output.textures_delta.set {
            self.update_texture(*id, delta);
        }
        self.output = Some(output);
    }

    /// Runs frames until background work (the stage picture) has settled.
    fn settle(&mut self, studio: &mut Studio) {
        for _ in 0..12 {
            self.frame(studio, vec![]);
            std::thread::sleep(Duration::from_millis(40));
        }
        // Artwork is composed on a worker; wait for its picture.
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while studio.waits_for_stage_picture() && std::time::Instant::now() < deadline {
            self.frame(studio, vec![]);
            std::thread::sleep(Duration::from_millis(40));
        }
        self.frame(studio, vec![]);
    }

    fn update_texture(&mut self, id: egui::TextureId, delta: &epaint::ImageDelta) {
        let (size, pixels): (_, Vec<Color32>) = match &delta.image {
            egui::ImageData::Color(image) => (image.size, image.pixels.clone()),
            egui::ImageData::Font(image) => (image.size, image.srgba_pixels(None).collect()),
        };
        let linear = delta.options.magnification == egui::TextureFilter::Linear;
        if let Some([x, y]) = delta.pos {
            let texture = self.textures.get_mut(&id).expect("partial update");
            for row in 0..size[1] {
                let start = (y + row) * texture.size[0] + x;
                texture.pixels[start..start + size[0]]
                    .copy_from_slice(&pixels[row * size[0]..(row + 1) * size[0]]);
            }
        } else {
            self.textures.insert(
                id,
                Texture {
                    size,
                    pixels,
                    linear,
                },
            );
        }
    }

    /// Clicks the enabled button or header with this accessibility label.
    fn click(&mut self, studio: &mut Studio, label: &str) -> bool {
        let Some(at) = self.output.as_ref().and_then(|output| {
            let update = output.platform_output.accesskit_update.as_ref()?;
            update.nodes.iter().find_map(|(_, node)| {
                let bounds = node.bounds()?;
                (node.label()? == label && !node.is_disabled()).then(|| {
                    egui::pos2(
                        ((bounds.x0 + bounds.x1) / 2.0) as f32,
                        ((bounds.y0 + bounds.y1) / 2.0) as f32,
                    )
                })
            })
        }) else {
            return false;
        };
        if !egui::Rect::from_min_size(egui::Pos2::ZERO, self.size).contains(at) {
            return false;
        }
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(studio, vec![egui::Event::PointerMoved(at)]);
        self.frame(studio, vec![button(true)]);
        self.frame(studio, vec![button(false)]);
        self.frame(studio, vec![egui::Event::PointerGone]);
        true
    }

    fn save_if_asked(&mut self, name: &str) {
        if let Some(root) = std::env::var_os("KOETA_UI_SNAPSHOTS") {
            self.save(&Path::new(&root).join(name));
        }
    }

    fn save(&mut self, path: &Path) {
        let output = self.output.as_ref().expect("a frame ran");
        let scale = output.pixels_per_point;
        let width = (self.size.x * scale).round() as usize;
        let height = (self.size.y * scale).round() as usize;
        let mut image = vec![[0.0f32; 4]; width * height];
        for primitive in self.ctx.tessellate(output.shapes.clone(), scale) {
            let epaint::Primitive::Mesh(mesh) = primitive.primitive else {
                continue;
            };
            let Some(texture) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = primitive.clip_rect;
            let min_x = (clip.min.x * scale).round().max(0.0) as usize;
            let min_y = (clip.min.y * scale).round().max(0.0) as usize;
            let max_x = ((clip.max.x * scale).round().max(0.0) as usize).min(width);
            let max_y = ((clip.max.y * scale).round().max(0.0) as usize).min(height);
            for triangle in mesh.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|i| mesh.vertices[triangle[i] as usize]);
                let p = v.map(|v| (v.pos.x * scale, v.pos.y * scale));
                let area =
                    (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
                if area.abs() < 1e-6 {
                    continue;
                }
                let lo = |a: f32, b: f32, c: f32| a.min(b).min(c).floor().max(0.0) as usize;
                let hi = |a: f32, b: f32, c: f32| a.max(b).max(c).ceil().max(0.0) as usize;
                let x_range =
                    lo(p[0].0, p[1].0, p[2].0).max(min_x)..hi(p[0].0, p[1].0, p[2].0).min(max_x);
                let y_range =
                    lo(p[0].1, p[1].1, p[2].1).max(min_y)..hi(p[0].1, p[1].1, p[2].1).min(max_y);
                // A shared edge belongs to one triangle only, or translucent
                // fills would show seams.
                let sign = area.signum();
                let edges = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| {
                    let dx = (p[b].0 - p[a].0) * sign;
                    let dy = (p[b].1 - p[a].1) * sign;
                    (a, dx, dy, dy < 0.0 || (dy == 0.0 && dx > 0.0))
                });
                for y in y_range {
                    for x in x_range.clone() {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let mut w = [0.0f32; 3];
                        let mut inside = true;
                        for (i, (a, dx, dy, owns)) in edges.iter().enumerate() {
                            let e = dx * (py - p[*a].1) - dy * (px - p[*a].0);
                            if e < 0.0 || (e == 0.0 && !owns) {
                                inside = false;
                                break;
                            }
                            w[i] = e / area.abs();
                        }
                        if !inside {
                            continue;
                        }
                        let mix = |f: &dyn Fn(&epaint::Vertex) -> f32| {
                            w[0] * f(&v[0]) + w[1] * f(&v[1]) + w[2] * f(&v[2])
                        };
                        let texel = sample(texture, mix(&|v| v.uv.x), mix(&|v| v.uv.y));
                        let source: [f32; 4] = std::array::from_fn(|c| {
                            mix(&|v| f32::from(v.color.to_array()[c])) * texel[c] / 255.0
                        });
                        let target = &mut image[y * width + x];
                        let rest = 1.0 - source[3] / 255.0;
                        for c in 0..4 {
                            target[c] = source[c] + target[c] * rest;
                        }
                    }
                }
            }
        }
        let bytes: Vec<u8> = image
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]].map(|v| v.round().clamp(0.0, 255.0) as u8))
            .collect();
        let file = std::fs::File::create(path).expect("snapshot file");
        let mut encoder = png::Encoder::new(file, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&bytes))
            .expect("snapshot image");
    }
}

fn sample(texture: &Texture, u: f32, v: f32) -> [f32; 4] {
    let [width, height] = texture.size;
    let at = |x: isize, y: isize| {
        let x = x.clamp(0, width as isize - 1) as usize;
        let y = y.clamp(0, height as isize - 1) as usize;
        texture.pixels[y * width + x].to_array().map(f32::from)
    };
    let (x, y) = (u * width as f32 - 0.5, v * height as f32 - 0.5);
    if !texture.linear {
        return at(x.round() as isize, y.round() as isize);
    }
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as isize, y0 as isize);
    let [a, b, c, d] = [
        at(x0, y0),
        at(x0 + 1, y0),
        at(x0, y0 + 1),
        at(x0 + 1, y0 + 1),
    ];
    std::array::from_fn(|i| {
        (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
    })
}

/// The Finnish example the application starts with, on the given view.
fn example() -> Studio {
    let mut studio = Studio::default();
    studio.start_with_example();
    studio.welcome.open = false;
    studio
}

fn view_name(view: test_views::View) -> String {
    let mut name = format!("{:?}", view.stage).to_lowercase();
    if view.expert {
        name.push_str("-expert");
    }
    match view.tab {
        InspectorTab::Edit => {}
        InspectorTab::Speech => name.push_str("-speech"),
        InspectorTab::Advanced => name.push_str("-advanced"),
    }
    if view.editor_tab {
        name.push_str("-text");
    }
    if !view.characters {
        name.push_str("-sets");
    }
    if view.settings {
        name.push_str("-project-settings");
    }
    name
}

#[test]
#[ignore = "writes PNG files for manual visual review"]
fn ui_snapshot() {
    let root = std::path::PathBuf::from(
        std::env::var_os("KOETA_UI_SNAPSHOTS").expect("set KOETA_UI_SNAPSHOTS"),
    );
    std::fs::create_dir_all(&root).expect("output folder");
    let themes = [
        ("dark", settings::ThemeChoice::Dark),
        ("light", settings::ThemeChoice::Light),
    ];
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1440.0, 900.0)] {
        for (theme_name, theme) in themes {
            let prefix = format!("{}x{}-{theme_name}", size.x, size.y);
            let path = |name: &str| root.join(format!("{prefix}-{name}.png"));
            for view in test_views::all() {
                let mut studio = example();
                view.apply(&mut studio);
                let mut screen = Screen::new(size, theme);
                screen.settle(&mut studio);
                screen.save(&path(&view_name(view)));
            }
            type Open = fn(&mut Studio);
            let dialogs: [(&str, Open); 5] = [
                ("dialog-settings", |s| s.settings.window_open = true),
                ("dialog-help", |s| s.help_open = true),
                ("dialog-about", |s| s.about_open = true),
                ("dialog-welcome", |s| s.welcome.show_window()),
                ("dialog-unsaved", |s| {
                    s.source.push('\n');
                    s.request_discard(crate::unsaved_guard::Action::SoundCheck);
                }),
            ];
            for (name, open) in dialogs {
                let mut studio = example();
                open(&mut studio);
                let mut screen = Screen::new(size, theme);
                screen.settle(&mut studio);
                screen.save(&path(name));
            }
        }
    }
    // Whole panels: a tall window shows what the inspector holds below the fold,
    // first closed and then with sections opened.
    let tall = egui::vec2(1440.0, 2200.0);
    for view in test_views::all() {
        let mut studio = example();
        view.apply(&mut studio);
        let mut screen = Screen::new(tall, settings::ThemeChoice::Dark);
        screen.settle(&mut studio);
        screen.save(&root.join(format!("tall-{}.png", view_name(view))));
        let mut opened = 0;
        for section in crate::tooltip_audit::SECTION_HEADERS {
            if screen.click(&mut studio, section) {
                opened += 1;
            }
        }
        if opened > 0 {
            screen.settle(&mut studio);
            screen.save(&root.join(format!("open-{}.png", view_name(view))));
        }
    }
}

/// With every section open, nothing in any panel reaches past the panel's
/// right edge: a row that is too wide also stops the text under it from
/// wrapping, and both are cut off.
#[test]
fn panels_keep_their_content_inside_their_width() {
    let size = egui::vec2(1280.0, 2400.0);
    let mut clipped = Vec::new();
    for view in test_views::all() {
        let mut studio = example();
        view.apply(&mut studio);
        let mut screen = Screen::new(size, settings::ThemeChoice::Dark);
        for _ in 0..3 {
            screen.frame(&mut studio, vec![]);
        }
        // As it opens, then with the other sections opened (which closes the
        // few that start open).
        overflow(&screen, &studio, view, &mut clipped);
        for section in crate::tooltip_audit::SECTION_HEADERS {
            screen.click(&mut studio, section);
        }
        // Opening animates for a few frames.
        for _ in 0..6 {
            screen.frame(&mut studio, vec![]);
        }
        overflow(&screen, &studio, view, &mut clipped);
    }
    assert!(clipped.is_empty(), "clipped:\n{}", clipped.join("\n"));
}

fn overflow(screen: &Screen, studio: &Studio, view: test_views::View, clipped: &mut Vec<String>) {
    let rects = studio.last_rects.expect("a frame was laid out");
    let output = screen.output.as_ref().expect("a frame ran");
    let nodes = &output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes;
    // The settings window floats over the project list.
    let left = rects.left.filter(|_| !view.settings);
    for panel in [left, rects.right].into_iter().flatten() {
        for (_, node) in nodes {
            // The text runs of a field scroll inside it; labels cover the rest.
            if node.role() == egui::accesskit::Role::TextRun {
                continue;
            }
            let (Some(b), Some(label)) = (node.bounds(), node.label().or(node.value())) else {
                continue;
            };
            let (x0, x1, y0) = (b.x0 as f32, b.x1 as f32, b.y0 as f32);
            if panel.x_range().contains(x0 + 1.0)
                && panel.y_range().contains(y0 + 1.0)
                && x1 > panel.right() + 0.5
            {
                clipped.push(format!(
                    "{}: {label} ({x1} > {})",
                    view_name(view),
                    panel.right()
                ));
            }
        }
    }
}

/// The character tracks end above the audio section: they once grew past the
/// timeline panel and covered its header, which then could not be clicked.
#[test]
fn the_timeline_audio_section_opens_in_short_windows() {
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1440.0, 900.0)] {
        let mut studio = example();
        let mut screen = Screen::new(size, settings::ThemeChoice::Dark);
        screen.settle(&mut studio);
        let shows = |screen: &Screen| {
            let output = screen.output.as_ref().expect("a frame ran");
            let update = output.platform_output.accesskit_update.as_ref().unwrap();
            update.nodes.iter().any(|(_, node)| {
                node.label()
                    .or(node.value())
                    .is_some_and(|text| text.starts_with("Valmistele kohtauksen ääni, niin"))
            })
        };
        assert!(!shows(&screen));
        assert!(screen.click(&mut studio, "Kohtauksen ääni ja yhdistetty aaltomuoto"));
        screen.settle(&mut studio);
        assert!(
            shows(&screen),
            "{size:?}: the click did not open the section"
        );
        // Open, the header is still on top and closes the section again.
        assert!(screen.click(&mut studio, "Kohtauksen ääni ja yhdistetty aaltomuoto"));
        screen.settle(&mut studio);
        assert!(
            !shows(&screen),
            "{size:?}: the open section cannot be closed"
        );
        assert!(screen.click(&mut studio, "Kohtauksen ääni ja yhdistetty aaltomuoto"));
        screen.settle(&mut studio);
        screen.save_if_asked(&format!("open-audio-{}x{}.png", size.x, size.y));
    }
}

impl Studio {
    fn waits_for_stage_picture(&self) -> bool {
        matches!(
            self.stage,
            crate::shell::Stage::Cast | crate::shell::Stage::Preview | crate::shell::Stage::Export
        ) && self
            .native_canvas
            .as_ref()
            .is_some_and(|canvas| canvas.texture.is_none() && canvas.failed.is_none())
    }
}
