//! Fotopiano: la foto raddrizzata, in cui ogni pixel copre la stessa misura reale.

use image::{Rgba, RgbaImage, RgbImage};

use crate::geom::{P, Plane};
use crate::project::Project;

pub struct Rectified {
    pub img: RgbaImage,
    /// Angolo in alto a sinistra, in metri sul piano.
    pub origin: P,
    /// Metri per pixel.
    pub mpp: f64,
}

/// Riquadro (min, max) in metri: la zona intorno al rettangolo di riferimento e a tutti gli elementi.
pub fn extent(p: &Project, plane: &Plane) -> Option<(P, P)> {
    let quad = p.plane?;
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    let add = |lo: &mut P, hi: &mut P, m: P| {
        for i in 0..2 {
            lo[i] = lo[i].min(m[i]);
            hi[i] = hi[i].max(m[i]);
        }
    };
    let (mut qlo, mut qhi) = (lo, hi);
    quad.iter().filter_map(|q| plane.to_metric(*q)).for_each(|m| add(&mut qlo, &mut qhi, m));
    // Fuori dal rettangolo si allarga al massimo del 40%: verso l'orizzonte la foto non serve più.
    let grow = [(qhi[0] - qlo[0]) * 0.4, (qhi[1] - qlo[1]) * 0.4];
    let (w, h) = (p.width as f64, p.height as f64);
    for i in 0..=40 {
        for j in 0..=40 {
            if let Some(m) = plane.to_metric([w * i as f64 / 40.0, h * j as f64 / 40.0]) {
                add(&mut lo, &mut hi, [m[0].clamp(qlo[0] - grow[0], qhi[0] + grow[0]), m[1].clamp(qlo[1] - grow[1], qhi[1] + grow[1])]);
            }
        }
    }
    p.items.iter().flat_map(|i| &i.pts).filter_map(|q| plane.to_metric(*q)).for_each(|m| add(&mut lo, &mut hi, m));
    (lo[0] < hi[0] && lo[1] < hi[1]).then_some((lo, hi))
}

/// Riquadro dei soli elementi disegnati, con un margine; serve per l'esportazione.
pub fn items_extent(p: &Project, plane: &Plane) -> Option<(P, P)> {
    let m: Vec<P> = p.items.iter().flat_map(|i| &i.pts).filter_map(|q| plane.to_metric(*q)).collect();
    if m.is_empty() {
        return extent(p, plane);
    }
    let f = |i: usize| (m.iter().map(|p| p[i]).fold(f64::MAX, f64::min), m.iter().map(|p| p[i]).fold(f64::MIN, f64::max));
    let ((x0, x1), (y0, y1)) = (f(0), f(1));
    let g = (x1 - x0).max(y1 - y0).max(1e-6) * 0.05;
    Some(([x0 - g, y0 - g], [x1 + g, y1 + g]))
}

pub fn render(photo: &RgbImage, p: &Project, plane: &Plane, (lo, hi): (P, P), max_side: u32) -> Rectified {
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    // Mai più fitto della foto: non aggiungerebbe dettaglio.
    let quad = p.plane.unwrap_or_default();
    let native = quad.iter().filter_map(|q| plane.resolution(*q)).fold(f64::MAX, f64::min) * 0.7;
    let mut mpp = (w.max(h) / max_side as f64).max(if native.is_finite() { native.min(w.max(h) / 64.0) } else { 0.0 });
    if mpp <= 0.0 {
        mpp = 1.0;
    }
    let (iw, ih) = (((w / mpp).ceil() as u32).clamp(1, max_side), ((h / mpp).ceil() as u32).clamp(1, max_side));
    let mut img = RgbaImage::new(iw, ih);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let rows = (ih as usize).div_ceil(threads);
    std::thread::scope(|s| {
        for (n, chunk) in img.chunks_mut(rows * iw as usize * 4).enumerate() {
            s.spawn(move || {
                for (i, px) in chunk.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let (x, y) = (i % iw as usize, i / iw as usize + n * rows);
                    let m = [lo[0] + (x as f64 + 0.5) * mpp, lo[1] + (y as f64 + 0.5) * mpp];
                    if let Some(c) = plane.to_photo(m).and_then(|q| sample(photo, q)) {
                        px.copy_from_slice(&c.0);
                    }
                }
            });
        }
    });
    Rectified { img, origin: lo, mpp }
}

/// Colore interpolato tra i quattro pixel vicini.
fn sample(img: &RgbImage, p: P) -> Option<Rgba<u8>> {
    let (w, h) = (img.width() as f64, img.height() as f64);
    if p[0] < 0.0 || p[1] < 0.0 || p[0] > w || p[1] > h {
        return None;
    }
    let (x, y) = ((p[0] - 0.5).clamp(0.0, w - 1.0), (p[1] - 0.5).clamp(0.0, h - 1.0));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(img.width() - 1), (y0 + 1).min(img.height() - 1));
    let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
    let (a, b, c, d) = (img.get_pixel(x0, y0), img.get_pixel(x1, y0), img.get_pixel(x0, y1), img.get_pixel(x1, y1));
    let mut o = [255u8; 4];
    for i in 0..3 {
        let t = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let u = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        o[i] = (t * (1.0 - fy) + u * fy + 0.5) as u8;
    }
    Some(Rgba(o))
}
