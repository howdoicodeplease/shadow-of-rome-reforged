//! Drawing for the PC-side menus: a small software canvas (rectangles,
//! triangles, images and text from the Cinzel and Belleza fonts the crisp
//! text already ships) and the GPU pass that lays a finished canvas over the
//! game picture, with an optional dim behind it.
//!
//! Menus repaint the canvas only when something changes, so the cost is a
//! texture upload on a hover or a key press, not per frame.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

static CINZEL_TTF: &[u8] = include_bytes!("../../../crates/sor-render/assets/fonts/Cinzel-Bold.ttf");
static BELLEZA_TTF: &[u8] =
    include_bytes!("../../../crates/sor-render/assets/fonts/Belleza-Regular.ttf");

/// Straight (not premultiplied) colour, 0..1 each.
pub type Rgba = [f32; 4];

pub const fn rgb(hex: u32, a: f32) -> Rgba {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        a,
    ]
}

/// The two faces: Cinzel for headings, Belleza for everything else.
pub struct Fonts {
    pub cinzel: FontRef<'static>,
    pub belleza: FontRef<'static>,
}

impl Fonts {
    pub fn new() -> Fonts {
        Fonts {
            cinzel: FontRef::try_from_slice(CINZEL_TTF).expect("Cinzel font"),
            belleza: FontRef::try_from_slice(BELLEZA_TTF).expect("Belleza font"),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Face {
    Cinzel,
    Belleza,
}

/// An RGBA canvas, premultiplied alpha, ready to upload.
#[derive(Clone)]
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    /// Premultiplied RGBA, 0..1.
    px: Vec<[f32; 4]>,
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16)
}

impl Canvas {
    /// The same picture, copied by several cores (a whole 4K screen is
    /// 130 MB here).
    pub fn copy(&self) -> Canvas {
        let mut c = Canvas::new(self.w, self.h);
        let n = self.px.len().div_ceil(cores()).max(1);
        std::thread::scope(|t| {
            for (o, p) in c.px.chunks_mut(n).zip(self.px.chunks(n)) {
                t.spawn(move || o.copy_from_slice(p));
            }
        });
        c
    }

    /// The part `area` (x, y, w, h, inside this canvas) as a canvas.
    pub fn part(&self, area: [u32; 4]) -> Canvas {
        let [x, y, w, h] = area;
        if area == [0, 0, self.w, self.h] {
            return self.copy();
        }
        let mut c = Canvas::new(w, h);
        for (r, row) in c.px.chunks_mut(c.w as usize).enumerate() {
            let o = (y as usize + r) * self.w as usize + x as usize;
            row.copy_from_slice(&self.px[o..o + row.len()]);
        }
        c
    }

    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas { w: w.max(1), h: h.max(1), px: vec![[0.0; 4]; (w.max(1) * h.max(1)) as usize] }
    }

    /// Blends `c` over the pixel at (x, y) with extra coverage `cov`.
    #[inline]
    fn blend(&mut self, x: i32, y: i32, c: Rgba, cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let a = (c[3] * cov).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let p = &mut self.px[(y as u32 * self.w + x as u32) as usize];
        for i in 0..3 {
            p[i] = c[i] * a + p[i] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }

    /// Fills a rectangle; fractional edges are blended.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.rect_with(x, y, w, h, |_, _| c);
    }

    /// Fills a rectangle, colour from `f(u, v)` with u, v 0..1 across it.
    pub fn rect_with(&mut self, x: f32, y: f32, w: f32, h: f32, f: impl Fn(f32, f32) -> Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (x0, y0, x1, y1) = (x, y, x + w, y + h);
        for py in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(self.h as i32) {
            let cy = (y1.min(py as f32 + 1.0) - y0.max(py as f32)).clamp(0.0, 1.0);
            let v = ((py as f32 + 0.5 - y0) / h).clamp(0.0, 1.0);
            for px in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(self.w as i32) {
                let cx = (x1.min(px as f32 + 1.0) - x0.max(px as f32)).clamp(0.0, 1.0);
                let u = ((px as f32 + 0.5 - x0) / w).clamp(0.0, 1.0);
                self.blend(px, py, f(u, v), cx * cy);
            }
        }
    }

