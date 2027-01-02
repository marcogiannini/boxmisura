//! Esportazione: DXF (in metri), CSV, PDF con prospetti quotati in scala e fotopiano PNG.

use std::fmt::Write as _;

use image::codecs::jpeg::JpegEncoder;

use crate::config::Studio;
use crate::geom::{self, P, Plane};
use crate::i18n::{english, num, tr};
use crate::project::{Info, Item, Kind, Measure, Photo, Project, ShapeKind, Totals};
use crate::rectify;

/// Un prospetto pronto da esportare.
pub struct Part<'a> {
    pub p: &'a Project,
    pub plane: Plane,
    pub photo: &'a Photo,
}

/// Tutto il lavoro: dati comuni, intestazione e prospetti misurati.
pub struct Work<'a> {
    pub info: &'a Info,
    pub studio: &'a Studio,
    pub parts: Vec<Part<'a>>,
}

impl Work<'_> {
    pub fn totals(&self) -> Totals {
        self.parts.iter().fold(Totals::default(), |mut t, x| {
            t.add(&x.p.totals(&x.plane));
            t
        })
    }
}

/// Voci del computo con quantità e importo, e il totale.
pub fn bill(info: &Info, t: &Totals) -> (Vec<(f64, f64)>, f64) {
    // Importi al centesimo: la somma stampata deve tornare con le righe.
    let v: Vec<(f64, f64)> = info.costs.iter().map(|c| { let q = (c.basis.of(t) * 100.0).round() / 100.0; (q, (q * c.price * 100.0).round() / 100.0) }).collect();
    let sum = v.iter().map(|x| x.1).sum();
    (v, sum)
}

/// Solo ASCII: il DXF R12 non ha una codifica certa per gli accenti.
fn ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'À' => 'A',
            'È' | 'É' => 'E',
            'Ì' => 'I',
            'Ò' => 'O',
            'Ù' => 'U',
            'ç' => 'c',
            'ñ' => 'n',
            '²' => '2',
            c if c.is_ascii() && !c.is_ascii_control() => c,
            _ => '_',
        })
        .collect()
}

fn layer(it: &Item) -> &'static str {
    if it.shape == ShapeKind::Line {
        return "DISTANZE";
    }
    match it.kind {
        Kind::Facade => "FACCIATA",
        Kind::Window => "FINESTRE",
        Kind::Door => "PORTE",
        Kind::Opening => "APERTURE",
        Kind::Balcony => "BALCONI",
        Kind::Detail => "ALTRO",
    }
}

const LAYERS: [(&str, u8); 8] =
    [("FACCIATA", 30), ("FINESTRE", 5), ("PORTE", 3), ("APERTURE", 4), ("BALCONI", 6), ("ALTRO", 2), ("DISTANZE", 1), ("TESTI", 7)];

fn measured<'a>(p: &'a Project, plane: &Plane) -> Vec<(&'a Item, Measure)> {
    p.items.iter().filter_map(|i| Some((i, p.measure(plane, i)?))).collect()
}

