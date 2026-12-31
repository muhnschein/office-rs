// SPDX-License-Identifier: LGPL-2.1-or-later
use super::script::stretches;
use crate::raster::Raster;
use kurbo::{Affine, BezPath, Rect, Shape};
use office_core::numbers;
use std::sync::Arc;
use vello_cpu::color::PremulRgba8;
use vello_cpu::{
    peniko, Image, ImageSource, PaintType, Pixmap, PixmapMut, RenderContext, RenderSettings, Resources,
};
use wordcraft_fonts::word::{line_metrics, resolve, Resolved};
use wordcraft_fonts::{feature, ligatures_are_ornament, shape_run, FaceRef, Feature, FontDb, ShapedGlyph};

const SLANT: f64 = -0.21;
const EMBOLDEN: f64 = 0.03;
const MOST_LAYERS: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font<'a> {
    pub family: &'a str,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
}

struct Glyph {
    face: usize,
    id: u32,
    x: f64,
    y: f64,
}

pub struct Line {
    glyphs: Vec<Glyph>,
    faces: Vec<Resolved>,
    size: f64,
    pub width: f64,
    pub up: f64,
    pub down: f64,
}

impl Line {
    pub fn set(text: &str, font: &Font, most: usize) -> Self {
        let text = text
            .char_indices()
            .nth(most)
            .and_then(|(end, _)| text.get(..end))
            .unwrap_or(text);
        let mut line = Self::empty(font);
        for (range, backwards) in stretches(text, None) {
            if let Some(text) = text.get(range) {
                line.push(text, font, backwards);
            }
        }
        line
    }

    pub fn stretch(text: &str, font: &Font, backwards: bool) -> Self {
        let mut line = Self::empty(font);
        line.push(text, font, backwards);
        line
    }

    fn empty(font: &Font) -> Self {
        let main = resolve(font.family, font.bold, font.italic);
        let (up, down) = line_metrics(main.face.get());
        let k = font.size / main.face.get().upem.max(1.0);
        Self {
            glyphs: Vec::new(),
            faces: vec![main],
            size: font.size,
            width: 0.0,
            up: up * k,
            down: down * k,
        }
    }

    fn push(&mut self, text: &str, font: &Font, backwards: bool) {
        let mut runs: Vec<(usize, &str)> = Vec::new();
        let (mut start, mut face) = (0, 0);
        for (at, c) in text.char_indices() {
            let wanted = self.face_for(c, font);
            if wanted != face {
                runs.extend(text.get(start..at).map(|run| (face, run)));
                (start, face) = (at, wanted);
            }
        }
        runs.extend(text.get(start..).map(|run| (face, run)));
        if backwards {
            runs.reverse();
        }
        for (face, run) in runs {
            self.push_run(run, face, backwards);
        }
    }

    pub fn height(&self) -> f64 {
        self.up + self.down
    }

    fn face_for(&mut self, c: char, font: &Font) -> usize {
        let Some(main) = self.faces.first().map(|main| main.face.get()) else {
            return 0;
        };
        if c.is_whitespace() || main.covers(c) {
            return 0;
        }
        let Some(found) = FontDb::global().fallback_styled(c, main.id(), font.bold, font.italic) else {
            return 0;
        };
        let face = FaceRef::of(&found);
        let known = self
            .faces
            .iter()
            .position(|r| r.face.get().id() == face.get().id());
        known.unwrap_or_else(|| {
            let added = self.faces.len();
            self.faces.push(Resolved {
                face,
                synth_bold: false,
                synth_italic: false,
                substituted: true,
                substituted_core: None,
            });
            added
        })
    }

    fn push_run(&mut self, run: &str, face: usize, backwards: bool) {
        let Some(resolved) = self.faces.get(face).filter(|_| !run.is_empty()) else {
            return;
        };
        let shaped = resolved.face.get();
        let k = self.size / shaped.upem.max(1.0);
        let mut glyphs = shape_run(shaped, run, &separate_letters(run), |c| c, backwards);
        if backwards {
            turn_round(&mut glyphs);
        }
        for glyph in glyphs {
            self.glyphs.push(Glyph {
                face,
                id: glyph.gid,
                x: self.width + f64::from(glyph.x_offset) * k,
                y: -f64::from(glyph.y_offset) * k,
            });
            self.width += f64::from(glyph.x_advance) * k;
        }
    }
}

fn turn_round(glyphs: &mut [ShapedGlyph]) {
    glyphs.reverse();
    for cluster in glyphs.chunk_by_mut(|a, b| a.cluster == b.cluster) {
        cluster.reverse();
    }
}

fn separate_letters(run: &str) -> Vec<Feature> {
    if !ligatures_are_ornament(run) {
        return Vec::new();
    }
    let off = ["-liga", "-clig", "-kern"];
    off.into_iter().filter_map(feature).collect()
}

pub fn opaque(c: [u8; 3]) -> peniko::Color {
    peniko::Color::from_rgba8(c[0], c[1], c[2], 255)
}