    /// Every pixel from `f(u, v)` (0..1 across and down), rows shared out
    /// over the processor's cores: for pictures worked out per pixel.
    pub fn fill_with(&mut self, f: impl Fn(f32, f32) -> Rgba + Sync) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w == 0 || h == 0 {
            return;
        }
        let rows = h.div_ceil(cores());
        std::thread::scope(|t| {
            for (k, part) in self.px.chunks_mut(rows * w).enumerate() {
                let f = &f;
                t.spawn(move || {
                    for (i, p) in part.iter_mut().enumerate() {
                        let (x, y) = (i % w, k * rows + i / w);
                        let c = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                        *p = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
                    }
                });
            }
        });
    }

    /// A rectangle outline `t` thick, inside the given bounds.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: Rgba) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y + t, t, h - 2.0 * t, c);
        self.rect(x + w - t, y + t, t, h - 2.0 * t, c);
    }

    /// A filled triangle, anti-aliased by 4x4 supersampling.
    pub fn triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Rgba) {
        let minx = a.0.min(b.0).min(c.0).floor() as i32;
        let maxx = a.0.max(b.0).max(c.0).ceil() as i32;
        let miny = a.1.min(b.1).min(c.1).floor() as i32;
        let maxy = a.1.max(b.1).max(c.1).ceil() as i32;
        let edge = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
        };
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            return;
        }
        for y in miny..maxy {
            for x in minx..maxx {
                let mut n = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let p = (x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                        let (w0, w1, w2) = (edge(b, c, p), edge(c, a, p), edge(a, b, p));
                        let inside = if area > 0.0 {
                            w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
                        } else {
                            w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
                        };
                        n += inside as u32;
                    }
                }
                if n > 0 {
                    self.blend(x, y, col, n as f32 / 16.0);
                }
            }
        }
    }

    /// A diamond (rotated square) centred on (x, y), `r` from centre to tip.
    pub fn diamond(&mut self, x: f32, y: f32, r: f32, c: Rgba) {
        self.triangle((x - r, y), (x, y - r), (x + r, y), c);
        self.triangle((x - r, y), (x + r, y), (x, y + r), c);
    }

    /// Draws straight-alpha RGBA `img` (`iw` x `ih`) into a `size` square
    /// at (x, y), rotated by `angle` radians about its centre.
    pub fn image_rotated(&mut self, img: &[u8], iw: u32, ih: u32, x: f32, y: f32, size: f32, angle: f32) {
        // Unrotated at its own size on whole pixels: a plain copy (nine
        // samples a pixel would all land on the same image pixel).
        if angle == 0.0 && size == iw as f32 && x.fract() == 0.0 && (y + (size - ih as f32) / 2.0).fract() == 0.0 {
            let (ox, oy) = (x as i32, (y + (size - ih as f32) / 2.0) as i32);
            for v in 0..ih as i32 {
                for u in 0..iw as i32 {
                    let o = ((v as u32 * iw + u as u32) * 4) as usize;
                    let a = img[o + 3];
                    if a > 0 {
                        let col = [img[o] as f32 / 255.0, img[o + 1] as f32 / 255.0, img[o + 2] as f32 / 255.0, 1.0];
                        self.blend(ox + u, oy + v, col, a as f32 / 255.0);
                    }
                }
            }
            return;
        }
        let (s, c) = angle.sin_cos();
        let half = size / 2.0;
        let (cx, cy) = (x + half, y + half);
        let k = iw as f32 / size;
        let reach = half * std::f32::consts::SQRT_2;
        for py in (cy - reach).floor() as i32..(cy + reach).ceil() as i32 {
            for px in (cx - reach).floor() as i32..(cx + reach).ceil() as i32 {
                let mut acc = [0.0f32; 4];
                for sy in 0..3 {
                    for sx in 0..3 {
                        let dx = px as f32 + (sx as f32 + 0.5) / 3.0 - cx;
                        let dy = py as f32 + (sy as f32 + 0.5) / 3.0 - cy;
                        // Inverse rotation back into the image.
                        let u = (dx * c + dy * s) * k + iw as f32 / 2.0;
                        let v = (-dx * s + dy * c) * k + ih as f32 / 2.0;
                        if u < 0.0 || v < 0.0 || u >= iw as f32 || v >= ih as f32 {
                            continue;
                        }
                        let o = ((v as u32 * iw + u as u32) * 4) as usize;
                        let a = img[o + 3] as f32 / 255.0;
                        for i in 0..3 {
                            acc[i] += img[o + i] as f32 / 255.0 * a;
                        }
                        acc[3] += a;
                    }
                }
                if acc[3] > 0.0 {
                    let col = [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], 1.0];
                    self.blend(px, py, col, acc[3] / 9.0);
                }
            }
        }
    }

    /// Draws part of a premultiplied RGBA picture (`tex`, `tw` x `th`):
    /// the source rectangle `src` (u, v, w, h in texels) stretched over
    /// `dst` (x, y, w, h), bilinear, sampled only inside `src`; each texel
    /// times `tint` (premultiplied colour scale, alpha in [3]).
    pub fn image_part(&mut self, tex: &[[f32; 4]], tw: u32, th: u32, src: [f32; 4], dst: [f32; 4], tint: [f32; 4]) {
        let [u0, v0, sw, sh] = src;
        let [x0, y0, dw, dh] = dst;
        if dw <= 0.0 || dh <= 0.0 || sw <= 0.0 || sh <= 0.0 || tex.len() < (tw * th) as usize {
            return;
        }
        let at = |x: i32, y: i32| tex[(y.clamp(0, th as i32 - 1) as u32 * tw + x.clamp(0, tw as i32 - 1) as u32) as usize];
        let (ku, kv) = (sw / dw, sh / dh);
        for py in (y0.floor() as i32).max(0)..((y0 + dh).ceil() as i32).min(self.h as i32) {
            let cy = ((y0 + dh).min(py as f32 + 1.0) - y0.max(py as f32)).clamp(0.0, 1.0);
            let v = (v0 + (py as f32 + 0.5 - y0) * kv).clamp(v0 + 0.5, v0 + sh - 0.5) - 0.5;
            let (vy, fy) = (v.floor() as i32, v.fract());
            for px in (x0.floor() as i32).max(0)..((x0 + dw).ceil() as i32).min(self.w as i32) {
                let cx = ((x0 + dw).min(px as f32 + 1.0) - x0.max(px as f32)).clamp(0.0, 1.0);
                let u = (u0 + (px as f32 + 0.5 - x0) * ku).clamp(u0 + 0.5, u0 + sw - 0.5) - 0.5;
                let (ux, fx) = (u.floor() as i32, u.fract());
                let (a, b, c, d) = (at(ux, vy), at(ux + 1, vy), at(ux, vy + 1), at(ux + 1, vy + 1));
                let mut t = [0.0f32; 4];
                for i in 0..4 {
                    let top = a[i] + (b[i] - a[i]) * fx;
                    let bot = c[i] + (d[i] - c[i]) * fx;
                    t[i] = (top + (bot - top) * fy) * tint[i];
                }
                let alpha = (t[3] * cx * cy).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let p = &mut self.px[(py as u32 * self.w + px as u32) as usize];
                let k = cx * cy;
                for i in 0..3 {
                    p[i] = t[i] * k + p[i] * (1.0 - alpha);
                }
                p[3] = alpha + p[3] * (1.0 - alpha);
            }
        }
    }

    /// Fills the shape whose signed distance (pixels, negative inside) is
    /// `d(x, y)`, within the bounds given; edges are anti-aliased.
    pub fn sdf(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgba, d: impl Fn(f32, f32) -> f32) {
        for py in (y0 - 1.0).floor().max(0.0) as i32..((y1 + 1.0).ceil() as i32).min(self.h as i32) {
            for px in ((x0 - 1.0).floor().max(0.0) as i32)..((x1 + 1.0).ceil() as i32).min(self.w as i32) {
                let cov = (0.5 - d(px as f32 + 0.5, py as f32 + 0.5)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    /// A rounded rectangle, radius `r`.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        let r = r.min(hx).min(hy);
        self.sdf(x, y, x + w, y + h, c, |px, py| {
            let qx = (px - cx).abs() - hx + r;
            let qy = (py - cy).abs() - hy + r;
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        });
    }

    /// A rounded-rectangle outline `t` thick.
    pub fn rrect_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, c: Rgba) {
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        let r = r.min(hx).min(hy);
        self.sdf(x, y, x + w, y + h, c, |px, py| {
            let qx = (px - cx).abs() - hx + r;
            let qy = (py - cy).abs() - hy + r;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            (d + t / 2.0).abs() - t / 2.0
        });
    }

    /// A filled ellipse.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba) {
        let m = rx.min(ry);
        self.sdf(cx - rx, cy - ry, cx + rx, cy + ry, c, |px, py| {
            let (u, v) = ((px - cx) / rx, (py - cy) / ry);
            (u.hypot(v) - 1.0) * m
        });
    }

    /// An ellipse outline `t` thick.
    pub fn ellipse_line(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, t: f32, c: Rgba) {
        let m = rx.min(ry);
        self.sdf(cx - rx - t, cy - ry - t, cx + rx + t, cy + ry + t, c, |px, py| {
            let (u, v) = ((px - cx) / rx, (py - cy) / ry);
            ((u.hypot(v) - 1.0) * m).abs() - t / 2.0
        });
    }

    /// A line `t` thick with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), t: f32, c: Rgba) {
        let (x0, x1) = (a.0.min(b.0) - t, a.0.max(b.0) + t);
        let (y0, y1) = (a.1.min(b.1) - t, a.1.max(b.1) + t);
        self.sdf(x0, y0, x1, y1, c, |px, py| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-6);
            let k = (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0);
            (px - a.0 - k * dx).hypot(py - a.1 - k * dy) - t / 2.0
        });
    }

    /// Width of `text` at `size` pixels.
    pub fn measure(fonts: &Fonts, face: Face, size: f32, text: &str) -> f32 {
        match face {
            Face::Cinzel => measure_with(&fonts.cinzel, size, text),
            Face::Belleza => measure_with(&fonts.belleza, size, text),
        }
    }

    /// Draws `text` with its baseline at `y`, starting at `x`; returns the
    /// width.
    pub fn text(&mut self, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, text: &str, c: Rgba) -> f32 {
        match face {
            Face::Cinzel => self.text_with(&fonts.cinzel, size, x, y, text, c),
            Face::Belleza => self.text_with(&fonts.belleza, size, x, y, text, c),
        }
    }

    /// Text centred on `cx`.
    pub fn text_centred(&mut self, fonts: &Fonts, face: Face, size: f32, cx: f32, y: f32, text: &str, c: Rgba) {
        let w = Canvas::measure(fonts, face, size, text);
        self.text(fonts, face, size, cx - w / 2.0, y, text, c);
    }

    /// Text ending at `rx`.
    pub fn text_right(&mut self, fonts: &Fonts, face: Face, size: f32, rx: f32, y: f32, text: &str, c: Rgba) {
        let w = Canvas::measure(fonts, face, size, text);
        self.text(fonts, face, size, rx - w, y, text, c);
    }

    fn text_with<F: Font>(&mut self, font: &F, size: f32, x: f32, y: f32, text: &str, c: Rgba) -> f32 {
        let sf = font.as_scaled(PxScale::from(size));
        let mut pen = x;
        let mut prev = None;
        for ch in text.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                pen += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(pen, y));
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    self.blend(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, c, cov);
                });
            }
            pen += sf.h_advance(id);
            prev = Some(id);
        }
        pen - x
    }

    /// Replaces this canvas's pixels with `o`'s (same size).
    pub fn copy_from(&mut self, o: &Canvas) {
        if o.w == self.w && o.h == self.h {
            self.px.copy_from_slice(&o.px);
        }
    }

    /// Premultiplied RGBA8 bytes for upload.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.px.len() * 4];
        let turn = |o: &mut [u8], px: &[[f32; 4]]| {
            for (o, p) in o.chunks_exact_mut(4).zip(px) {
                for (o, v) in o.iter_mut().zip(p) {
                    *o = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        };
        // Big ones (a whole 4K screen) are shared out over the cores.
        if self.px.len() < 1 << 18 {
            turn(&mut out, &self.px);
        } else {
            let n = self.px.len().div_ceil(cores());
            std::thread::scope(|t| {
                for (o, p) in out.chunks_mut(n * 4).zip(self.px.chunks(n)) {
                    t.spawn(move || turn(o, p));
                }
            });
        }
        out
    }

    /// Straight-alpha RGBA8 (for saving pictures).
    #[cfg(test)]
    pub fn straight(&self) -> Vec<u8> {
        self.px
            .iter()
            .flat_map(|p| {
                let a = p[3];
                let k = if a > 0.0 { 1.0 / a } else { 0.0 };
                [p[0] * k, p[1] * k, p[2] * k, a].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            })
            .collect()
    }
}

