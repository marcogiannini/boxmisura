//! Geometria del fotoraddrizzamento: correzione dell'obiettivo, omografia e scala.
//!
//! La stessa matematica è in `Geom.kt` nella versione Android: se si cambia qui, va cambiata lì.

pub type P = [f64; 2];
type M3 = [f64; 9];

/// Distorsione radiale dell'obiettivo (modello a divisione, un solo coefficiente).
#[derive(Clone, Copy)]
pub struct Lens {
    cx: f64,
    cy: f64,
    r: f64,
    k: f64,
}

impl Lens {
    pub fn new(w: f64, h: f64, k: f64) -> Self {
        Lens { cx: w / 2.0, cy: h / 2.0, r: w.hypot(h) / 2.0, k }
    }

    /// Dal pixel della foto a quello di una foto senza distorsione.
    pub fn undistort(&self, p: P) -> P {
        let (x, y) = ((p[0] - self.cx) / self.r, (p[1] - self.cy) / self.r);
        let d = 1.0 + self.k * (x * x + y * y);
        [self.cx + x / d * self.r, self.cy + y / d * self.r]
    }

    pub fn distort(&self, p: P) -> Option<P> {
        let (x, y) = ((p[0] - self.cx) / self.r, (p[1] - self.cy) / self.r);
        let disc = 1.0 - 4.0 * self.k * (x * x + y * y);
        if disc < 0.0 {
            return None;
        }
        let s = 2.0 / (1.0 + disc.sqrt());
        Some([self.cx + x * s * self.r, self.cy + y * s * self.r])
    }
}

fn mul(m: &M3, p: P) -> [f64; 3] {
    [m[0] * p[0] + m[1] * p[1] + m[2], m[3] * p[0] + m[4] * p[1] + m[5], m[6] * p[0] + m[7] * p[1] + m[8]]
}

fn inverse(m: &M3) -> Option<M3> {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-9 || !det.is_finite() {
        return None;
    }
    let r = [e * i - f * h, c * h - b * i, b * f - c * e, f * g - d * i, a * i - c * g, c * d - a * f, d * h - e * g, b * g - a * h, a * e - b * d];
    Some(r.map(|v| v / det))
}

/// Omografia che porta il quadrato unitario (0,0)-(1,0)-(1,1)-(0,1) sui quattro punti.
fn square_to_quad(q: &[P; 4]) -> Option<M3> {
    let [p0, p1, p2, p3] = *q;
    let (dx1, dy1) = (p1[0] - p2[0], p1[1] - p2[1]);
    let (dx2, dy2) = (p3[0] - p2[0], p3[1] - p2[1]);
    let (sx, sy) = (p0[0] - p1[0] + p2[0] - p3[0], p0[1] - p1[1] + p2[1] - p3[1]);
    let den = dx1 * dy2 - dx2 * dy1;
    if den.abs() < 1e-9 {
        return None;
    }
    let g = (sx * dy2 - dx2 * sy) / den;
    let h = (dx1 * sy - sx * dy1) / den;
    Some([p1[0] - p0[0] + g * p1[0], p3[0] - p0[0] + h * p3[0], p0[0], p1[1] - p0[1] + g * p1[1], p3[1] - p0[1] + h * p3[1], p0[1], g, h, 1.0])
}

/// Mette i quattro punti in ordine: alto-sinistra, alto-destra, basso-destra, basso-sinistra.
pub fn order_quad(q: [P; 4]) -> [P; 4] {
    let c = [q.iter().map(|p| p[0]).sum::<f64>() / 4.0, q.iter().map(|p| p[1]).sum::<f64>() / 4.0];
    let mut v = q;
    v.sort_by(|a, b| (a[1] - c[1]).atan2(a[0] - c[0]).total_cmp(&(b[1] - c[1]).atan2(b[0] - c[0])));
    // Con y verso il basso, l'angolo cresce in senso orario: si parte dal punto più in alto a sinistra.
    let start = (0..4).min_by(|&i, &j| (v[i][0] + v[i][1]).total_cmp(&(v[j][0] + v[j][1]))).unwrap_or(0);
    [v[start], v[(start + 1) % 4], v[(start + 2) % 4], v[(start + 3) % 4]]
}