/// DXF R12, unità metri, un layer per tipo di elemento. I prospetti stanno uno accanto all'altro.
pub fn dxf(w: &Work) -> String {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLTYPE\n70\n1\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n0\nENDTAB\n");
    let _ = write!(s, "0\nTABLE\n2\nLAYER\n70\n{}\n", LAYERS.len());
    for (n, c) in LAYERS {
        let _ = write!(s, "0\nLAYER\n2\n{n}\n70\n0\n62\n{c}\n6\nCONTINUOUS\n");
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let mut left = 0.0;
    for part in &w.parts {
        let all = measured(part.p, &part.plane);
        let pts = || all.iter().flat_map(|(_, m)| &m.pts);
        let (x0, x1) = (pts().map(|p| p[0]).fold(f64::MAX, f64::min), pts().map(|p| p[0]).fold(f64::MIN, f64::max));
        let y0 = pts().map(|p| p[1]).fold(f64::MIN, f64::max);
        if x0 > x1 {
            continue;
        }
        let tx = |q: &P| (left + q[0] - x0, y0 - q[1]);
        if w.parts.len() > 1 {
            let _ = write!(s, "0\nTEXT\n8\nTESTI\n10\n{left:.4}\n20\n-0.8000\n30\n0.0\n40\n0.350\n1\n{}\n", ascii(&part.p.name));
        }
        for (it, m) in &all {
            let l = layer(it);
            if it.shape == ShapeKind::Line {
                let ((ax, ay), (bx, by)) = (tx(&m.pts[0]), tx(&m.pts[1]));
                let _ = write!(s, "0\nLINE\n8\n{l}\n10\n{ax:.4}\n20\n{ay:.4}\n30\n0.0\n11\n{bx:.4}\n21\n{by:.4}\n31\n0.0\n");
            } else {
                let _ = write!(s, "0\nPOLYLINE\n8\n{l}\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n1\n");
                for q in &m.pts {
                    let (x, y) = tx(q);
                    let _ = write!(s, "0\nVERTEX\n8\n{l}\n10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n");
                }
                let _ = write!(s, "0\nSEQEND\n8\n{l}\n");
            }
            // La scritta di una facciata va in alto a sinistra, per non finire sulle finestre.
            let (x, y) = if it.kind == Kind::Facade && it.shape != ShapeKind::Line {
                let (x, y) = tx(&m.pts[0]);
                (x + 0.1, y + 0.1)
            } else {
                tx(&geom::centroid(&m.pts))
            };
            let h = (m.width.max(m.length * 0.2) * 0.08).clamp(0.08, 0.25);
            let _ = write!(s, "0\nTEXT\n8\nTESTI\n10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n40\n{h:.3}\n1\n{}\n", ascii(&format!("{} {}", it.name, short(it, m))));
        }
        left += x1 - x0 + 2.0;
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// Misure in breve: «1,20 × 1,50 m» o «3,45 m».
pub fn short(it: &Item, m: &Measure) -> String {
    match it.shape {
        ShapeKind::Rect => format!("{} x {} m", num(m.width, 2), num(m.height, 2)),
        ShapeKind::Poly => format!("{} m²", num(m.area, 2)),
        ShapeKind::Line => format!("{} m", num(m.length, 2)),
    }
}

fn headers() -> [&'static str; 8] {
    [
        tr("Nome", "Name"),
        tr("Tipo", "Type"),
        tr("Larghezza (m)", "Width (m)"),
        tr("Altezza (m)", "Height (m)"),
        tr("Superficie (m²)", "Area (m²)"),
        tr("Perimetro (m)", "Perimeter (m)"),
        tr("Sporgenza (m)", "Projection (m)"),
        tr("Note", "Notes"),
    ]
}

fn row(it: &Item, m: &Measure) -> [String; 8] {
    let line = it.shape == ShapeKind::Line;
    let dim = |v: f64| if line { String::new() } else { num(v, 2) };
    [
        it.name.clone(),
        if line { tr("Distanza", "Distance").into() } else { it.kind.label().into() },
        dim(m.width),
        dim(m.height),
        dim(m.area),
        num(m.length, 2),
        if it.depth == 0.0 { String::new() } else { num(it.depth, 2) },
        if m.crossed { tr("i lati si incrociano", "the sides cross").into() } else { String::new() },
    ]
}

/// Righe del riepilogo delle superfici.
pub fn summary(p: &Project, plane: &Plane) -> Vec<(String, f64)> {
    let t = p.totals(plane);
    let mut v = vec![(tr("Superficie lorda", "Gross area").to_string(), t.gross), (tr("Aperture", "Openings").into(), t.openings)];
    if p.min_opening > 0.0 {
        v.push((format!("{} {} m²", tr("Aperture detratte, da", "Openings deducted, from"), num(p.min_opening, 2)), t.deducted));
    }
    v.push((tr("Superficie netta", "Net area").into(), t.net));
    if t.reveals > 0.0 {
        v.push((format!("{} {} m", tr("Spallette, profondità", "Reveals, depth"), num(p.reveal, 2)), t.reveals));
    }
    v
}

/// CSV che Excel e LibreOffice aprono con un doppio clic (separatore e decimali della lingua).
pub fn csv(w: &Work) -> String {
    let sep = if english() { "," } else { ";" };
    let q = |s: &str| {
        // Un nome che inizia con = + - @ verrebbe eseguito come formula.
        let s = if s.starts_with(['=', '+', '-', '@']) && s.replace(',', ".").parse::<f64>().is_err() { format!("'{s}") } else { s.to_string() };
        if s.contains([',', ';', '"', '\n']) && s.replace(',', ".").parse::<f64>().is_err() { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let mut out = String::from("\u{feff}");
    let mut line = |c: &[String]| {
        out.push_str(&c.iter().map(|s| q(s)).collect::<Vec<_>>().join(sep));
        out.push_str("\r\n");
    };
    let many = w.parts.len() > 1;
    for (i, part) in w.parts.iter().enumerate() {
        if i > 0 {
            line(&[]);
        }
        if many {
            line(std::slice::from_ref(&part.p.name));
        }
        line(&headers().map(String::from));
        for (it, m) in measured(part.p, &part.plane) {
            line(&row(it, &m));
        }
        line(&[]);
        for (k, v) in summary(part.p, &part.plane) {
            line(&[k, String::new(), String::new(), String::new(), num(v, 2)]);
        }
    }
    let t = w.totals();
    if many {
        line(&[]);
        line(&[tr("Totale edificio", "Whole building").into()]);
        for (k, v) in totals_rows(&t) {
            line(&[k.into(), String::new(), String::new(), String::new(), num(v, 2)]);
        }
    }
    if !w.info.costs.is_empty() {
        let (rows, sum) = bill(w.info, &t);
        line(&[]);
        line(&[tr("Voce", "Item"), tr("Calcolata su", "Based on"), tr("Quantità", "Quantity"), tr("Unità", "Unit"), tr("Prezzo (€)", "Price (€)"), tr("Importo (€)", "Amount (€)")].map(String::from));
        for (c, (qty, amount)) in w.info.costs.iter().zip(rows) {
            line(&[c.name.clone(), c.basis.label().into(), num(qty, 2), c.basis.unit().into(), num(c.price, 2), num(amount, 2)]);
        }
        line(&[tr("Totale", "Total").into(), String::new(), String::new(), String::new(), String::new(), num(sum, 2)]);
    }
    out
}

fn totals_rows(t: &Totals) -> Vec<(&'static str, f64)> {
    let mut v = vec![(tr("Superficie lorda", "Gross area"), t.gross), (tr("Aperture detratte", "Openings deducted"), t.deducted), (tr("Superficie netta", "Net area"), t.net)];
    if t.reveals > 0.0 {
        v.push((tr("Spallette", "Reveals"), t.reveals));
    }
    v
}

const INK: [f64; 3] = [0.1; 3];
const GREY: [f64; 3] = [0.4; 3];
const RULE: [f64; 3] = [0.75; 3];
const M: f64 = 40.0;
/// A4 in punti.
const A4: (f64, f64) = (595.0, 842.0);

/// PDF A4: per ogni prospetto la foto raddrizzata con la tabella e il disegno quotato in scala; in fondo il computo.
pub fn pdf(w: &Work) -> Result<Vec<u8>, String> {
    let mut d = Pdf::default();
    let mut y = d.open(A4);
    if let Some(f) = &w.studio.logo && let Some((jpg, iw, ih)) = logo(f) {
        let s = (130.0 / iw as f64).min(46.0 / ih as f64);
        let (lw, lh) = (iw as f64 * s, ih as f64 * s);
        d.image(jpg, iw, ih, A4.0 - M - lw, y - lh + 14.0, lw, lh);
    }
    let lines: Vec<&str> = w.studio.lines.lines().map(str::trim).filter(|l| !l.is_empty()).take(4).collect();
    if !w.studio.name.trim().is_empty() || !lines.is_empty() || w.studio.logo.is_some() {
        let top = y;
        d.c.text(M, y, 12.0, true, &clip(w.studio.name.trim(), 60), INK);
        for l in &lines {
            y -= 12.0;
            d.c.text(M, y, 9.0, false, &clip(l, 80), GREY);
        }
        y = y.min(if w.studio.logo.is_some() { top - 32.0 } else { y }) - 12.0;
        d.c.path(&[(M, y), (A4.0 - M, y)], false, RULE, 0.8);
        y -= 26.0;
    }
    d.c.text(M, y, 18.0, true, &clip(&w.info.title, 48), INK);
    y -= 18.0;
    d.c.text(M, y, 9.5, false, tr("Rilievo fotografico della facciata - misure in metri", "Photographic facade survey - measurements in metres"), GREY);
    y -= 4.0;
    for (k, v) in [(tr("Committente", "Client"), &w.info.client), (tr("Indirizzo", "Address"), &w.info.address)] {
        if !v.trim().is_empty() {
            y -= 13.0;
            d.c.text(M, y, 9.5, true, k, GREY);
            d.c.text(M + 70.0, y, 9.5, false, &clip(v.trim(), 85), INK);
        }
    }
    y -= if w.parts.len() > 1 { 32.0 } else { 20.0 };
    let many = w.parts.len() > 1;
    for (i, part) in w.parts.iter().enumerate() {
        if i > 0 {
            y = d.open(A4);
        }
        if many {
            d.c.text(M, y, 14.0, true, &clip(&part.p.name, 60), INK);
            y -= 14.0;
        }
        photo_sheet(&mut d, part, y)?;
        elevation(&mut d, part);
    }
    if many || !w.info.costs.is_empty() {
        bill_sheet(&mut d, w);
    }
    Ok(d.finish())
}

/// Foto raddrizzata con gli elementi, riepilogo e tabella delle misure.
fn photo_sheet(d: &mut Pdf, part: &Part, top: f64) -> Result<(), String> {
    let (p, plane) = (part.p, &part.plane);
    let ext = rectify::items_extent(p, plane).ok_or("fotopiano")?;
    let r = rectify::render(&part.photo.rgb, p, plane, ext, 2200);
    // Le zone fuori dalla foto diventano bianche.
    let mut rgb = image::RgbImage::from_pixel(r.img.width(), r.img.height(), image::Rgb([255; 3]));
    for (o, i) in rgb.pixels_mut().zip(r.img.pixels()) {
        if i[3] > 0 {
            o.0 = [i[0], i[1], i[2]];
        }
    }
    let (iw, ih) = (rgb.width() as f64, rgb.height() as f64);
    let s = ((A4.0 - 2.0 * M) / iw).min((top - 360.0).clamp(240.0, 400.0) / ih);
    let (dw, dh) = (iw * s, ih * s);
    let (ix, iy) = ((A4.0 - dw) / 2.0, top - dh);
    d.image(jpeg(&rgb)?, rgb.width(), rgb.height(), ix, iy, dw, dh);
    let to = |q: &P| (ix + (q[0] - r.origin[0]) / r.mpp * s, iy + dh - (q[1] - r.origin[1]) / r.mpp * s);
    let all = measured(p, plane);
    for (it, _) in &all {
        let pts: Vec<(f64, f64)> = it.pts.iter().filter_map(|q| plane.to_metric(*q)).map(|q| to(&q)).collect();
        d.c.path(&pts, it.shape != ShapeKind::Line, color(it.kind), if it.kind == Kind::Facade { 1.8 } else { 1.2 });
    }
    // Le etichette per ultime, così nessuna linea le copre.
    for (n, (it, _)) in all.iter().enumerate() {
        let pts: Vec<P> = it.pts.iter().filter_map(|q| plane.to_metric(*q)).collect();
        let (x, y) = if it.kind == Kind::Facade && it.shape != ShapeKind::Line { let (x, y) = to(&pts[0]); (x + 9.0, y - 8.0) } else { to(&geom::centroid(&pts)) };
        d.c.tag(x, y, &(n + 1).to_string(), color(it.kind));
    }
    let mut y = iy - 26.0;
    for (k, v) in summary(p, plane) {
        let bold = k == tr("Superficie netta", "Net area");
        d.c.text(M, y, 11.0, bold, &k, INK);
        d.c.right(M + 260.0, y, 11.0, bold, &format!("{} m²", num(v, 2)), INK);
        y -= 16.0;
    }
    y -= 10.0;
    let cols = [M + 18.0, M + 150.0, M + 300.0, M + 355.0, M + 415.0, M + 465.0, A4.0 - M];
    let head = |c: &mut Canvas, y: f64| {
        c.text(M, y, 8.5, true, "N.", GREY);
        c.text(cols[0], y, 8.5, true, headers()[0], GREY);
        c.text(cols[1], y, 8.5, true, headers()[1], GREY);
        for (i, h) in [tr("Largh.", "Width"), tr("Altezza", "Height"), tr("Sup. m²", "Area m²"), tr("Perim.", "Perim."), tr("Sporg.", "Proj.")].iter().enumerate() {
            c.right(cols[i + 2], y, 8.5, true, h, GREY);
        }
        c.path(&[(M, y - 5.0), (A4.0 - M, y - 5.0)], false, RULE, 0.6);
    };
    if y < 90.0 {
        y = d.open(A4);
    }
    head(&mut d.c, y);
    y -= 19.0;
    for (n, (it, m)) in all.iter().enumerate() {
        if y < 50.0 {
            y = d.open(A4);
            head(&mut d.c, y);
            y -= 19.0;
        }
        let r = row(it, m);
        d.c.text(M, y, 9.5, false, &(n + 1).to_string(), INK);
        d.c.text(cols[0], y, 9.5, false, &clip(&r[0], 24), INK);
        d.c.text(cols[1], y, 9.5, false, &r[1], INK);
        for i in 2..7 {
            d.c.right(cols[i], y, 9.5, false, &r[i], INK);
        }
        y -= 15.0;
    }
    Ok(())
}

/// Scale dei disegni, dalla più grande.
const SCALES: [f64; 9] = [10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0];

/// Scala e orientamento (`true` = orizzontale) con cui un disegno di `w` × `h` metri sta su un foglio A4.
pub fn fit(w: f64, h: f64) -> Option<(f64, bool)> {
    // Intorno al disegno servono i margini, il titolo e le quote.
    let ok = |s: f64, land: bool| {
        let (pw, ph) = if land { (A4.1, A4.0) } else { A4 };
        w * PT / s <= pw - 2.0 * M - 62.0 && h * PT / s <= ph - 190.0
    };
    SCALES.iter().find_map(|s| [false, true].into_iter().find(|l| ok(*s, *l)).map(|l| (*s, l)))
}
/// Punti in un metro.
const PT: f64 = 72.0 / 0.0254;

/// Posizioni da quotare: quelle a meno di 8 cm sono la stessa.
pub fn marks(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = vec![];
    let mut group: Vec<f64> = vec![];
    for x in v {
        if group.first().is_some_and(|f| x - f > 0.08) {
            out.push(group.iter().sum::<f64>() / group.len() as f64);
            group.clear();
        }
        group.push(x);
    }
    if !group.is_empty() {
        out.push(group.iter().sum::<f64>() / group.len() as f64);
    }
    out
}

/// Disegno quotato in scala, senza la foto.
fn elevation(d: &mut Pdf, part: &Part) {
    let all: Vec<(usize, &Item, Measure)> = measured(part.p, &part.plane).into_iter().enumerate().map(|(n, (i, m))| (n + 1, i, m)).collect();
    let pts = || all.iter().flat_map(|(_, _, m)| &m.pts);
    let side = |i: usize| (pts().map(|p| p[i]).fold(f64::MAX, f64::min), pts().map(|p| p[i]).fold(f64::MIN, f64::max));
    let ((x0, x1), (y0, y1)) = (side(0), side(1));
    let Some((scale, land)) = fit(x1 - x0, y1 - y0) else { return };
    let page = if land { (A4.1, A4.0) } else { A4 };
    let top = d.open(page);
    d.c.text(M, top, 14.0, true, &format!("{} - {}", clip(&part.p.name, 50), tr("disegno quotato", "dimensioned drawing")), INK);
    d.c.text(M, top - 15.0, 9.5, false, &format!("{} 1:{scale:.0} ({}), {}", tr("Scala", "Scale"), tr("stampa al 100%, senza adattare alla pagina", "print at 100%, without fitting to page"), tr("misure in metri", "measurements in metres")), GREY);
    let k = PT / scale;
    let (dw, dh) = ((x1 - x0) * k, (y1 - y0) * k);
    let (ox, oy) = (M + 52.0 + (page.0 - 2.0 * M - 62.0 - dw) / 2.0, top - 40.0);
    let to = |q: &P| (ox + (q[0] - x0) * k, oy - (q[1] - y0) * k);
    for facade in [true, false] {
        for (_, it, m) in all.iter().filter(|(_, i, _)| (i.kind == Kind::Facade && i.shape != ShapeKind::Line) == facade) {
            let pts: Vec<(f64, f64)> = m.pts.iter().map(to).collect();
            d.c.path(&pts, it.shape != ShapeKind::Line, if facade { INK } else { color(it.kind).map(|v| v * 0.6) }, if facade { 1.2 } else { 0.8 });
        }
    }
    for (n, it, m) in all.iter().filter(|(_, i, _)| i.kind != Kind::Facade || i.shape == ShapeKind::Line) {
        let (x, mut y) = to(&geom::centroid(&m.pts));
        let (w, mut h) = (m.width * k, m.height * k);
        let n = n.to_string();
        // Un balcone davanti: la scritta va nella parte che resta visibile sopra il parapetto.
        if it.kind.is_opening() {
            let c = geom::centroid(&m.pts)[0];
            let (t, b) = m.pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
            let bal = all.iter().filter(|(_, i, _)| i.kind == Kind::Balcony).filter_map(|(_, _, q)| {
                let b = |i: usize| (q.pts.iter().map(|p| p[i]).fold(f64::MAX, f64::min), q.pts.iter().map(|p| p[i]).fold(f64::MIN, f64::max));
                (b(0).0 < c && c < b(0).1).then(|| b(1).0)
            });
            if let Some(cut) = bal.filter(|v| *v > t + 0.3 * (b - t) && *v < b).min_by(f64::total_cmp) {
                h = (cut - t) * k;
                y = to(&[0.0, (t + cut) / 2.0]).1;
            }
        }
        if it.shape == ShapeKind::Line {
            d.c.center(x, y + 2.5, 6.5, false, &num(m.length, 2), INK);
            continue;
        }
        let one = format!("{} x {}", num(m.width, 2), num(m.height, 2));
        let (l, a) = (num(m.width, 2), num(m.height, 2));
        if width(&one, false) * 6.0 < w - 3.0 && h > 17.0 {
            d.c.center(x, y + 1.5, 7.0, true, &n, INK);
            d.c.center(x, y - 6.0, 6.0, false, &one, GREY);
        } else if width(&l, false) * 6.0 < w - 2.0 && h > 24.0 {
            d.c.center(x, y + 5.0, 7.0, true, &n, INK);
            d.c.center(x, y - 2.5, 6.0, false, &l, GREY);
            d.c.center(x, y - 9.5, 6.0, false, &a, GREY);
        } else if width(&n, true) * 7.0 < w - 1.0 && h > 7.0 {
            d.c.center(x, y - 2.5, 7.0, true, &n, INK);
        }
    }
    // Catene di quote: aperture e facciata, poi la misura totale.
    let edges = |i: usize| -> Vec<f64> { marks(all.iter().filter(|(_, it, _)| it.kind != Kind::Detail && it.kind != Kind::Balcony && it.shape != ShapeKind::Line).flat_map(|(_, _, m)| { let v = m.pts.iter().map(move |p| p[i]); [v.clone().fold(f64::MAX, f64::min), v.fold(f64::MIN, f64::max)] }).collect()) };
    let (by, lx) = (oy - dh - 16.0, ox - 16.0);
    let mut chain = |v: &[f64], off: f64, vertical: bool| {
        let at = |t: f64| if vertical { (lx - off, oy - (t - y0) * k) } else { (ox + (t - x0) * k, by - off) };
        for w in v.windows(2) {
            let (a, b) = (at(w[0]), at(w[1]));
            d.c.path(&[a, b], false, GREY, 0.5);
            for q in [a, b] {
                d.c.path(&[(q.0 - 2.2, q.1 - 2.2), (q.0 + 2.2, q.1 + 2.2)], false, INK, 0.9);
            }
            let (t, len) = (num(w[1] - w[0], 2), (w[1] - w[0]) * k);
            let room = width(&t, false) * 6.5;
            let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if vertical {
                if room < len - 2.0 { d.c.rotated(mx - 3.0, my - room / 2.0, 6.5, &t) } else if len > 7.0 { d.c.right(mx - 3.0, my - 2.2, 6.5, false, &t, INK) }
            } else if room < len - 2.0 {
                d.c.center(mx, my + 3.0, 6.5, false, &t, INK);
            } else if len > 7.0 {
                d.c.rotated(mx + 2.2, my - room - 3.5, 6.5, &t);
            }
        }
    };
    for (i, vertical) in [(0, false), (1, true)] {
        let v = edges(i);
        if v.len() > 2 {
            chain(&v, 0.0, vertical);
        }
        let all = if vertical { [y0, y1] } else { [x0, x1] };
        chain(&if v.len() > 1 { [v[0], v[v.len() - 1]] } else { all }, if v.len() > 2 { 24.0 } else { 0.0 }, vertical);
    }
    // Scala grafica: resta giusta anche se la stampa viene ridotta.
    let unit = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0].into_iter().find(|u| u * k > 45.0).unwrap_or(50.0);
    let (sx, sy) = (M, 44.0);
    d.c.path(&[(sx, sy), (sx + 2.0 * unit * k, sy)], false, INK, 1.0);
    for i in 0..3 {
        let x = sx + i as f64 * unit * k;
        d.c.path(&[(x, sy - 2.5), (x, sy + 2.5)], false, INK, 1.0);
        let t = num(i as f64 * unit, usize::from(unit < 1.0));
        d.c.center(x, sy + 5.0, 7.0, false, &if i == 2 { format!("{t} m") } else { t }, INK);
    }
}

/// Totali dell'edificio e computo.
fn bill_sheet(d: &mut Pdf, w: &Work) {
    let t = w.totals();
    let mut y = d.open(A4);
    let right = A4.0 - M;
    if w.parts.len() > 1 {
        d.c.text(M, y, 14.0, true, tr("Tutto l'edificio", "Whole building"), INK);
        y -= 24.0;
        let cols = [M + 275.0, M + 350.0, M + 430.0, right];
        for (x, h) in cols.iter().zip([tr("Lorda m²", "Gross m²"), tr("Detratte m²", "Deducted m²"), tr("Spallette m²", "Reveals m²"), tr("Netta m²", "Net m²")]) {
            d.c.right(*x, y, 8.5, true, h, GREY);
        }
        d.c.text(M, y, 8.5, true, tr("Prospetto", "Elevation"), GREY);
        d.c.path(&[(M, y - 5.0), (right, y - 5.0)], false, RULE, 0.6);
        let rows = w.parts.iter().map(|x| (x.p.name.clone(), x.p.totals(&x.plane), false)).chain([(tr("Totale", "Total").to_string(), t.clone(), true)]);
        for (n, t, bold) in rows {
            y -= if bold { 20.0 } else { 17.0 };
            if y < 60.0 {
                y = d.open(A4);
            }
            if bold {
                d.c.path(&[(M, y + 13.0), (right, y + 13.0)], false, RULE, 0.6);
            }
            d.c.text(M, y, 10.0, bold, &clip(&n, 40), INK);
            for (x, v) in cols.iter().zip([t.gross, t.deducted, t.reveals, t.net]) {
                d.c.right(*x, y, 10.0, bold, &num(v, 2), INK);
            }
        }
        y -= 44.0;
    }
    if w.info.costs.is_empty() {
        return;
    }
    if y < 200.0 {
        y = d.open(A4);
    }
    d.c.text(M, y, 14.0, true, tr("Computo", "Cost estimate"), INK);
    y -= 24.0;
    let cols = [M + 185.0, M + 365.0, M + 385.0, M + 445.0, right];
    d.c.text(M, y, 8.5, true, tr("Voce", "Item"), GREY);
    d.c.text(cols[0], y, 8.5, true, tr("Calcolata su", "Based on"), GREY);
    for (x, h) in [(cols[1], tr("Quantità", "Quantity")), (cols[3], tr("Prezzo €", "Price €")), (cols[4], tr("Importo €", "Amount €"))] {
        d.c.right(x, y, 8.5, true, h, GREY);
    }
    d.c.path(&[(M, y - 5.0), (right, y - 5.0)], false, RULE, 0.6);
    let (rows, sum) = bill(w.info, &t);
    for (c, (q, a)) in w.info.costs.iter().zip(rows) {
        y -= 18.0;
        if y < 70.0 {
            y = d.open(A4);
        }
        d.c.text(M, y, 10.0, false, &clip(&c.name, 34), INK);
        d.c.text(cols[0], y, 10.0, false, c.basis.label(), INK);
        d.c.right(cols[1], y, 10.0, false, &num(q, 2), INK);
        d.c.text(cols[1] + 4.0, y, 10.0, false, c.basis.unit(), GREY);
        d.c.right(cols[3], y, 10.0, false, &money(c.price), INK);
        d.c.right(cols[4], y, 10.0, false, &money(a), INK);
    }
    y -= 12.0;
    d.c.path(&[(M, y), (right, y)], false, RULE, 0.6);
    d.c.text(M, y - 17.0, 12.0, true, tr("Totale", "Total"), INK);
    d.c.right(right, y - 17.0, 12.0, true, &format!("€ {}", money(sum)), INK);
}

/// Importo con il separatore delle migliaia.
pub fn money(v: f64) -> String {
    let s = num(v, 2);
    let (int, dec) = s.split_at(s.len() - 3);
    let (sign, int) = int.strip_prefix('-').map_or(("", int), |i| ("-", i));
    let mut o = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            o.push(if english() { ',' } else { '.' });
        }
        o.push(c);
    }
    format!("{sign}{o}{dec}")
}

fn color(k: Kind) -> [f64; 3] {
    k.rgb().map(|v| v as f64 / 255.0)
}

fn jpeg(rgb: &image::RgbImage) -> Result<Vec<u8>, String> {
    let mut jpg = vec![];
    JpegEncoder::new_with_quality(&mut jpg, 85).encode_image(rgb).map_err(|e| e.to_string())?;
    Ok(jpg)
}

/// Il logo su fondo bianco, ridotto: nel PDF occupa pochi centimetri.
fn logo(f: &std::path::Path) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::ImageReader::open(f).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = if img.width().max(img.height()) > 900 { img.resize(900, 900, image::imageops::FilterType::Lanczos3) } else { img }.into_rgba8();
    let mut rgb = image::RgbImage::new(img.width(), img.height());
    for (o, i) in rgb.pixels_mut().zip(img.pixels()) {
        let a = i[3] as u32;
        o.0 = [0, 1, 2].map(|k| ((i[k] as u32 * a + 255 * (255 - a)) / 255) as u8);
    }
    Some((jpeg(&rgb).ok()?, rgb.width(), rgb.height()))
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { s.chars().take(n - 1).collect::<String>() + "…" }
}

/// Istruzioni di disegno di una pagina PDF.
#[derive(Default)]
struct Canvas(Vec<u8>);

impl Canvas {
    fn raw(&mut self, s: &str) {
        self.0.extend_from_slice(s.as_bytes());
    }
    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str, c: [f64; 3]) {
        self.raw(&format!("BT {:.3} {:.3} {:.3} rg /F{} {size} Tf {x:.2} {y:.2} Td (", c[0], c[1], c[2], if bold { 2 } else { 1 }));
        self.string(s);
    }
    /// Testo in verticale, dal basso verso l'alto.
    fn rotated(&mut self, x: f64, y: f64, size: f64, s: &str) {
        self.raw(&format!("BT 0.1 0.1 0.1 rg /F1 {size} Tf 0 1 -1 0 {x:.2} {y:.2} Tm ("));
        self.string(s);
    }
    fn center(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str, c: [f64; 3]) {
        self.text(x - width(s, bold) * size / 2.0, y, size, bold, s, c);
    }
    fn string(&mut self, s: &str) {
        for b in winansi(s) {
            if matches!(b, b'(' | b')' | b'\\') {
                self.0.push(b'\\');
            }
            self.0.push(b);
        }
        self.raw(") Tj ET\n");
    }
    /// Testo allineato a destra (larghezze di Helvetica).
    fn right(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str, c: [f64; 3]) {
        self.text(x - width(s, bold) * size, y, size, bold, s, c);
    }
    fn path(&mut self, pts: &[(f64, f64)], close: bool, c: [f64; 3], w: f64) {
        self.raw(&format!("{:.3} {:.3} {:.3} RG {w} w 1 j ", c[0], c[1], c[2]));
        for (i, (x, y)) in pts.iter().enumerate() {
            self.raw(&format!("{x:.2} {y:.2} {} ", if i == 0 { "m" } else { "l" }));
        }
        self.raw(if close { "s\n" } else { "S\n" });
    }
    fn tag(&mut self, x: f64, y: f64, s: &str, c: [f64; 3]) {
        let w = width(s, true) * 8.0 + 6.0;
        self.raw(&format!("{:.3} {:.3} {:.3} rg {:.2} {:.2} {w:.2} 11 re f\n", c[0], c[1], c[2], x - w / 2.0, y - 5.5));
        self.text(x - w / 2.0 + 3.0, y - 2.9, 8.0, true, s, [0.05; 3]);
    }
}

