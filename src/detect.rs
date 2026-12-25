//! Riconoscimento di finestre, porte e balconi sulla foto raddrizzata. Stessa logica di `Detect.kt` su Android.

use image::RgbaImage;

use crate::geom::{self, P, Plane};
use crate::net::{Maps, Net};
use crate::project::{Kind, Project, ShapeKind};
use crate::rectify::Rectified;

static MODEL: &[u8] = include_bytes!("../assets/riconoscimento.bin");

/// Sotto questo punteggio le proposte sono quasi sempre sbagliate.
pub const MIN_SCORE: f64 = 0.15;
/// Soglia iniziale: il miglior compromesso sulle facciate di prova.
pub const DEFAULT_SCORE: f64 = 0.35;
pub const MAX_SCORE: f64 = 0.75;
const AREA: f64 = 768.0 * 640.0;
const MAX_SIDE: f64 = 1280.0;
const KINDS: [Kind; 3] = [Kind::Window, Kind::Door, Kind::Balcony];
const MEAN: [f64; 3] = [0.485, 0.456, 0.406];
const STD: [f64; 3] = [0.229, 0.224, 0.225];

/// Elemento proposto, in metri sul piano della facciata.
#[derive(Clone, Debug)]
pub struct Found {
    pub kind: Kind,
    pub score: f64,
    pub lo: P,
    pub hi: P,
}

#[derive(Clone, Copy, Debug)]
struct Hit {
    c: usize,
    s: f64,
    b: [f64; 4],
}