/// I quattro punti formano un quadrilatero convesso e non degenere.
pub fn is_convex(q: &[P; 4]) -> bool {
    let mut sign = 0.0;
    for i in 0..4 {
        let (a, b, c) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let cr = u[0] * v[1] - u[1] * v[0];
        if cr.abs() < 1e-3 * u[0].hypot(u[1]) * v[0].hypot(v[1]) + 1e-9 || cr * sign < 0.0 {
            return false;
        }
        sign = cr;
    }
    true
}

/// Da dove viene la focale usata per stimare il rapporto tra i lati.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocalSource {
    Exif,
    Perspective,
    Assumed,
}

/// Una misura presa sul posto: due punti della foto e la loro distanza reale in metri.
#[derive(Clone, Copy)]
pub struct Reference {
    pub a: P,
    pub b: P,
    pub len: f64,
}

/// Il piano della facciata, con la trasformazione tra foto e metri.
#[derive(Clone)]
pub struct Plane {
    lens: Lens,
    fwd: M3, // quadrato unitario → foto senza distorsione
    inv: M3,
    pub sx: f64,
    pub sy: f64,
    /// La scala è nota (c'è almeno una misura di riferimento).
    pub scaled: bool,
    /// Le misure coprono due direzioni: il rapporto larghezza/altezza è misurato, non stimato.
    pub two_directions: bool,
    pub focal: FocalSource,
}

impl Plane {
    pub fn new(w: f64, h: f64, k: f64, focal35: Option<f64>, quad: &[P; 4], refs: &[Reference]) -> Option<Plane> {
        if !is_convex(quad) {
            return None;
        }
        let lens = Lens::new(w, h, k);
        let fwd = square_to_quad(&quad.map(|p| lens.undistort(p)))?;
        let inv = inverse(&fwd)?;
        let (aspect, focal) = aspect(&fwd, w, h, focal35);
        let mut pl = Plane { lens, fwd, inv, sx: aspect, sy: 1.0, scaled: false, two_directions: false, focal };

        // Spostamenti (du, dv) nel quadrato unitario per ogni misura.
        let rows: Vec<(f64, f64, f64)> = refs
            .iter()
            .filter(|r| r.len > 0.0)
            .filter_map(|r| {
                let (a, b) = (pl.to_unit(r.a)?, pl.to_unit(r.b)?);
                let (du, dv) = (b[0] - a[0], b[1] - a[1]);
                (du.hypot(dv) > 1e-9).then_some((du, dv, r.len))
            })
            .collect();
        if rows.is_empty() {
            return Some(pl);
        }
        pl.scaled = true;

        // Con misure in direzioni diverse si ricavano le due scale: L² = sx²·du² + sy²·dv².
        let dirs: Vec<(f64, f64)> = rows
            .iter()
            .map(|(du, dv, _)| {
                let (x, y) = (aspect * du, *dv);
                let n = x * x + y * y;
                (x * x / n, y * y / n)
            })
            .collect();
        let independent = dirs.iter().enumerate().any(|(i, a)| dirs[i + 1..].iter().any(|b| (a.0 * b.1 - a.1 * b.0).abs() > 0.25));
        if independent {
            let (mut aa, mut ab, mut bb, mut ra, mut rb) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for (du, dv, l) in &rows {
                let (x, y) = (du * du / (l * l), dv * dv / (l * l));
                aa += x * x;
                ab += x * y;
                bb += y * y;
                ra += x;
                rb += y;
            }
            let det = aa * bb - ab * ab;
            let (x2, y2) = ((ra * bb - rb * ab) / det, (rb * aa - ra * ab) / det);
            if x2 > 0.0 && y2 > 0.0 && x2.is_finite() && y2.is_finite() {
                pl.sx = x2.sqrt();
                pl.sy = y2.sqrt();
                pl.two_directions = true;
                return Some(pl);
            }
        }
        // Una sola direzione: il rapporto tra i lati resta quello stimato dalla prospettiva.
        let s = rows.iter().map(|(du, dv, l)| l / (aspect * du).hypot(*dv)).sum::<f64>() / rows.len() as f64;
        pl.sx = aspect * s;
        pl.sy = s;
        Some(pl)
    }

    fn to_unit(&self, p: P) -> Option<P> {
        let u = self.lens.undistort(p);
        let r = mul(&self.inv, u);
        // Segno di w: positivo dalla parte della facciata, negativo oltre l'orizzonte.
        let w = r[2] * self.sign();
        (w > 1e-9).then(|| [r[0] / r[2], r[1] / r[2]])
    }