fn width(s: &str, bold: bool) -> f64 {
    s.chars()
        .map(|c| match c {
            '0'..='9' => 0.556,
            ',' | '.' | ' ' | 'l' | 'i' | 'j' | 't' | 'f' | 'I' => 0.278,
            '-' | 'r' | '²' | '(' | ')' => 0.333,
            'm' => if bold { 0.889 } else { 0.833 },
            'A' | 'S' | 'P' | 'E' | 'V' => 0.667,
            'L' => if bold { 0.611 } else { 0.556 },
            'W' => 0.944,
            'N' | 'H' | 'D' | 'R' => 0.722,
            c if bold && "bdghnopqu".contains(c) => 0.611,
            's' | 'z' | 'c' | 'k' | 'v' | 'x' | 'y' => if bold { 0.556 } else { 0.5 },
            _ => 0.556,
        })
        .sum()
}

fn winansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            '…' => 0x85,
            '’' => 0x92,
            '–' => 0x96,
            '×' => 0xd7,
            '€' => 0x80,
            c if (c as u32) < 0x20 => b' ',
            c if (c as u32) < 0x7f || (0xa0..0x100).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        })
        .collect()
}

/// Il documento: le pagine finite, quella in corso e le immagini.
#[derive(Default)]
struct Pdf {
    pages: Vec<(Vec<u8>, (f64, f64))>,
    images: Vec<(Vec<u8>, u32, u32)>,
    c: Canvas,
    size: (f64, f64),
}

