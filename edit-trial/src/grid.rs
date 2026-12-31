use gridcraft_chart::{HAlign as ChartH, Measure, Prim, VAlign as ChartV};
use gridcraft_engine::cf::CfCache;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{
    BorderLine, BorderStyle, Color, HAlign, PatternType, Sheet, Style, Underline, VAlign, Workbook,
};
use kurbo::{Affine, BezPath, Rect, Shape};
use vello_cpu::{PixmapMut, RenderContext, RenderSettings, Resources, peniko};
use wordcraft_fonts::word::{Resolved, line_metrics, resolve};
use wordcraft_fonts::{FontDb, shape};

const PT_TO_PX: f64 = 96.0 / 72.0;
const PAD: f64 = 3.0;
const MAX_CHARS: usize = 1024;
const MAX_ROWS: u32 = 1_048_576;

pub struct Paint<'a> {
    pub wb: &'a Workbook,
}

struct Look {
    style: Style,
    fill: Option<[u8; 3]>,
    bar: Option<(f32, [u8; 3])>,
}

struct Cell {
    at: CellRef,
    rect: Rect,
    look: Look,
}

struct Line {
    glyphs: Vec<(u32, u32, f64, f64)>,
    faces: Vec<Resolved>,
    size: f64,
    width: f64,
}

impl Measure for FontDbMeasure {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        set_line(text, "Calibri", f64::from(size), bold, false).width as f32
    }
}

struct FontDbMeasure;

fn set_line(text: &str, family: &str, size: f64, bold: bool, italic: bool) -> Line {
    let text = text
        .char_indices()
        .nth(MAX_CHARS)
        .map_or(text, |(end, _)| &text[..end]);
    let main = resolve(family, bold, italic);
    let mut faces = vec![main];
    let mut glyphs = Vec::new();
    let mut x = 0.0;
    let mut run = String::new();
    let mut run_face = 0usize;
    let mut flush = |run: &mut String, face_ix: usize, faces: &[Resolved], x: &mut f64| {
        if run.is_empty() {
            return;
        }
        let face = faces[face_ix].face.get();
        let k = size / face.upem.max(1.0);
        for g in shape(face, run, &[], |c| c) {
            glyphs.push((
                face_ix as u32,
                g.gid,
                *x + f64::from(g.x_offset) * k,
                -f64::from(g.y_offset) * k,
            ));
            *x += f64::from(g.x_advance) * k;
        }
        run.clear();
    };
    for c in text.chars() {
        let covered = main.face.get().covers(c) || c.is_whitespace();
        let want = if covered {
            0
        } else {
            match FontDb::global().fallback_styled(c, main.face.get().id(), bold, italic) {
                Some(f) => {
                    let face = wordcraft_fonts::FaceRef::of(&f);
                    match faces.iter().position(|r| r.face.get().id() == face.get().id()) {
                        Some(i) => i,
                        None => {
                            faces.push(Resolved {
                                face,
                                synth_bold: false,
                                synth_italic: false,
                                substituted: true,
                                substituted_core: None,
                            });
                            faces.len() - 1
                        }
                    }
                }
                None => 0,
            }
        };
        if want != run_face {
            flush(&mut run, run_face, &faces, &mut x);
            run_face = want;
        }
        run.push(c);
    }
    flush(&mut run, run_face, &faces, &mut x);
    Line {
        glyphs,
        faces,
        size,
        width: x,
    }
}