    fn sign(&self) -> f64 {
        let c = mul(&self.fwd, [0.5, 0.5]);
        let r = mul(&self.inv, [c[0] / c[2], c[1] / c[2]]);
        r[2].signum()
    }

    /// Dalla foto (pixel) al piano della facciata (metri, y verso il basso).
    pub fn to_metric(&self, p: P) -> Option<P> {
        self.to_unit(p).map(|u| [u[0] * self.sx, u[1] * self.sy])
    }

    /// Dal piano della facciata alla foto.
    pub fn to_photo(&self, m: P) -> Option<P> {
        let r = mul(&self.fwd, [m[0] / self.sx, m[1] / self.sy]);
        if r[2] <= 1e-9 {
            return None;
        }
        self.lens.distort([r[0] / r[2], r[1] / r[2]])
    }

    /// Quanti metri copre un pixel della foto intorno al punto (il lato peggiore).
    pub fn resolution(&self, p: P) -> Option<f64> {
        let c = self.to_metric(p)?;
        let x = self.to_metric([p[0] + 1.0, p[1]])?;
        let y = self.to_metric([p[0], p[1] + 1.0])?;
        Some(dist(c, x).max(dist(c, y)))
    }
}

/// Rapporto larghezza/altezza reale del rettangolo, ricavato dalla prospettiva e dalla focale.
fn aspect(h: &M3, w: f64, hh: f64, focal35: Option<f64>) -> (f64, FocalSource) {
    let (cx, cy) = (w / 2.0, hh / 2.0);
    let diag = w.hypot(hh);
    let a = [h[0] - cx * h[6], h[3] - cy * h[6], h[6]];
    let b = [h[1] - cx * h[7], h[4] - cy * h[7], h[7]];
    let ratio = |f: f64| {
        let n = |v: [f64; 3]| ((v[0] * v[0] + v[1] * v[1]) / (f * f) + v[2] * v[2]).sqrt();
        n(a) / n(b)
    };
    if let Some(f35) = focal35.filter(|f| (8.0..=600.0).contains(f)) {
        return (ratio(f35 / 43.2666 * diag), FocalSource::Exif);
    }
    // Se la prospettiva è marcata in entrambe le direzioni, la focale si ricava dalla foto.
    if a[2].abs() > 0.08 && b[2].abs() > 0.08 {
        let f = (-(a[0] * b[0] + a[1] * b[1]) / (a[2] * b[2])).sqrt();
        if f.is_finite() && (0.4 * diag..4.0 * diag).contains(&f) {
            return (ratio(f), FocalSource::Perspective);
        }
    }
    (ratio(0.6 * diag), FocalSource::Assumed)
}