impl Pdf {
    /// Chiude la pagina in corso e ne apre un'altra; restituisce l'altezza della prima riga.
    fn open(&mut self, size: (f64, f64)) -> f64 {
        self.close();
        self.size = size;
        size.1 - 52.0
    }
    fn close(&mut self) {
        if self.size.0 == 0.0 {
            return;
        }
        let n = self.pages.len() + 1;
        self.c.text(M, 26.0, 8.0, false, tr("Misure ricavate da una foto: verificare sul posto quando serve precisione. BoxMisura - marcosbox.com", "Measured from a photo: check on site when accuracy matters. BoxMisura - marcosbox.com"), [0.5; 3]);
        self.c.right(self.size.0 - M, 26.0, 8.0, false, &n.to_string(), [0.5; 3]);
        self.pages.push((std::mem::take(&mut self.c).0, self.size));
    }
    #[allow(clippy::too_many_arguments)]
    fn image(&mut self, jpg: Vec<u8>, iw: u32, ih: u32, x: f64, y: f64, w: f64, h: f64) {
        self.c.raw(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /Im{} Do Q\n", self.images.len()));
        self.images.push((jpg, iw, ih));
    }
    fn finish(mut self) -> Vec<u8> {
        self.close();
        let (pages, images) = (&self.pages, &self.images);
        let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut pos = vec![];
        let mut obj = |head: String, stream: Option<&[u8]>| {
            pos.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{head}\n", pos.len()).as_bytes());
            if let Some(s) = stream {
                out.extend_from_slice(b"stream\n");
                out.extend_from_slice(s);
                out.extend_from_slice(b"\nendstream\n");
            }
            out.extend_from_slice(b"endobj\n");
        };
        let first = 5 + images.len();
        let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", first + i * 2)).collect();
        obj("<< /Type /Catalog /Pages 2 0 R >>".into(), None);
        obj(format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")), None);
        for f in ["Helvetica", "Helvetica-Bold"] {
            obj(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>"), None);
        }
        for (jpg, iw, ih) in images {
            obj(format!("<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", jpg.len()), Some(jpg));
        }
        let im: String = (0..images.len()).map(|i| format!("/Im{i} {} 0 R ", 5 + i)).collect();
        for (i, (p, (w, h))) in pages.iter().enumerate() {
            obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> /XObject << {im}>> >> /Contents {} 0 R >>", first + 1 + i * 2), None);
            obj(format!("<< /Length {} >>", p.len()), Some(p));
        }
        let start = out.len();
        let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", pos.len() + 1);
        for p in &pos {
            let _ = writeln!(tail, "{p:010} 00000 n ");
        }
        let _ = write!(tail, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", pos.len() + 1);
        out.extend_from_slice(tail.as_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{self, Basis, Cost, tests::sample};

    #[test]
    fn dxf_e_csv() {
        let mut p = sample();
        p.items[1].name = "=1+1; prova".into();
        let photo = Photo { bytes: vec![], name: String::new(), rgb: image::RgbImage::new(1, 1), focal35: None };
        let mut info = Info { title: "Casa".into(), ..Default::default() };
        let studio = Studio::default();
        let part = |p| Part { p, plane: Project::solve(p).unwrap(), photo: &photo };
        let d = dxf(&Work { info: &info, studio: &studio, parts: vec![part(&p)] });
        assert!(d.is_ascii() && d.ends_with("EOF\n") && d.matches("\nPOLYLINE\n").count() == 4);
        assert!(d.contains("10\n10.0000\n20\n8.0000\n"));
        let c = csv(&Work { info: &info, studio: &studio, parts: vec![part(&p)] });
        assert!(c.contains("\"'=1+1; prova\";Finestra;1,20;1,50;1,80;5,40"), "{c}");
        assert!(c.contains("Superficie netta;;;;75,44") && !c.contains("Totale"), "{c}");
        // Due prospetti: totali sommati e computo sull'edificio intero.
        info.costs = vec![Cost { name: "Pittura".into(), basis: Basis::Net, price: 10.0 }, Cost { name: "Ponteggio".into(), basis: Basis::Gross, price: 12.5 }];
        let w = Work { info: &info, studio: &studio, parts: vec![part(&p), part(&p)] };
        let c = csv(&w);
        assert!(c.contains("Pittura;Superficie netta;150,88;m²;10,00;1508,80") && c.contains("Totale;;;;;3508,80"), "{c}");
        // Il secondo disegno parte 2 m dopo il primo, largo 10 m.
        assert!(dxf(&w).contains("10\n22.0000\n20\n8.0000\n"));
        assert_eq!((money(1234567.8), money(-999.0), money(0.0)), ("1.234.567,80".into(), "-999,00".into(), "0,00".into()));
    }

    #[test]
    fn scala_e_quote() {
        assert_eq!(fit(12.0, 9.0), Some((100.0, false)));
        assert_eq!(fit(20.0, 9.0), Some((100.0, true)));
        assert_eq!(fit(6.0, 7.0), Some((50.0, false)));
        assert_eq!(fit(900.0, 9.0), None);
        let m = marks(vec![0.0, 5.0, 1.02, 1.0, 0.98, 5.0]);
        assert!(m.len() == 3 && (m[1] - 1.0).abs() < 1e-9);
    }

    /// La foto di esempio nasce da una facciata con misure note: devono tornare.
    #[test]
    fn esempio_con_misure_vere() {
        let (mut info, mut l) = project::load(include_bytes!("../assets/esempio.boxmisura")).unwrap();
        let (mut p, photo) = l.remove(0);
        assert_eq!(photo.focal35, p.focal35);
        let pl = p.solve().unwrap();
        for (name, w, h) in [("Facciata 1", 12.0, 9.0), ("Finestra 5", 1.2, 1.5), ("Portone", 1.6, 2.6), ("Porta 1", 0.9, 2.2), ("Balcone 1", 3.2, 1.0)] {
            let m = p.measure(&pl, p.items.iter().find(|i| i.name == name).unwrap()).unwrap();
            assert!((m.width - w).abs() < 0.005 && (m.height - h).abs() < 0.005, "{name}: {} x {}", m.width, m.height);
        }
        p.reveal = 0.25;
        let mut q = p.clone();
        q.name = "Prospetto sul cortile".into();
        (info.client, info.address) = ("Condominio Girasole".into(), "via Roma 1, Foggia".into());
        info.costs = vec![Cost { name: "Intonaco".into(), basis: Basis::NetReveals, price: 28.0 }, Cost { name: "Ponteggio".into(), basis: Basis::Gross, price: 14.5 }];
        let studio = Studio { name: "Studio tecnico di prova".into(), lines: "via Milano 2, Foggia\ninfo@esempio.it".into(), logo: Some("assets/boxmisura.png".into()) };
        let w = Work { info: &info, studio: &studio, parts: vec![Part { p: &p, plane: p.solve().unwrap(), photo: &photo }, Part { p: &q, plane: q.solve().unwrap(), photo: &photo }] };
        let doc = pdf(&w).unwrap();
        assert!(doc.starts_with(b"%PDF") && doc.len() > 50_000);
        // BOXMISURA_PROVE=cartella salva i file per guardarli.
        if let Some(d) = std::env::var_os("BOXMISURA_PROVE").map(std::path::PathBuf::from) {
            std::fs::write(d.join("esempio.pdf"), doc).unwrap();
            std::fs::write(d.join("esempio.dxf"), dxf(&w)).unwrap();
            std::fs::write(d.join("esempio.csv"), csv(&w)).unwrap();
            rectify::render(&photo.rgb, &p, &pl, rectify::items_extent(&p, &pl).unwrap(), 6000).img.save(d.join("esempio.png")).unwrap();
        }
    }
}