fn rgb(c: [u8; 3]) -> peniko::Color {
    peniko::Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn rgba(c: [u8; 4]) -> peniko::Color {
    peniko::Color::from_rgba8(c[0], c[1], c[2], c[3])
}

struct Painter {
    ctx: RenderContext,
    view: Affine,
}

impl Painter {
    fn fill(&mut self, r: Rect, c: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(c);
        self.ctx.fill_rect(&r);
    }

    fn path(&mut self, p: &BezPath, c: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(c);
        self.ctx.fill_path(p);
    }

    fn stroke(&mut self, p: &BezPath, width: f64, c: peniko::Color) {
        self.ctx.set_transform(self.view);
        self.ctx.set_paint(c);
        self.ctx.set_stroke(kurbo::Stroke::new(width));
        self.ctx.stroke_path(p);
    }

    fn line(&mut self, line: &Line, x: f64, baseline: f64, turn: f64, c: peniko::Color) {
        self.ctx.set_paint(c);
        let origin = self.view * Affine::translate((x, baseline)) * Affine::rotate(turn);
        for (face_ix, gid, gx, gy) in &line.glyphs {
            let r = &line.faces[*face_ix as usize];
            let face = r.face.get();
            let k = line.size / face.upem.max(1.0);
            let slant = if r.synth_italic {
                Affine::new([1.0, 0.0, -0.21, 1.0, 0.0, 0.0])
            } else {
                Affine::IDENTITY
            };
            self.ctx
                .set_transform(origin * Affine::translate((*gx, *gy)) * Affine::scale(k) * slant);
            let outline = FontDb::global().outline(face, *gid);
            self.ctx.fill_path(&outline);
            if r.synth_bold {
                self.ctx.set_transform(
                    origin * Affine::translate((*gx + 0.03 * line.size, *gy)) * Affine::scale(k) * slant,
                );
                self.ctx.fill_path(&outline);
            }
        }
    }
}

fn look(wb: &Workbook, si: usize, sh: &Sheet, c: CellRef, cf: &mut CfCache) -> Look {
    let mut style = match sh.table_at(c) {
        Some(t) => gridcraft_engine::tables::table_cell_shown_style(wb, si, t, cf.table_edges(sh, t), c),
        None => wb.styles.get(sh.style_id(c)).clone(),
    };
    let cond = cf.look(wb, si, c);
    if let Some(d) = cond.as_ref().and_then(|l| l.style.as_ref()) {
        if d.fill.pattern != PatternType::None {
            style.fill = d.fill;
        }
        if d.font.color != Color::Auto {
            style.font.color = d.font.color;
        }
        style.font.bold |= d.font.bold;
        style.font.italic |= d.font.italic;
    }
    let mix = |a: u8, b: u8| ((u16::from(a) + u16::from(b) * 3) / 4) as u8;
    let mut fill = match style.fill.pattern {
        PatternType::None => None,
        PatternType::Solid => style.fill.fg.resolve(&wb.theme),
        _ => {
            let f = style.fill.fg.resolve(&wb.theme).unwrap_or([0; 3]);
            let b = style.fill.bg.resolve(&wb.theme).unwrap_or([255; 3]);
            Some([mix(f[0], b[0]), mix(f[1], b[1]), mix(f[2], b[2])])
        }
    };
    if let Some(s) = cond.as_ref().and_then(|l| l.scale_fill) {
        fill = Some(s);
    }
    let bar = cond.as_ref().and_then(|l| l.bar).map(|(f, c, _)| (f, c));
    Look { style, fill, bar }
}

fn starts(n: u32, size: impl Fn(u32) -> f32) -> Vec<f64> {
    let mut at = 0.0;
    let mut out = Vec::with_capacity(n as usize + 1);
    out.push(0.0);
    for i in 0..n {
        at += f64::from(size(i));
        out.push(at);
    }
    out
}

fn wrap(text: &str, max: f64, measure: impl Fn(&str) -> f64) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            let joined = format!("{line}{word}");
            if line.is_empty() || measure(joined.trim_end()) <= max {
                line = joined;
            } else {
                out.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        out.push(line);
    }
    out
}