pub fn translucent(c: [u8; 4]) -> peniko::Color {
    peniko::Color::from_rgba8(c[0], c[1], c[2], c[3])
}

pub struct Ink {
    ctx: RenderContext,
    width: u16,
    height: u16,
    pub view: Affine,
    seen: Rect,
    layers: u32,
    pub letters: usize,
}

impl Ink {
    pub fn new(width: u32, height: u32, view: Affine) -> Self {
        let side = |v: u32| u16::try_from(v).unwrap_or(u16::MAX).max(1);
        let (width, height) = (side(width), side(height));
        let settings = RenderSettings {
            num_threads: 0,
            ..Default::default()
        };
        Self {
            ctx: RenderContext::new_with(width, height, settings),
            width,
            height,
            view,
            seen: Rect::new(0.0, 0.0, width.into(), height.into()),
            layers: 0,
            letters: 0,
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width.into(), self.height.into())
    }

    pub fn finish(mut self) -> Raster {
        Raster {
            width: self.width.into(),
            height: self.height.into(),
            rgba: self.render(),
        }
    }

    fn render(&mut self) -> Vec<u8> {
        self.ctx.flush();
        let pixels = usize::from(self.width).saturating_mul(self.height.into());
        let mut rgba = vec![0_u8; pixels.saturating_mul(4)];
        if let Some(pixels) = PixmapMut::new(self.width, self.height, &mut rgba) {
            self.ctx.render(pixels, &mut Resources::new());
        }
        rgba
    }

    fn flatten(&mut self) {
        let pixels = self.render();
        self.ctx.reset();
        self.layers = 0;
        self.lay(self.bounds(), &pixels);
    }

    #[allow(clippy::arithmetic_side_effects)]
    pub fn within(&mut self, inner: Affine, draw: impl FnOnce(&mut Self)) {
        let outer = self.view;
        self.view = outer * inner;
        draw(self);
        self.view = outer;
    }

    pub fn clipped(&mut self, clip: &Rect, draw: impl FnOnce(&mut Self)) {
        self.ctx.set_transform(self.view);
        self.ctx.push_clip_path(&clip.to_path(0.1));
        let seen = self.view.transform_rect_bbox(*clip).intersect(self.seen);
        let outer = std::mem::replace(&mut self.seen, seen);
        draw(self);
        self.seen = outer;
        self.ctx.pop_clip_path();
    }

    pub fn rect(&mut self, rect: Rect, colour: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(colour);
        self.ctx.fill_rect(&rect);
    }

    pub fn fill(&mut self, path: &BezPath, colour: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(colour);
        self.ctx.fill_path(path);
    }

    pub fn stroke(&mut self, path: &BezPath, width: f64, colour: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(colour);
        self.ctx.set_stroke(kurbo::Stroke::new(width));
        self.ctx.stroke_path(path);
    }