fn bounds(m: &[P]) -> [f64; 4] {
    m.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn facades(p: &Project, plane: &Plane) -> Vec<Vec<P>> {
    p.items.iter().filter(|i| i.kind == Kind::Facade && i.shape != ShapeKind::Line).map(|i| i.pts.iter().filter_map(|q| plane.to_metric(*q)).collect()).collect()
}

/// Zona da esaminare: la facciata disegnata oppure il rettangolo di riferimento, con un margine.
pub fn area(p: &Project, plane: &Plane) -> Option<(P, P)> {
    let f = facades(p, plane).concat();
    let m = if f.is_empty() { p.plane?.iter().filter_map(|q| plane.to_metric(*q)).collect() } else { f };
    if m.len() < 3 {
        return None;
    }
    let b = bounds(&m);
    let g = (b[2] - b[0]).max(b[3] - b[1]) * 0.06;
    Some(([b[0] - g, b[1] - g], [b[2] + g, b[3] + g]))
}

pub fn side(w: f64, h: f64) -> u32 {
    (AREA * w.max(h) / w.min(h)).sqrt().min(MAX_SIDE).round() as u32
}

/// Riduce la foto raddrizzata facendo la media dei pixel, come nelle immagini usate per l'addestramento.
fn input(img: &RgbaImage, side: u32) -> (Maps, f64) {
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let k = (side as f64 / iw.max(ih) as f64).min(1.0);
    let size = |v: usize| ((v as f64 * k).round() as usize).max(32);
    let (w, h) = (size(iw), size(ih));
    let mut m = Maps::new(3, h.div_ceil(32) * 32, w.div_ceil(32) * 32);
    let n = m.h * m.w;
    for c in 0..3 {
        m.v[c * n..][..n].fill((-MEAN[c] / STD[c]) as f32);
    }
    let (fx, fy) = (iw as f64 / w as f64, ih as f64 / h as f64);
    for y in 0..h {
        let (y0, y1) = (y as f64 * fy, ((y + 1) as f64 * fy).min(ih as f64));
        for x in 0..w {
            let (x0, x1) = (x as f64 * fx, ((x + 1) as f64 * fx).min(iw as f64));
            let (mut s, mut t) = ([0.0; 3], 0.0);
            for j in y0 as usize..(y1.ceil() as usize).min(ih) {
                let wy = y1.min(j as f64 + 1.0) - y0.max(j as f64);
                for i in x0 as usize..(x1.ceil() as usize).min(iw) {
                    let q = wy * (x1.min(i as f64 + 1.0) - x0.max(i as f64));
                    let v = img.get_pixel(i as u32, j as u32).0;
                    for c in 0..3 {
                        s[c] += q * v[c] as f64;
                    }
                    t += q;
                }
            }
            if t > 0.0 {
                for c in 0..3 {
                    m.v[c * n + y * m.w + x] = ((s[c] / t / 255.0 - MEAN[c]) / STD[c]) as f32;
                }
            }
        }
    }
    (m, k)
}

fn iou(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let i = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    i / ((a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - i + 1e-9)
}

/// Dai massimi della mappa ai rettangoli, in pixel dell'immagine data alla rete.
fn decode(classes: &Maps, sides: &Maps) -> Vec<Hit> {
    let (h, w) = (classes.h, classes.w);
    let n = h * w;
    let logit = (MIN_SCORE / (1.0 - MIN_SCORE)).ln() as f32;
    let mut hits = vec![];
    for c in 0..classes.c {
        let map = &classes.v[c * n..][..n];
        for (i, &v) in map.iter().enumerate().filter(|(_, v)| **v > logit) {
            let (y, x) = (i / w, i % w);
            let peak = (y.saturating_sub(1)..(y + 2).min(h)).all(|yy| (x.saturating_sub(1)..(x + 2).min(w)).all(|xx| map[yy * w + xx] <= v));
            if peak {
                let g = if KINDS[c] == Kind::Balcony { 4 } else { 0 };
                let d = |k: usize| (sides.v[(g + k) * n + i].clamp(-4.0, 6.0) as f64).exp();
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                hits.push(Hit { c, s: 1.0 / (1.0 + (-v as f64).exp()), b: [(cx - d(0)) * 4.0, (cy - d(1)) * 4.0, (cx + d(2)) * 4.0, (cy + d(3)) * 4.0] });
            }
        }
    }
    hits.sort_by(|a, b| b.s.total_cmp(&a.s));
    // Finestre e porte si escludono a vicenda, mentre un balcone può stare davanti a una finestra.
    let mut keep: Vec<Hit> = vec![];
    for a in hits {
        if !keep.iter().any(|k| (k.c == 2) == (a.c == 2) && iou(&k.b, &a.b) > 0.45) {
            keep.push(a);
        }
    }
    keep
}

/// `r` è la foto raddrizzata della zona [`area`].
pub fn find(r: &Rectified, p: &Project, plane: &Plane) -> Option<Vec<Found>> {
    let net = Net::new(MODEL)?;
    let (m, k) = input(&r.img, side(r.img.width() as f64, r.img.height() as f64));
    let (classes, sides) = net.run(&m);
    let s = r.mpp / k;
    let facades = facades(p, plane);
    let old: Vec<(bool, [f64; 4])> = p.items.iter().filter(|i| i.kind != Kind::Facade && i.shape != ShapeKind::Line).map(|i| (i.kind == Kind::Balcony, bounds(&i.pts.iter().filter_map(|q| plane.to_metric(*q)).collect::<Vec<_>>()))).collect();
    let found = decode(&classes, &sides).into_iter().filter_map(|a| {
        let b = [r.origin[0] + a.b[0] * s, r.origin[1] + a.b[1] * s, r.origin[0] + a.b[2] * s, r.origin[1] + a.b[3] * s];
        let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        // Solo sulla facciata, se è disegnata, e mai sopra un elemento già presente.
        let on = facades.is_empty() || facades.iter().any(|f| geom::contains(f, c));
        let free = !old.iter().any(|(bal, o)| *bal == (a.c == 2) && iou(o, &b) > 0.3);
        (on && free).then_some(Found { kind: KINDS[a.c], score: a.s, lo: [b[0], b[1]], hi: [b[2], b[3]] })
    });
    Some(found.collect())
}