pub fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub fn area(p: &[P]) -> f64 {
    (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>().abs() / 2.0
}

pub fn perimeter(p: &[P]) -> f64 {
    (0..p.len()).map(|i| dist(p[i], p[(i + 1) % p.len()])).sum()
}

pub fn centroid(p: &[P]) -> P {
    let n = p.len().max(1) as f64;
    [p.iter().map(|q| q[0]).sum::<f64>() / n, p.iter().map(|q| q[1]).sum::<f64>() / n]
}

pub fn contains(poly: &[P], p: P) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

/// Due lati del poligono si incrociano: la superficie calcolata non avrebbe senso.
pub fn self_intersects(p: &[P]) -> bool {
    let n = p.len();
    let side = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Fotocamera simulata: ruota intorno agli assi x e y e guarda il piano z = 0.
    pub struct Cam {
        pub f: f64,
        pub w: f64,
        pub h: f64,
        pub yaw: f64,
        pub pitch: f64,
        pub pos: [f64; 3],
    }
    impl Cam {
        pub fn shot(&self, m: P, z: f64) -> P {
            let v = [m[0] - self.pos[0], m[1] - self.pos[1], z - self.pos[2]];
            let (s, c) = self.yaw.sin_cos();
            let v = [c * v[0] - s * v[2], v[1], s * v[0] + c * v[2]];
            let (s, c) = self.pitch.sin_cos();
            let v = [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]];
            [self.w / 2.0 + self.f * v[0] / v[2], self.h / 2.0 + self.f * v[1] / v[2]]
        }
    }
    pub fn cam() -> Cam {
        Cam { f: 3000.0, w: 4000.0, h: 3000.0, yaw: 0.35, pitch: -0.3, pos: [-3.0, 8.0, -16.0] }
    }
    fn quad(c: &Cam, x: f64, y: f64, w: f64, h: f64) -> [P; 4] {
        [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map(|p| c.shot(p, 0.0))
    }
    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} invece di {b}");
    }

    #[test]
    fn due_misure_danno_dimensioni_esatte() {
        let c = cam();
        let q = quad(&c, 1.0, 1.0, 9.0, 6.0);
        let refs = [
            Reference { a: c.shot([4.0, 8.0], 0.0), b: c.shot([5.2, 8.0], 0.0), len: 1.2 },
            Reference { a: c.shot([4.0, 8.0], 0.0), b: c.shot([4.0, 5.6], 0.0), len: 2.4 },
        ];
        let p = Plane::new(c.w, c.h, 0.0, None, &q, &refs).unwrap();
        assert!(p.two_directions);
        let w = quad(&c, 2.5, 3.0, 1.3, 1.6).map(|v| p.to_metric(v).unwrap());
        close(dist(w[0], w[1]), 1.3, 1e-6);
        close(dist(w[1], w[2]), 1.6, 1e-6);
        close(area(&w), 2.08, 1e-6);
    }

    #[test]
    fn una_misura_con_focale_exif_o_dalla_prospettiva() {
        let c = cam();
        let q = quad(&c, 1.0, 1.0, 9.0, 6.0);
        let refs = [Reference { a: c.shot([4.0, 8.0], 0.0), b: c.shot([5.2, 8.0], 0.0), len: 1.2 }];
        let f35 = 3000.0 / 5000.0 * 43.2666;
        for (f, src) in [(Some(f35), FocalSource::Exif), (None, FocalSource::Perspective)] {
            let p = Plane::new(c.w, c.h, 0.0, f, &q, &refs).unwrap();
            assert_eq!(p.focal, src);
            assert!(p.scaled && !p.two_directions);
            let w = quad(&c, 2.5, 3.0, 1.3, 1.6).map(|v| p.to_metric(v).unwrap());
            close(dist(w[0], w[1]), 1.3, 1e-4);
            close(dist(w[1], w[2]), 1.6, 1e-4);
        }
    }

    #[test]
    fn foto_frontale() {
        let q = [[100.0, 100.0], [900.0, 100.0], [900.0, 500.0], [100.0, 500.0]];
        let p = Plane::new(1000.0, 600.0, 0.0, None, &q, &[Reference { a: [100.0, 100.0], b: [900.0, 100.0], len: 8.0 }]).unwrap();
        let m = q.map(|v| p.to_metric(v).unwrap());
        close(area(&m), 32.0, 1e-9);
    }

    #[test]
    fn andata_e_ritorno_con_distorsione() {
        let c = cam();
        let q = quad(&c, 1.0, 1.0, 9.0, 6.0);
        for k in [-0.2, 0.0, 0.15] {
            let p = Plane::new(c.w, c.h, k, None, &q, &[]).unwrap();
            for v in [[700.0, 900.0], [2500.0, 1500.0]] {
                let r = p.to_photo(p.to_metric(v).unwrap()).unwrap();
                close(dist(v, r), 0.0, 1e-6);
            }
        }
    }

    #[test]
    fn distorsione_corretta() {
        let c = cam();
        let l = Lens::new(c.w, c.h, -0.15);
        let shot = |x: f64, y: f64| l.distort(c.shot([x, y], 0.0)).unwrap();
        let q = [shot(1.0, 1.0), shot(10.0, 1.0), shot(10.0, 7.0), shot(1.0, 7.0)];
        let refs = [Reference { a: q[0], b: q[1], len: 9.0 }, Reference { a: q[1], b: q[2], len: 6.0 }];
        let m = |k: f64| {
            let p = Plane::new(c.w, c.h, k, None, &q, &refs).unwrap();
            dist(p.to_metric(shot(4.0, 4.0)).unwrap(), p.to_metric(shot(6.0, 4.0)).unwrap())
        };
        close(m(-0.15), 2.0, 1e-6);
        assert!((m(0.0) - 2.0).abs() > 0.01);
    }

    #[test]
    fn ordine_dei_punti() {
        let want = [[0.0, 0.0], [10.0, 1.0], [11.0, 8.0], [1.0, 9.0]];
        assert_eq!(order_quad([want[2], want[0], want[3], want[1]]), want);
        assert!(!is_convex(&[[0.0, 0.0], [10.0, 0.0], [2.0, 2.0], [0.0, 10.0]]));
        assert!(self_intersects(&[[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]));
        assert!(!self_intersects(&want));
    }
}