fn measure_with<F: Font>(font: &F, size: f32, text: &str) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let mut w = 0.0;
    let mut prev = None;
    for ch in text.chars() {
        let id = sf.glyph_id(ch);
        if let Some(p) = prev {
            w += sf.kern(p, id);
        }
        w += sf.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Lays one canvas over the window: a dim over the whole window (0 for
/// none) and the canvas at a pixel rectangle.
pub struct UiPass {
    pipeline: gpu::RenderPipeline,
    layout: gpu::BindGroupLayout,
    uniform: gpu::Buffer,
    tex: Option<(gpu::Texture, gpu::BindGroup)>,
    /// Where the uploaded canvas goes, in window pixels.
    rect: [u32; 4],
}

impl UiPass {
    pub fn new(device: &gpu::Device, format: gpu::TextureFormat) -> UiPass {
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: gpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: false },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("ui"),
            size: 32,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pl),
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(gpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::ColorTargetState {
                    format,
                    blend: Some(gpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: gpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        UiPass { pipeline, layout, uniform, tex: None, rect: [0; 4] }
    }

    /// Uploads a new canvas to show at window pixel (x, y).
    pub fn upload(&mut self, device: &gpu::Device, queue: &gpu::Queue, canvas: &Canvas, x: u32, y: u32) {
        self.upload_bytes(device, queue, canvas.w, canvas.h, &canvas.bytes(), x, y);
    }

    /// Uploads premultiplied RGBA8 pixels (`w` x `h`) to show at window
    /// pixel (x, y).
    #[allow(clippy::too_many_arguments)]
    pub fn upload_bytes(&mut self, device: &gpu::Device, queue: &gpu::Queue, w: u32, h: u32, bytes: &[u8], x: u32, y: u32) {
        self.upload_part(device, queue, (w, h), [0, 0, w, h], bytes, x, y);
    }

    /// Uploads the part `area` (x, y, w, h) of a `whole.0` x `whole.1`
    /// picture shown at window pixel (x, y); the rest of it stays (or is
    /// undefined until uploaded, when the picture's size is new).
    #[allow(clippy::too_many_arguments)]
    pub fn upload_part(&mut self, device: &gpu::Device, queue: &gpu::Queue, whole: (u32, u32), area: [u32; 4], bytes: &[u8], x: u32, y: u32) {
        let (w, h) = whole;
        let size = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let fits = self.tex.as_ref().is_some_and(|(t, _)| t.width() == w && t.height() == h);
        if !fits {
            let tex = device.create_texture(&gpu::TextureDescriptor {
                label: Some("ui"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("ui"),
                layout: &self.layout,
                entries: &[
                    gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&view) },
                    gpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
                ],
            });
            self.tex = Some((tex, bind));
        }
        let (tex, _) = self.tex.as_ref().expect("ui texture");
        queue.write_texture(
            gpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: gpu::Origin3d { x: area[0], y: area[1], z: 0 },
                aspect: gpu::TextureAspect::All,
            },
            bytes,
            gpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(area[2] * 4),
                rows_per_image: Some(area[3]),
            },
            gpu::Extent3d { width: area[2], height: area[3], depth_or_array_layers: 1 },
        );
        self.rect = [x, y, w, h];
    }

    /// Moves the uploaded canvas to window pixel (x, y) (no new upload).
    pub fn place(&mut self, x: u32, y: u32) {
        self.rect[0] = x;
        self.rect[1] = y;
    }

    /// Draws the last uploaded canvas over `dst` (`size` pixels), with the
    /// window dimmed by `dim` (0..1) around it.
    pub fn draw(
        &self,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        dst: &gpu::TextureView,
        size: (u32, u32),
        dim: f32,
    ) {
        self.draw_alpha(queue, enc, dst, size, dim, 1.0);
    }

    /// `draw` with the canvas at `alpha` opacity (0..1).
    pub fn draw_alpha(
        &self,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        dst: &gpu::TextureView,
        size: (u32, u32),
        dim: f32,
        alpha: f32,
    ) {
        if alpha <= 0.0 && dim <= 0.0 {
            return;
        }
        let Some((_, bind)) = &self.tex else { return };
        let mut words = [0u8; 32];
        for (i, v) in self.rect.iter().enumerate() {
            words[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        words[16..20].copy_from_slice(&dim.to_le_bytes());
        words[20..24].copy_from_slice(&alpha.clamp(0.0, 1.0).to_le_bytes());
        queue.write_buffer(&self.uniform, 0, &words);
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        if dim <= 0.0 {
            // Only the canvas's own rectangle needs drawing.
            let [x, y, w, h] = self.rect;
            let x0 = x.min(size.0);
            let y0 = y.min(size.1);
            let w = w.min(size.0 - x0);
            let h = h.min(size.1 - y0);
            if w == 0 || h == 0 {
                return;
            }
            pass.set_scissor_rect(x0, y0, w, h);
        }
        pass.draw(0..3, 0..1);
    }
}

const WGSL: &str = r#"
struct Ui {
    rect: vec4<u32>,
    dim: vec4<f32>,
};
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var<uniform> ui: Ui;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let back = vec4<f32>(0.0, 0.0, 0.0, ui.dim.x);
    let q = vec2<i32>(p.xy) - vec2<i32>(ui.rect.xy);
    if (q.x < 0 || q.y < 0 || q.x >= i32(ui.rect.z) || q.y >= i32(ui.rect.w)) {
        return back;
    }
    let c = textureLoad(src, q, 0) * ui.dim.y;
    // Premultiplied canvas over the dim.
    return c + back * (1.0 - c.a);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_parses() {
        naga::front::wgsl::parse_str(WGSL).expect("ui shader");
    }

    #[test]
    fn text_and_shapes_draw() {
        let f = Fonts::new();
        let mut c = Canvas::new(200, 60);
        let w = c.text(&f, Face::Cinzel, 30.0, 4.0, 40.0, "ROMA", [1.0; 4]);
        assert!(w > 40.0 && (w - Canvas::measure(&f, Face::Cinzel, 30.0, "ROMA")).abs() < 0.01);
        assert!(c.px.iter().any(|p| p[3] > 0.9));
        c.triangle((150.0, 10.0), (190.0, 30.0), (150.0, 50.0), [1.0, 0.0, 0.0, 1.0]);
        assert!(c.px[(30 * 200 + 160) as usize][0] > 0.9);
    }
}

/// Window size for the picture tests (`SOR_SHOT_SIZE=WxH`, default
/// 1920x1080), to check screens at ultrawide sizes.
#[cfg(test)]
pub fn shot_size() -> (u32, u32) {
    std::env::var("SOR_SHOT_SIZE")
        .ok()
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1920, 1080))
}
