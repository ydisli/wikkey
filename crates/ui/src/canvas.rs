//! A software canvas. Every shape is drawn from its distance function, one pixel at a
//! time, so edges are smooth without a general polygon rasteriser.

#[derive(Copy, Clone, PartialEq, Debug, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[derive(Copy, Clone, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub const EVERYTHING: Rect = Rect { x: -1e6, y: -1e6, w: 2e6, h: 2e6 };
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn center(self) -> Point {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn inset(self, d: f32) -> Rect {
        rect(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn inset_xy(self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0))
    }
    pub fn offset(self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn scale(self, s: f32) -> Rect {
        rect(self.x * s, self.y * s, self.w * s, self.h * s)
    }
    pub fn intersect(self, o: Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        rect(x, y, (r - x).max(0.0), (b - y).max(0.0))
    }
    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    /// Cuts a strip off one side and returns it; `self` keeps the rest.
    pub fn cut_top(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        let r = rect(self.x, self.y, self.w, h);
        self.y += h;
        self.h -= h;
        r
    }
    pub fn cut_bottom(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        self.h -= h;
        rect(self.x, self.y + self.h, self.w, h)
    }
    pub fn cut_left(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        let r = rect(self.x, self.y, w, self.h);
        self.x += w;
        self.w -= w;
        r
    }
    pub fn cut_right(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        self.w -= w;
        rect(self.x + self.w, self.y, w, self.h)
    }
}

/// Straight (not premultiplied) sRGB colour.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
}