impl Paint<'_> {
    fn wb(&self) -> &Workbook {
        self.wb
    }

    pub fn viewport(&self, si: usize, left: f64, top: f64, width: u32, height: u32, scale: f64) -> Vec<u8> {
        let (w16, h16) = (width.min(16_000) as u16, height.min(16_000) as u16);
        let ctx = RenderContext::new_with(
            w16,
            h16,
            RenderSettings {
                num_threads: 0,
                ..Default::default()
            },
        );
        let mut p = Painter {
            ctx,
            view: Affine::scale(scale) * Affine::translate((-left, -top)),
        };
        let (vw, vh) = (f64::from(width) / scale, f64::from(height) / scale);
        p.fill(Rect::new(left, top, left + vw, top + vh), rgb([255; 3]));
        if let Some(sh) = self.wb().sheet(si) {
            self.paint(&mut p, si, sh, Rect::new(left, top, left + vw, top + vh));
        }
        p.ctx.flush();
        let mut rgba = vec![0u8; usize::from(w16) * usize::from(h16) * 4];
        if let Some(pm) = PixmapMut::new(w16, h16, &mut rgba) {
            p.ctx.render(pm, &mut Resources::new());
        }
        rgba
    }

    fn paint(&self, p: &mut Painter, si: usize, sh: &Sheet, view: Rect) {
        let used = sh.used_range();
        let last_col = used.map_or(0, |r| r.end.col) + 64;
        let xs = starts(last_col.min(16_384), |c| sh.col_width(c));
        let mut row_top = 0.0;
        let mut first_row = 0;
        while row_top + f64::from(sh.row_height(first_row)) <= view.y0 && first_row < MAX_ROWS {
            row_top += f64::from(sh.row_height(first_row));
            first_row += 1;
        }
        let mut ys = vec![row_top];
        let mut last_row = first_row;
        while ys.last().copied().unwrap_or(0.0) < view.y1 && last_row < MAX_ROWS {
            ys.push(ys.last().copied().unwrap_or(0.0) + f64::from(sh.row_height(last_row)));
            last_row += 1;
        }
        let c0 = xs.partition_point(|x| *x <= view.x0).saturating_sub(1) as u32;
        let c1 = (xs.partition_point(|x| *x < view.x1) as u32).min(xs.len() as u32 - 1);
        let y_of = |r: u32| -> f64 {
            if r >= first_row {
                match ys.get((r - first_row) as usize) {
                    Some(y) => *y,
                    None => {
                        ys.last().copied().unwrap_or(0.0)
                            + (last_row..r).map(|i| f64::from(sh.row_height(i))).sum::<f64>()
                    }
                }
            } else {
                row_top - (r..first_row).map(|i| f64::from(sh.row_height(i))).sum::<f64>()
            }
        };
        let x_of = |c: u32| xs.get(c as usize).or(xs.last()).copied().unwrap_or(0.0);
        let rect_of = |r: RangeRef| {
            Rect::new(
                x_of(r.start.col),
                y_of(r.start.row),
                x_of(r.end.col + 1),
                y_of(r.end.row + 1),
            )
        };

        if sh.show_gridlines {
            let grey = rgb([0xD9; 3]);
            for c in c0..=c1 {
                p.fill(Rect::new(x_of(c) - 0.5, view.y0, x_of(c), view.y1), grey);
            }
            for y in &ys {
                p.fill(Rect::new(view.x0, *y - 0.5, view.x1, *y), grey);
            }
        }

        let seen = RangeRef::new(CellRef::new(first_row, c0), CellRef::new(last_row, c1));
        let merges: Vec<RangeRef> = sh
            .merges
            .iter()
            .filter(|m| m.intersects(&seen))
            .copied()
            .collect();
        let mut cf = CfCache::new();
        let mut cells = Vec::new();
        for m in &merges {
            cells.push(Cell {
                at: m.start,
                rect: rect_of(*m),
                look: look(self.wb(), si, sh, m.start, &mut cf),
            });
        }
        let reach = c0.saturating_sub(12);
        for r in first_row..last_row {
            if sh.row_height(r) <= 0.0 {
                continue;
            }
            for c in reach..c1 {
                let at = CellRef::new(r, c);
                if sh.col_width(c) <= 0.0 || merges.iter().any(|m| m.contains(at)) {
                    continue;
                }
                cells.push(Cell {
                    at,
                    rect: rect_of(RangeRef::new(at, at)),
                    look: look(self.wb(), si, sh, at, &mut cf),
                });
            }
        }
        for c in &cells {
            if let Some(f) = c.look.fill {
                p.fill(c.rect, rgb(f));
            }
            if let Some((frac, colour)) = c.look.bar {
                let r = c.rect.inset(-2.0);
                p.fill(
                    Rect::new(r.x0, r.y0, r.x0 + r.width() * f64::from(frac), r.y1),
                    rgb(colour),
                );
            }
        }
        for c in &cells {
            self.text(p, sh, c, &merges, c1, &x_of);
        }
        for c in &cells {
            self.borders(p, c);
        }
        for ch in &sh.charts {
            let (x, y) = (
                x_of(ch.anchor.cell.col) + f64::from(ch.anchor.dx),
                y_of(ch.anchor.cell.row) + f64::from(ch.anchor.dy),
            );
            let (w, h) = (ch.anchor.width, ch.anchor.height);
            if Rect::new(x, y, x + f64::from(w), y + f64::from(h)).overlaps(view) {
                let data = gridcraft_chart::resolve(self.wb(), si, ch);
                let prims = gridcraft_chart::render(ch, &data, w, h, &FontDbMeasure);
                let outer = p.view;
                p.view = outer * Affine::translate((x, y));
                p.fill(Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), rgb([255; 3]));
                chart(p, &prims);
                p.view = outer;
            }
        }
    }

    fn text(
        &self,
        p: &mut Painter,
        sh: &Sheet,
        c: &Cell,
        merges: &[RangeRef],
        c1: u32,
        x_of: &dyn Fn(u32) -> f64,
    ) {
        let v = sh.value(c.at);
        if v.is_empty() {
            return;
        }
        let st = &c.look.style;
        let shown = gridcraft_engine::display::format(&v, st.num_fmt.as_str(), self.wb());
        if shown.text.is_empty() {
            return;
        }
        let size = f64::from(st.font.size) * PT_TO_PX;
        let set = |t: &str| set_line(t, &st.font.name, size, st.font.bold, st.font.italic);
        let ink = shown
            .color
            .and_then(|k| k.rgb())
            .or_else(|| st.font.color.resolve(&self.wb().theme))
            .unwrap_or([0; 3]);
        let room = c.rect.width() - 2.0 * PAD;
        let numeric = matches!(v, Value::Number(_));
        let mut lines: Vec<Line> = if st.align.wrap && !numeric {
            wrap(&shown.text, room, |t| set(t).width)
                .iter()
                .map(|t| set(t))
                .collect()
        } else {
            vec![set(&shown.text.replace('\n', " "))]
        };
        if numeric && lines[0].width > room + 1.0 {
            let n = v.as_f64().unwrap_or(0.0);
            let digit = set("0").width.max(1.0);
            let chars = (room / digit).floor().max(1.0) as usize;
            let short = (st.num_fmt.as_str() == "General")
                .then(|| gridcraft_engine::numfmt::format_general_fit_in(n, chars.min(11), self.wb().region))
                .flatten();
            lines = vec![set(&short.unwrap_or_else(|| "#".repeat(chars)))];
        }
        let h = match st.align.h {
            HAlign::General if shown.numeric => HAlign::Right,
            HAlign::General if matches!(v, Value::Bool(_) | Value::Error(_)) => HAlign::Center,
            HAlign::General => HAlign::Left,
            other => other,
        };
        let (up, down) = line_metrics(lines[0].faces[0].face.get());
        let k = size / lines[0].faces[0].face.get().upem.max(1.0);
        let (up, down) = (up * k, down * k);
        let pitch = up + down;
        let block = pitch * lines.len() as f64;
        let y0 = match st.align.v {
            VAlign::Top => c.rect.y0 + 1.0,
            VAlign::Center | VAlign::Distributed | VAlign::Justify => c.rect.center().y - block / 2.0,
            VAlign::Bottom => c.rect.y1 - block - 1.0,
        };
        let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
        let free = |col: u32| {
            let at = CellRef::new(c.at.row, col);
            sh.value(at).is_empty() && !merges.iter().any(|m| m.contains(at))
        };
        let mut clip = c.rect;
        let merged = merges.iter().any(|m| m.contains(c.at));
        if !numeric && !st.align.wrap && !merged && widest > room {
            let mut col = c.at.col + 1;
            while matches!(h, HAlign::Left | HAlign::Center)
                && clip.x1 < c.rect.x0 + widest + 2.0 * PAD
                && col < c1
                && free(col)
            {
                col += 1;
                clip.x1 = x_of(col);
            }
            let mut col = c.at.col;
            while matches!(h, HAlign::Right | HAlign::Center)
                && clip.x0 > c.rect.x1 - widest - 2.0 * PAD
                && col > 0
                && free(col - 1)
            {
                col -= 1;
                clip.x0 = x_of(col);
            }
        }
        p.ctx.set_transform(p.view);
        p.ctx.push_clip_path(&clip.to_path(0.1));
        let turn = if (-90..=90).contains(&st.align.rotation) {
            -f64::from(st.align.rotation).to_radians()
        } else {
            0.0
        };
        for (i, l) in lines.iter().enumerate() {
            let x = match h {
                HAlign::Right => c.rect.x1 - PAD - l.width - f64::from(st.align.indent) * 9.0,
                HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => {
                    c.rect.center().x - l.width / 2.0
                }
                _ => c.rect.x0 + PAD + f64::from(st.align.indent) * 9.0,
            };
            let baseline = y0 + up + pitch * i as f64;
            if turn == 0.0 {
                p.line(l, x, baseline, 0.0, rgb(ink));
                if st.font.underline != Underline::None {
                    p.fill(
                        Rect::new(x, baseline + 1.5, x + l.width, baseline + 2.5),
                        rgb(ink),
                    );
                }
                if st.font.strike {
                    p.fill(
                        Rect::new(x, baseline - up * 0.3, x + l.width, baseline - up * 0.3 + 1.0),
                        rgb(ink),
                    );
                }
            } else {
                p.line(l, c.rect.center().x + up / 3.0, c.rect.y1 - PAD, turn, rgb(ink));
            }
        }
        p.ctx.pop_clip_path();
    }

    fn borders(&self, p: &mut Painter, c: &Cell) {
        let (b, r) = (&c.look.style.borders, c.rect);
        let edge = |l: &BorderLine| {
            let w = match l.style {
                BorderStyle::None => 0.0,
                BorderStyle::Hair => 0.5,
                BorderStyle::Medium
                | BorderStyle::MediumDashed
                | BorderStyle::MediumDashDot
                | BorderStyle::MediumDashDotDot => 2.0,
                BorderStyle::Thick | BorderStyle::Double => 3.0,
                _ => 1.0,
            };
            (w / 2.0, rgb(l.color.resolve(&self.wb().theme).unwrap_or([0; 3])))
        };
        for (line, from, to) in [
            (&b.left, (r.x0, r.y0), (r.x0, r.y1)),
            (&b.right, (r.x1, r.y0), (r.x1, r.y1)),
            (&b.top, (r.x0, r.y0), (r.x1, r.y0)),
            (&b.bottom, (r.x0, r.y1), (r.x1, r.y1)),
        ] {
            let (half, colour) = edge(line);
            if half > 0.0 {
                p.fill(
                    Rect::new(from.0 - half, from.1 - half, to.0 + half, to.1 + half),
                    colour,
                );
            }
        }
    }
}

