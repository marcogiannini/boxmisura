//! Esportazione: DXF (in metri), CSV, PDF e fotopiano PNG.

use std::fmt::Write as _;

use image::codecs::jpeg::JpegEncoder;

use crate::geom::{self, P, Plane};
use crate::i18n::{english, num, tr};
use crate::project::{Item, Kind, Measure, Photo, Project, ShapeKind};
use crate::rectify;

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

/// DXF R12, unità metri, un layer per tipo di elemento.
pub fn dxf(p: &Project, plane: &Plane) -> String {
    let all = measured(p, plane);
    let x0 = all.iter().flat_map(|(_, m)| &m.pts).map(|p| p[0]).fold(f64::MAX, f64::min);
    let y0 = all.iter().flat_map(|(_, m)| &m.pts).map(|p| p[1]).fold(f64::MIN, f64::max);
    let tx = |q: &P| (q[0] - x0, y0 - q[1]);
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLTYPE\n70\n1\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n0\nENDTAB\n");
    let _ = write!(s, "0\nTABLE\n2\nLAYER\n70\n{}\n", LAYERS.len());
    for (n, c) in LAYERS {
        let _ = write!(s, "0\nLAYER\n2\n{n}\n70\n0\n62\n{c}\n6\nCONTINUOUS\n");
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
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
    v
}

/// CSV che Excel e LibreOffice aprono con un doppio clic (separatore e decimali della lingua).
pub fn csv(p: &Project, plane: &Plane) -> String {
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
    line(&headers().map(String::from));
    for (it, m) in measured(p, plane) {
        line(&row(it, &m));
    }
    line(&[]);
    for (k, v) in summary(p, plane) {
        line(&[k, String::new(), String::new(), String::new(), num(v, 2)]);
    }
    out
}

/// PDF A4 con fotopiano, elementi disegnati sopra e tabella delle misure.
pub fn pdf(p: &Project, plane: &Plane, photo: &Photo) -> Result<Vec<u8>, String> {
    const W: f64 = 595.0;
    const H: f64 = 842.0;
    const M: f64 = 40.0;
    let ext = rectify::items_extent(p, plane).ok_or("fotopiano")?;
    let r = rectify::render(&photo.rgb, p, plane, ext, 2200);
    // Le zone fuori dalla foto diventano bianche.
    let mut rgb = image::RgbImage::from_pixel(r.img.width(), r.img.height(), image::Rgb([255; 3]));
    for (o, i) in rgb.pixels_mut().zip(r.img.pixels()) {
        if i[3] > 0 {
            o.0 = [i[0], i[1], i[2]];
        }
    }
    let mut jpg = vec![];
    JpegEncoder::new_with_quality(&mut jpg, 85).encode_image(&rgb).map_err(|e| e.to_string())?;

    let (iw, ih) = (rgb.width() as f64, rgb.height() as f64);
    let s = ((W - 2.0 * M) / iw).min(400.0 / ih);
    let (dw, dh) = (iw * s, ih * s);
    let (ix, iy) = ((W - dw) / 2.0, H - 96.0 - dh);

    let mut pages: Vec<Vec<u8>> = vec![];
    let mut c = Canvas::default();
    c.text(M, H - 52.0, 18.0, true, &p.name, [0.1; 3]);
    c.text(M, H - 72.0, 9.5, false, tr("Rilievo fotografico della facciata - misure in metri", "Photographic facade survey - measurements in metres"), [0.4; 3]);
    c.raw(&format!("q {dw:.2} 0 0 {dh:.2} {ix:.2} {iy:.2} cm /Im0 Do Q\n"));
    let to = |q: &P| (ix + (q[0] - r.origin[0]) / r.mpp * s, iy + dh - (q[1] - r.origin[1]) / r.mpp * s);
    let all = measured(p, plane);
    for (it, _) in &all {
        let col = it.kind.rgb().map(|v| v as f64 / 255.0);
        let pts: Vec<(f64, f64)> = it.pts.iter().filter_map(|q| plane.to_metric(*q)).map(|q| to(&q)).collect();
        c.path(&pts, it.shape != ShapeKind::Line, col, if it.kind == Kind::Facade { 1.8 } else { 1.2 });
    }
    // Le etichette per ultime, così nessuna linea le copre.
    for (n, (it, _)) in all.iter().enumerate() {
        let pts: Vec<P> = it.pts.iter().filter_map(|q| plane.to_metric(*q)).collect();
        let (x, y) = if it.kind == Kind::Facade && it.shape != ShapeKind::Line { let (x, y) = to(&pts[0]); (x + 9.0, y - 8.0) } else { to(&geom::centroid(&pts)) };
        c.tag(x, y, &(n + 1).to_string(), it.kind.rgb().map(|v| v as f64 / 255.0));
    }

    let mut y = iy - 26.0;
    for (k, v) in summary(p, plane) {
        let bold = k == tr("Superficie netta", "Net area");
        c.text(M, y, 11.0, bold, &k, [0.1; 3]);
        c.right(M + 260.0, y, 11.0, bold, &format!("{} m²", num(v, 2)), [0.1; 3]);
        y -= 16.0;
    }
    y -= 10.0;
    let cols = [M + 18.0, M + 150.0, M + 300.0, M + 355.0, M + 415.0, M + 465.0, W - M];
    let head = |c: &mut Canvas, y: f64| {
        c.text(M, y, 8.5, true, "N.", [0.4; 3]);
        c.text(cols[0], y, 8.5, true, headers()[0], [0.4; 3]);
        c.text(cols[1], y, 8.5, true, headers()[1], [0.4; 3]);
        for (i, h) in [tr("Largh.", "Width"), tr("Altezza", "Height"), tr("Sup. m²", "Area m²"), tr("Perim.", "Perim."), tr("Sporg.", "Proj.")].iter().enumerate() {
            c.right(cols[i + 2], y, 8.5, true, h, [0.4; 3]);
        }
        c.path(&[(M, y - 5.0), (W - M, y - 5.0)], false, [0.75; 3], 0.6);
    };
    let foot = |c: &mut Canvas, n: usize| {
        c.text(M, 26.0, 8.0, false, tr("Misure ricavate da una foto: verificare sul posto quando serve precisione. BoxMisura - marcosbox.com", "Measured from a photo: check on site when accuracy matters. BoxMisura - marcosbox.com"), [0.5; 3]);
        c.right(W - M, 26.0, 8.0, false, &n.to_string(), [0.5; 3]);
    };
    if y < 90.0 {
        foot(&mut c, pages.len() + 1);
        pages.push(std::mem::take(&mut c).0);
        y = H - 52.0;
    }
    head(&mut c, y);
    y -= 19.0;
    for (n, (it, m)) in all.iter().enumerate() {
        if y < 50.0 {
            foot(&mut c, pages.len() + 1);
            pages.push(std::mem::take(&mut c).0);
            y = H - 52.0;
            head(&mut c, y);
            y -= 19.0;
        }
        let r = row(it, m);
        c.text(M, y, 9.5, false, &(n + 1).to_string(), [0.1; 3]);
        c.text(cols[0], y, 9.5, false, &clip(&r[0], 24), [0.1; 3]);
        c.text(cols[1], y, 9.5, false, &r[1], [0.1; 3]);
        for i in 2..7 {
            c.right(cols[i], y, 9.5, false, &r[i], [0.1; 3]);
        }
        y -= 15.0;
    }
    foot(&mut c, pages.len() + 1);
    pages.push(c.0);
    Ok(build_pdf(&pages, &jpg, rgb.width(), rgb.height(), W, H))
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

fn build_pdf(pages: &[Vec<u8>], jpg: &[u8], iw: u32, ih: u32, w: f64, h: f64) -> Vec<u8> {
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
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 6 + i * 2)).collect();
    obj("<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    obj(format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")), None);
    for f in ["Helvetica", "Helvetica-Bold"] {
        obj(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>"), None);
    }
    obj(format!("<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", jpg.len()), Some(jpg));
    for (i, p) in pages.iter().enumerate() {
        obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> /XObject << /Im0 5 0 R >> >> /Contents {} 0 R >>", 7 + i * 2), None);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::sample;

    #[test]
    fn dxf_e_csv() {
        let mut p = sample();
        p.items[1].name = "=1+1; prova".into();
        let pl = p.solve().unwrap();
        let d = dxf(&p, &pl);
        assert!(d.is_ascii() && d.ends_with("EOF\n") && d.matches("\nPOLYLINE\n").count() == 4);
        assert!(d.contains("10\n10.0000\n20\n8.0000\n"));
        let c = csv(&p, &pl);
        assert!(c.contains("\"'=1+1; prova\";Finestra;1,20;1,50;1,80;5,40"), "{c}");
        assert!(c.contains("Superficie netta;;;;75,44"), "{c}");
    }

    /// La foto di esempio nasce da una facciata con misure note: devono tornare.
    #[test]
    fn esempio_con_misure_vere() {
        let (p, photo) = Project::load(include_bytes!("../assets/esempio.boxmisura")).unwrap();
        assert_eq!(photo.focal35, p.focal35);
        let pl = p.solve().unwrap();
        for (name, w, h) in [("Facciata 1", 12.0, 9.0), ("Finestra 5", 1.2, 1.5), ("Portone", 1.6, 2.6), ("Porta 1", 0.9, 2.2), ("Balcone 1", 3.2, 1.0)] {
            let m = p.measure(&pl, p.items.iter().find(|i| i.name == name).unwrap()).unwrap();
            assert!((m.width - w).abs() < 0.005 && (m.height - h).abs() < 0.005, "{name}: {} x {}", m.width, m.height);
        }
        let doc = pdf(&p, &pl, &photo).unwrap();
        assert!(doc.starts_with(b"%PDF") && doc.len() > 50_000);
        // BOXMISURA_PROVE=cartella salva i file per guardarli.
        if let Some(d) = std::env::var_os("BOXMISURA_PROVE").map(std::path::PathBuf::from) {
            std::fs::write(d.join("esempio.pdf"), doc).unwrap();
            std::fs::write(d.join("esempio.dxf"), dxf(&p, &pl)).unwrap();
            std::fs::write(d.join("esempio.csv"), csv(&p, &pl)).unwrap();
            rectify::render(&photo.rgb, &p, &pl, rectify::items_extent(&p, &pl).unwrap(), 6000).img.save(d.join("esempio.png")).unwrap();
        }
    }
}