impl Color {
    pub const CLEAR: Color = Color { r: 0, g: 0, b: 0, a: 0 };
    pub const fn alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }
    pub fn fade(self, f: f32) -> Color {
        Color { a: (self.a as f32 * f.clamp(0.0, 1.0)) as u8, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
}

/// Coverage values for one glyph or icon.
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// Premultiplied RGBA, top row first.
pub struct Pixmap {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

struct Span {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Pixmap {
    pub fn new(w: usize, h: usize) -> Pixmap {
        Pixmap { w, h, data: vec![0; w * h * 4] }
    }

    pub fn clear(&mut self, c: Color) {
        let px = [c.r, c.g, c.b, 255];
        for chunk in self.data.chunks_exact_mut(4) {
            chunk.copy_from_slice(&px);
        }
    }

    fn bounds(&self, r: Rect, clip: Rect) -> Option<Span> {
        let r = r.intersect(clip);
        let x0 = (r.x.floor() as i32).max(0);
        let y0 = (r.y.floor() as i32).max(0);
        let x1 = (r.right().ceil() as i32).min(self.w as i32);
        let y1 = (r.bottom().ceil() as i32).min(self.h as i32);
        (x0 < x1 && y0 < y1).then_some(Span { x0, y0, x1, y1 })
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, c: Color, coverage: f32) {
        if coverage <= 0.002 {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        let a = (c.a as f32 / 255.0) * coverage.min(1.0);
        if a >= 0.998 {
            self.data[i] = c.r;
            self.data[i + 1] = c.g;
            self.data[i + 2] = c.b;
            self.data[i + 3] = 255;
            return;
        }
        let inv = 1.0 - a;
        let d = &mut self.data[i..i + 4];
        d[0] = (c.r as f32 * a + d[0] as f32 * inv + 0.5) as u8;
        d[1] = (c.g as f32 * a + d[1] as f32 * inv + 0.5) as u8;
        d[2] = (c.b as f32 * a + d[2] as f32 * inv + 0.5) as u8;
        d[3] = (255.0 * a + d[3] as f32 * inv + 0.5) as u8;
    }

    fn solid_run(&mut self, x0: i32, x1: i32, y: i32, c: Color, coverage: f32) {
        if x0 >= x1 {
            return;
        }
        if c.a == 255 && coverage >= 0.998 {
            let i = (y as usize * self.w + x0 as usize) * 4;
            let px = [c.r, c.g, c.b, 255];
            for chunk in self.data[i..i + (x1 - x0) as usize * 4].chunks_exact_mut(4) {
                chunk.copy_from_slice(&px);
            }
        } else {
            for x in x0..x1 {
                self.blend(x, y, c, coverage);
            }
        }
    }

    /// Rounded rectangle. `ring` > 0 draws only a border of that width, inside the edge.
    fn rounded(&mut self, r: Rect, radius: f32, ring: f32, c: Color, clip: Rect) {
        self.rounded_blend(r, radius, ring, c, c, 0.0, 0.0, clip);
    }

    /// A rounded rectangle whose colour runs from `top` at `y0` to `bottom` at `y1`.
    #[allow(clippy::too_many_arguments)]
    fn rounded_blend(&mut self, r: Rect, radius: f32, ring: f32, top: Color, bottom: Color, y0: f32, y1: f32, clip: Rect) {
        if (top.a == 0 && bottom.a == 0) || r.is_empty() {
            return;
        }
        let Some(s) = self.bounds(r, clip) else { return };
        let plain = top == bottom;
        let span = (y1 - y0).max(1e-3);
        let (hx, hy) = (r.w / 2.0, r.h / 2.0);
        let (cx, cy) = (r.x + hx, r.y + hy);
        let rad = radius.min(hx).min(hy).max(0.0);
        let dist = |px: f32, py: f32| -> f32 {
            let qx = (px - cx).abs() - (hx - rad);
            let qy = (py - cy).abs() - (hy - rad);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            outside + qx.max(qy).min(0.0) - rad
        };
        let cover = |d: f32| -> f32 {
            if ring > 0.0 {
                (0.5 - ((d + ring / 2.0).abs() - ring / 2.0)).clamp(0.0, 1.0)
            } else {
                (0.5 - d).clamp(0.0, 1.0)
            }
        };
        // Columns that are clear of the corners have one coverage value per row.
        let edge = rad.max(1.0) + 1.0;
        let inner0 = ((r.x + edge).ceil() as i32).clamp(s.x0, s.x1);
        let inner1 = ((r.right() - edge).floor() as i32).clamp(inner0, s.x1);
        for y in s.y0..s.y1 {
            let py = y as f32 + 0.5;
            let c = if plain { top } else { top.mix(bottom, (py - y0) / span) };
            for x in s.x0..inner0 {
                self.blend(x, y, c, cover(dist(x as f32 + 0.5, py)));
            }
            if inner1 > inner0 {
                let mid = cover((py - cy).abs() - hy);
                if mid > 0.002 {
                    self.solid_run(inner0, inner1, y, c, mid);
                }
            }
            for x in inner1..s.x1 {
                self.blend(x, y, c, cover(dist(x as f32 + 0.5, py)));
            }
        }
    }

    pub fn fill_rect(&mut self, r: Rect, radius: f32, c: Color, clip: Rect) {
        self.rounded(r, radius, 0.0, c, clip);
    }

    pub fn stroke_rect(&mut self, r: Rect, radius: f32, width: f32, c: Color, clip: Rect) {
        self.rounded(r, radius, width.max(0.1), c, clip);
    }

    /// A rounded rectangle filled with a vertical blend from `top` (at `y0`) to `bottom`
    /// (at `y1`). The blend runs over the given span, not the rectangle, so that several
    /// pieces of one shape share a single blend.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_rect_blend(&mut self, r: Rect, radius: f32, top: Color, bottom: Color, y0: f32, y1: f32, clip: Rect) {
        self.rounded_blend(r, radius, 0.0, top, bottom, y0, y1, clip);
    }

    /// The soft shadow of a rounded rectangle: full strength inside, falling to nothing
    /// `soft` pixels outside the edge. Pixels inside `hole` are left alone; pass the part
    /// that will be covered anyway, so the shadow costs only its rim.
    pub fn shadow_rect(&mut self, r: Rect, radius: f32, soft: f32, c: Color, hole: Option<Rect>, clip: Rect) {
        if c.a == 0 || r.is_empty() {
            return;
        }
        let soft = soft.max(0.5);
        let Some(s) = self.bounds(r.inset(-soft), clip) else { return };
        let (hx, hy) = (r.w / 2.0, r.h / 2.0);
        let (cx, cy) = (r.x + hx, r.y + hy);
        let rad = radius.min(hx).min(hy).max(0.0);
        let (h0, h1) = match hole {
            Some(h) => ((h.x.ceil() as i32, h.y.ceil() as i32), (h.right().floor() as i32, h.bottom().floor() as i32)),
            None => ((0, 0), (0, 0)),
        };
        for y in s.y0..s.y1 {
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - (hy - rad);
            let in_hole_row = y >= h0.1 && y < h1.1;
            let mut x = s.x0;
            while x < s.x1 {
                if in_hole_row && x >= h0.0 && x < h1.0 {
                    x = h1.0;
                    continue;
                }
                let px = x as f32 + 0.5;
                let qx = (px - cx).abs() - (hx - rad);
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                // A smooth step from the edge outwards: soft at the tail, firm near the shape.
                let t = (1.0 - (d + soft * 0.15) / soft).clamp(0.0, 1.0);
                self.blend(x, y, c, t * t * (3.0 - 2.0 * t));
                x += 1;
            }
        }
    }

    /// A stroke of round-ended segments through the points.
    pub fn polyline(&mut self, pts: &[Point], width: f32, c: Color, clip: Rect) {
        if pts.is_empty() || c.a == 0 {
            return;
        }
        let half = width / 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let pad = half + 1.0;
        let Some(s) = self.bounds(rect(x0 - pad, y0 - pad, x1 - x0 + 2.0 * pad, y1 - y0 + 2.0 * pad), clip) else {
            return;
        };
        for y in s.y0..s.y1 {
            for x in s.x0..s.x1 {
                let d = distance_to_polyline(pts, x as f32 + 0.5, y as f32 + 0.5);
                self.blend(x, y, c, (0.5 + half - d).clamp(0.0, 1.0));
            }
        }
    }

    pub fn line(&mut self, a: Point, b: Point, width: f32, c: Color, clip: Rect) {
        self.polyline(&[a, b], width, c, clip);
    }

    /// Filled convex polygon, points in either winding.
    pub fn convex(&mut self, pts: &[Point], c: Color, clip: Rect) {
        if pts.len() < 3 || c.a == 0 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut area = 0.0;
        for (i, p) in pts.iter().enumerate() {
            let q = pts[(i + 1) % pts.len()];
            area += p.x * q.y - q.x * p.y;
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let sign = if area >= 0.0 { 1.0 } else { -1.0 };
        let Some(s) = self.bounds(rect(x0 - 1.0, y0 - 1.0, x1 - x0 + 2.0, y1 - y0 + 2.0), clip) else { return };
        for y in s.y0..s.y1 {
            for x in s.x0..s.x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut inside = f32::MAX;
                for (i, p) in pts.iter().enumerate() {
                    let q = pts[(i + 1) % pts.len()];
                    let (ex, ey) = (q.x - p.x, q.y - p.y);
                    let len = (ex * ex + ey * ey).sqrt().max(1e-6);
                    inside = inside.min(sign * (ex * (py - p.y) - ey * (px - p.x)) / len);
                }
                self.blend(x, y, c, (inside + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// Paints a coverage mask in one colour, its top-left corner at (x, y).
    pub fn mask(&mut self, x: i32, y: i32, m: &Mask, c: Color, clip: Rect) {
        let Some(s) = self.bounds(rect(x as f32, y as f32, m.w as f32, m.h as f32), clip) else { return };
        for py in s.y0..s.y1 {
            let row = (py - y) as usize * m.w;
            for px in s.x0..s.x1 {
                let v = m.data[row + (px - x) as usize];
                if v != 0 {
                    self.blend(px, py, c, v as f32 / 255.0);
                }
            }
        }
    }

    /// PNG with stored (uncompressed) data. Used for icons and for rendering the interface
    /// to a file.
    pub fn to_png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(self.h * (self.w * 4 + 1));
        for row in self.data.chunks_exact(self.w * 4) {
            raw.push(0);
            for px in row.chunks_exact(4) {
                let a = px[3] as u32;
                if a == 0 {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                } else if a == 255 {
                    raw.extend_from_slice(px);
                } else {
                    let un = |v: u8| ((v as u32 * 255 + a / 2) / a).min(255) as u8;
                    raw.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
                }
            }
        }
        let mut z = vec![0x78, 0x01];
        let mut chunks = raw.chunks(65535).peekable();
        while let Some(chunk) = chunks.next() {
            z.push(if chunks.peek().is_none() { 1 } else { 0 });
            z.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(chunk.len() as u16)).to_le_bytes());
            z.extend_from_slice(chunk);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for byte in &raw {
            a = (a + *byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());

        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut chunk = |kind: &[u8; 4], body: &[u8]| {
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            let crc = crc32(&out[start..]);
            out.extend_from_slice(&crc.to_be_bytes());
        };
        let mut head = Vec::new();
        head.extend_from_slice(&(self.w as u32).to_be_bytes());
        head.extend_from_slice(&(self.h as u32).to_be_bytes());
        head.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(b"IHDR", &head);
        chunk(b"IDAT", &z);
        chunk(b"IEND", &[]);
        out
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

pub fn distance_to_polyline(pts: &[Point], px: f32, py: f32) -> f32 {
    if pts.len() == 1 {
        return ((px - pts[0].x).powi(2) + (py - pts[0].y).powi(2)).sqrt();
    }
    let mut best = f32::MAX;
    for pair in pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (ex, ey) = (b.x - a.x, b.y - a.y);
        let len2 = ex * ex + ey * ey;
        let t = if len2 <= 1e-9 { 0.0 } else { (((px - a.x) * ex + (py - a.y) * ey) / len2).clamp(0.0, 1.0) };
        let (dx, dy) = (px - (a.x + ex * t), py - (a.y + ey * t));
        best = best.min(dx * dx + dy * dy);
    }
    best.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_cover_what_they_should() {
        let mut p = Pixmap::new(40, 40);
        p.clear(rgb(0xFFFFFF));
        p.fill_rect(rect(10.0, 10.0, 20.0, 20.0), 6.0, rgb(0x000000), Rect::EVERYTHING);
        let at = |p: &Pixmap, x: usize, y: usize| p.data[(y * p.w + x) * 4];
        assert_eq!(at(&p, 20, 20), 0);
        assert_eq!(at(&p, 5, 5), 255);
        assert!(at(&p, 10, 10) > 200, "the corner is rounded away");
        assert_eq!(at(&p, 20, 10), 0);
        p.stroke_rect(rect(0.0, 0.0, 40.0, 40.0), 0.0, 2.0, rgb(0x000000), Rect::EVERYTHING);
        assert_eq!(at(&p, 0, 20), 0);
        assert_eq!(at(&p, 3, 20), 255);
        p.polyline(&[pt(0.0, 35.0), pt(40.0, 35.0)], 2.0, rgb(0x000000), rect(0.0, 0.0, 20.0, 40.0));
        assert_eq!(at(&p, 10, 35), 0);
        assert_eq!(at(&p, 30, 35), 255, "the clip holds");
        let png = p.to_png();
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn a_blend_runs_over_its_span() {
        let mut p = Pixmap::new(20, 40);
        p.clear(rgb(0x808080));
        // Two pieces of one shape share the span 0..40, so they meet without a step.
        p.fill_rect_blend(rect(0.0, 0.0, 20.0, 20.0), 0.0, rgb(0xFFFFFF), rgb(0x000000), 0.0, 40.0, Rect::EVERYTHING);
        p.fill_rect_blend(rect(0.0, 20.0, 20.0, 20.0), 0.0, rgb(0xFFFFFF), rgb(0x000000), 0.0, 40.0, Rect::EVERYTHING);
        let at = |y: usize| p.data[(y * p.w + 10) * 4] as i32;
        assert!(at(0) > 245 && at(39) < 10);
        assert!((at(19) - at(20)).abs() <= 8, "no seam where the pieces meet");
        assert!(at(10) > at(30));
    }

    #[test]
    fn a_shadow_fades_outwards_and_keeps_its_hole() {
        let mut p = Pixmap::new(60, 60);
        p.clear(rgb(0xFFFFFF));
        let box_ = rect(15.0, 15.0, 30.0, 30.0);
        p.shadow_rect(box_, 4.0, 10.0, rgb(0x000000).alpha(128), Some(box_.inset(6.0)), Rect::EVERYTHING);
        let at = |x: usize, y: usize| p.data[(y * p.w + x) * 4] as i32;
        assert_eq!(at(30, 30), 255, "the hole is untouched");
        assert!(at(30, 17) < 140, "full strength just inside the edge");
        assert!(at(30, 50) > at(30, 46), "lighter further out");
        assert_eq!(at(30, 58), 255, "nothing past the soft edge");
        assert_eq!(at(2, 2), 255);
    }
}