    pub fn painted(&mut self, rect: &Rect, paint: impl Into<PaintType>, placed: Affine) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(paint);
        self.ctx.set_paint_transform(placed);
        self.ctx.fill_rect(rect);
        self.ctx.reset_paint_transform();
    }

    pub fn picture(&mut self, rect: &Rect, picture: &Arc<Pixmap>) {
        let (width, height) = (f64::from(picture.width()), f64::from(picture.height()));
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(Image {
            image: ImageSource::Pixmap(Arc::clone(picture)),
            sampler: peniko::ImageSampler::default().with_quality(peniko::ImageQuality::Medium),
        });
        let fit = Affine::translate((rect.x0, rect.y0))
            .pre_scale_non_uniform(rect.width() / width, rect.height() / height);
        self.ctx.set_paint_transform(fit);
        self.ctx.fill_rect(rect);
        self.ctx.reset_paint_transform();
    }

    pub fn layer(&mut self, place: Rect, draw: impl FnOnce(Rect) -> Vec<u8>) {
        let place = place.expand().intersect(self.bounds());
        if place.is_zero_area() {
            return;
        }
        if self.layers == MOST_LAYERS {
            self.flatten();
        }
        self.layers = self.layers.saturating_add(1);
        self.lay(place, &draw(place));
    }

    fn lay(&mut self, place: Rect, pixels: &[u8]) {
        let pixels: Vec<PremulRgba8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| PremulRgba8 { r, g, b, a })
            .collect();
        let side = |length: f64| u16::try_from(numbers::pixels(length)).unwrap_or(u16::MAX);
        let (width, height) = (side(place.width()), side(place.height()));
        if pixels.len() != usize::from(width).saturating_mul(height.into()) {
            return;
        }
        let layer = Arc::new(Pixmap::from_parts(pixels, width, height));
        self.in_pixels(|ink| ink.picture(&place, &layer));
    }

    #[allow(clippy::arithmetic_side_effects)]
    pub fn line(&mut self, line: &Line, at: Affine, colour: peniko::Color) {
        self.ctx.set_paint(colour);
        for glyph in &line.glyphs {
            let Some(resolved) = line.faces.get(glyph.face) else {
                continue;
            };
            let face = resolved.face.get();
            let slant = if resolved.synth_italic { SLANT } else { 0.0 };
            let letter =
                Affine::scale(line.size / face.upem.max(1.0)) * Affine::new([1.0, 0.0, slant, 1.0, 0.0, 0.0]);
            let outline = FontDb::global().outline(face, glyph.id);
            let reach = outline.control_box();
            let strokes = if resolved.synth_bold { 2 } else { 1 };
            for stroke in 0..strokes {
                let x = glyph.x + f64::from(stroke) * EMBOLDEN * line.size;
                let place = self.view * at * Affine::translate((x, glyph.y)) * letter;
                if place.transform_rect_bbox(reach).overlaps(self.seen) {
                    self.ctx.set_transform(place);
                    self.ctx.fill_path(&outline);
                    self.letters = self.letters.saturating_add(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: Font = Font {
        family: "Calibri",
        size: 15.0,
        bold: false,
        italic: false,
    };

    #[test]
    fn a_line_stops_at_its_character_limit() {
        let endless = "ä".repeat(1_000_000);
        let line = Line::set(&endless, &FONT, 1024);
        assert_eq!(line.glyphs.len(), 1024);
        assert!((line.width - Line::set(&"ä".repeat(1024), &FONT, usize::MAX).width).abs() < 1e-9);
    }

    #[test]
    fn letters_the_font_lacks_come_from_another_one() {
        let line = Line::set("a字a", &FONT, 10);
        let faces: Vec<usize> = line.glyphs.iter().map(|glyph| glyph.face).collect();
        assert_eq!(faces, [0, line.faces.len() - 1, 0]);
        assert!(line.glyphs.windows(2).all(|pair| pair[0].x < pair[1].x));
    }

    #[test]
    fn letters_from_right_to_left_are_set_in_that_order() {
        let shown = |text: &str| {
            let line = Line::set(text, &FONT, 10);
            line.glyphs
                .iter()
                .map(|glyph| (glyph.face, glyph.id))
                .collect::<Vec<_>>()
        };
        let one = |text: &str| shown(text)[0];
        assert_ne!(one("א"), one("ב"));
        assert_eq!(shown("אב"), [one("ב"), one("א")]);
        assert_eq!(shown("1 אב"), [one("ב"), one("א"), (0, one(" ").1), one("1")]);
        assert_eq!(shown("a אב"), [one("a"), one(" "), one("ב"), one("א")]);
    }

    #[test]
    fn letters_neither_join_nor_move_together() {
        for text in ["AVAToffice", "ТАТоВ"] {
            let alone = |c: char| Line::set(&c.to_string(), &FONT, 1).width;
            let line = Line::set(text, &FONT, 100);
            assert_eq!(line.glyphs.len(), text.chars().count());
            assert!((line.width - text.chars().map(alone).sum::<f64>()).abs() < 1e-6);
        }
    }

    #[test]
    fn a_symbol_or_another_alphabet_does_not_join_letters_but_scripts_that_need_it_do() {
        for text in ["Office VAT ($)", "Office VAT (฿)", "office, ᵃ 事務所 офис"] {
            assert_eq!(separate_letters(text).len(), 3, "{text}");
        }
        for text in ["سلام", "नमस्ते", "ខ្មែរ", "👩\u{200d}🚀", "1\u{fe0f}\u{20e3}"]
        {
            assert_eq!(separate_letters(text).len(), 0, "{text}");
        }
    }

    #[test]
    fn nothing_outside_the_clip_is_painted() {
        let mut ink = Ink::new(8, 4, Affine::scale(2.0));
        ink.clipped(&Rect::new(1.0, 0.0, 2.0, 2.0), |ink| {
            ink.rect(Rect::new(0.0, 0.0, 4.0, 2.0), opaque([1, 2, 3]));
        });
        let raster = ink.finish();
        let row: Vec<u8> = (0..8)
            .filter_map(|x| raster.pixel(x, 1))
            .map(|pixel| pixel[3])
            .collect();
        assert_eq!(row, [0, 0, 255, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn many_layers_come_out_in_order_on_what_was_there() {
        let mut ink = Ink::new(40, 4, Affine::IDENTITY);
        ink.rect(Rect::new(0.0, 0.0, 40.0, 4.0), opaque([255; 3]));
        for step in 0..30_u8 {
            let left = f64::from(step);
            ink.layer(Rect::new(left, 1.0, left + 2.0, 2.0), |place| {
                [step, 0, 0, 255].repeat(numbers::whole(place.width() * place.height()))
            });
            assert!(ink.layers <= MOST_LAYERS);
        }
        let raster = ink.finish();
        let row: Vec<u8> = (0..30).filter_map(|x| raster.pixel(x, 1)).map(|p| p[0]).collect();
        assert_eq!(row, (0..30).collect::<Vec<u8>>());
        assert_eq!(raster.pixel(35, 1), Some([255; 4]));
        assert_eq!(raster.pixel(3, 0), Some([255; 4]));
    }
}