pub fn extent(sh: &Sheet) -> (f32, f32) {
    let Some(u) = sh.used_range() else {
        return (1.0, 1.0);
    };
    let mut w: f32 = (0..=u.end.col).map(|c| sh.col_width(c)).sum();
    let mut h: f32 = (0..=u.end.row).map(|r| sh.row_height(r)).sum();
    for ch in &sh.charts {
        let x: f32 = (0..ch.anchor.cell.col).map(|c| sh.col_width(c)).sum();
        let y: f32 = (0..ch.anchor.cell.row).map(|r| sh.row_height(r)).sum();
        w = w.max(x + ch.anchor.dx + ch.anchor.width);
        h = h.max(y + ch.anchor.dy + ch.anchor.height);
    }
    (w, h)
}

fn poly(pts: &[[f32; 2]], close: bool) -> BezPath {
    let mut b = BezPath::new();
    for (i, q) in pts.iter().enumerate() {
        let q = (f64::from(q[0]), f64::from(q[1]));
        if i == 0 { b.move_to(q) } else { b.line_to(q) }
    }
    if close {
        b.close_path();
    }
    b
}

fn chart(p: &mut Painter, prims: &[Prim]) {
    for prim in prims {
        let (path, fill, stroke) = match prim {
            Prim::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                radius,
            } => {
                let r = Rect::new(f64::from(*x), f64::from(*y), f64::from(x + w), f64::from(y + h));
                (r.to_rounded_rect(f64::from(*radius)).to_path(0.1), *fill, *stroke)
            }
            Prim::Line {
                pts, color, width, ..
            } => (poly(pts, false), None, Some((*color, *width))),
            Prim::Polygon { pts, fill, stroke } => (poly(pts, true), Some(*fill), *stroke),
            Prim::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
            } => (
                kurbo::Circle::new((f64::from(*cx), f64::from(*cy)), f64::from(*r)).to_path(0.1),
                *fill,
                *stroke,
            ),
            Prim::Wedge {
                cx,
                cy,
                r_outer,
                r_inner,
                a0,
                a1,
                fill,
                stroke,
            } => {
                let s = kurbo::CircleSegment::new(
                    (f64::from(*cx), f64::from(*cy)),
                    f64::from(*r_outer),
                    f64::from(*r_inner),
                    f64::from(*a0) - std::f64::consts::FRAC_PI_2,
                    f64::from(a1 - a0),
                );
                (s.to_path(0.1), Some(*fill), *stroke)
            }
            Prim::Text {
                x,
                y,
                text,
                size,
                color,
                bold,
                align,
                valign,
                rotation,
            } => {
                let l = set_line(text, "Calibri", f64::from(*size), *bold, false);
                let dx = match align {
                    ChartH::Left => 0.0,
                    ChartH::Center => -l.width / 2.0,
                    ChartH::Right => -l.width,
                };
                let dy = l.size
                    * match valign {
                        ChartV::Top => 0.8,
                        ChartV::Middle => 0.3,
                        ChartV::Bottom => -0.2,
                    };
                let outer = p.view;
                p.view = outer
                    * Affine::translate((f64::from(*x), f64::from(*y)))
                    * Affine::rotate(f64::from(*rotation));
                p.line(&l, dx, dy, 0.0, rgba(*color));
                p.view = outer;
                continue;
            }
        };
        if let Some(f) = fill {
            p.path(&path, rgba(f));
        }
        if let Some((c, w)) = stroke {
            p.stroke(&path, f64::from(w), rgba(c));
        }
    }
}
