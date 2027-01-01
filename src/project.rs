//! Il progetto: uno o più prospetti, ciascuno con foto, piano, misure note ed elementi, più i dati
//! comuni (committente, computo). Il file `.boxmisura` è uno zip con `project.json` e le foto
//! originali, uguale su computer e su Android.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use image::{DynamicImage, ImageDecoder, RgbImage};
use serde::{Deserialize, Serialize};

use crate::geom::{self, P, Plane, Reference};
use crate::i18n::tr;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Facade,
    Window,
    Door,
    Opening,
    Balcony,
    Detail,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Facade, Kind::Window, Kind::Door, Kind::Opening, Kind::Balcony, Kind::Detail];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Facade => tr("Facciata", "Facade"),
            Kind::Window => tr("Finestra", "Window"),
            Kind::Door => tr("Porta", "Door"),
            Kind::Opening => tr("Altra apertura", "Other opening"),
            Kind::Balcony => tr("Balcone", "Balcony"),
            Kind::Detail => tr("Altro elemento", "Other element"),
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Kind::Facade => tr("Facciate", "Facades"),
            Kind::Window => tr("Finestre", "Windows"),
            Kind::Door => tr("Porte", "Doors"),
            Kind::Opening => tr("Altre aperture", "Other openings"),
            Kind::Balcony => tr("Balconi", "Balconies"),
            Kind::Detail => tr("Altri elementi", "Other elements"),
        }
    }
    /// Colore con cui è disegnato l'elemento.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Kind::Facade => [0xff, 0x8a, 0x1f],
            Kind::Window => [0x5a, 0x9c, 0xff],
            Kind::Door => [0x3f, 0xc1, 0x5e],
            Kind::Opening => [0x2f, 0xc4, 0xc4],
            Kind::Balcony => [0xc9, 0x7b, 0xff],
            Kind::Detail => [0xf5, 0xd0, 0x4a],
        }
    }
    /// Si toglie dalla superficie della facciata.
    pub fn is_opening(self) -> bool {
        matches!(self, Kind::Window | Kind::Door | Kind::Opening)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    Rect,
    Poly,
    Line,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub shape: ShapeKind,
    /// Vertici in pixel della foto originale.
    pub pts: Vec<P>,
    /// Sporgenza in metri dal piano della facciata (negativa se rientra).
    #[serde(default)]
    pub depth: f64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Ref {
    pub a: P,
    pub b: P,
    pub len: f64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Project {
    pub format: u32,
    pub name: String,
    pub photo: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub focal35: Option<f64>,
    /// Correzione della distorsione dell'obiettivo.
    #[serde(default)]
    pub lens: f64,
    /// Distanza di scatto in metri: serve per correggere sporgenze e rientranze.
    #[serde(default)]
    pub distance: f64,
    /// Le aperture più piccole di questa superficie non si detraggono (vuoto per pieno).
    #[serde(default)]
    pub min_opening: f64,
    /// Profondità delle spallette in metri: 0 = non si contano.
    #[serde(default)]
    pub reveal: f64,
    #[serde(default)]
    pub plane: Option<[P; 4]>,
    #[serde(default)]
    pub refs: Vec<Ref>,
    #[serde(default)]
    pub items: Vec<Item>,
}

/// A quale quantità si applica il prezzo di una voce del computo.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Net,
    NetReveals,
    Gross,
    Openings,
    Reveals,
    Edges,
    Count,
}

impl Basis {
    pub const ALL: [Basis; 7] = [Basis::Net, Basis::NetReveals, Basis::Gross, Basis::Openings, Basis::Reveals, Basis::Edges, Basis::Count];
    pub fn label(self) -> &'static str {
        match self {
            Basis::Net => tr("Superficie netta", "Net area"),
            Basis::NetReveals => tr("Netta + spallette", "Net + reveals"),
            Basis::Gross => tr("Superficie lorda", "Gross area"),
            Basis::Openings => tr("Area delle aperture", "Area of openings"),
            Basis::Reveals => tr("Spallette", "Reveals"),
            Basis::Edges => tr("Contorno delle aperture", "Outline of openings"),
            Basis::Count => tr("Numero di aperture", "Number of openings"),
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Basis::Edges => "m",
            Basis::Count => tr("n.", "no."),
            _ => "m²",
        }
    }
    pub fn of(self, t: &Totals) -> f64 {
        match self {
            Basis::Net => t.net,
            Basis::NetReveals => t.net + t.reveals,
            Basis::Gross => t.gross,
            Basis::Openings => t.openings,
            Basis::Reveals => t.reveals,
            Basis::Edges => t.edges,
            Basis::Count => t.count as f64,
        }
    }
}

/// Voce del computo: il prezzo è quello scritto da chi usa il programma.
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Cost {
    pub name: String,
    pub basis: Basis,
    pub price: f64,
}

/// Dati comuni a tutti i prospetti.
#[derive(Clone, PartialEq, Default, Serialize, Deserialize, Debug)]
pub struct Info {
    /// Nel file è il campo `name` del primo prospetto, come nelle versioni con un prospetto solo.
    #[serde(skip)]
    pub title: String,
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub costs: Vec<Cost>,
}

/// `project.json`: il primo prospetto resta al livello principale, così un progetto con un solo
/// prospetto si apre anche con le versioni precedenti.
#[derive(Serialize, Deserialize)]
struct File {
    #[serde(flatten)]
    first: Project,
    #[serde(default)]
    sheet: String,
    #[serde(flatten)]
    info: Info,
    #[serde(default)]
    more: Vec<Project>,
}

/// Misure di un elemento, in metri.
#[derive(Clone, Debug)]
pub struct Measure {
    pub width: f64,
    pub height: f64,
    pub area: f64,
    /// Perimetro, oppure lunghezza per le distanze.
    pub length: f64,
    pub pts: Vec<P>,
    pub crossed: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Totals {
    pub gross: f64,
    pub openings: f64,
    pub deducted: f64,
    pub net: f64,
    /// Spallette e architravi delle aperture detratte.
    pub reveals: f64,
    /// Contorno di tutte le aperture, in metri.
    pub edges: f64,
    pub count: usize,
    /// Aperture il cui centro non cade in nessuna facciata.
    pub outside: usize,
    pub by_kind: Vec<(Kind, usize, f64)>,
}

impl Totals {
    /// Aggiunge un altro prospetto.
    pub fn add(&mut self, o: &Totals) {
        self.gross += o.gross;
        self.openings += o.openings;
        self.deducted += o.deducted;
        self.net += o.net;
        self.reveals += o.reveals;
        self.edges += o.edges;
        self.count += o.count;
        self.outside += o.outside;
    }
}

/// Foto originale: i byte del file (salvati nel progetto) e i pixel già orientati.
pub struct Photo {
    pub bytes: Vec<u8>,
    pub name: String,
    pub rgb: RgbImage,
    pub focal35: Option<f64>,
}

pub fn decode(bytes: Vec<u8>) -> Result<Photo, String> {
    let bad = |e: image::ImageError| format!("{}: {e}", tr("Non riesco a leggere l'immagine", "Cannot read the image"));
    let reader = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let ext = reader.format().and_then(|f| f.extensions_str().first().copied()).unwrap_or("jpg");
    let mut dec = reader.into_decoder().map_err(bad)?;
    let orientation = dec.orientation().map_err(bad)?;
    let mut img = DynamicImage::from_decoder(dec).map_err(bad)?;
    img.apply_orientation(orientation);
    let focal35 = exif::Reader::new().read_from_container(&mut Cursor::new(&bytes)).ok().and_then(|e| {
        let f = e.get_field(exif::Tag::FocalLengthIn35mmFilm, exif::In::PRIMARY)?.value.get_uint(0)? as f64;
        (f > 0.0).then_some(f)
    });
    let rgb = img.into_rgb8();
    // TIFF e BMP nel progetto diventano PNG, che si apre anche su Android.
    if !["jpg", "png", "webp"].contains(&ext) {
        let mut png = Cursor::new(vec![]);
        rgb.write_to(&mut png, image::ImageFormat::Png).map_err(bad)?;
        return Ok(Photo { name: "photo.png".into(), rgb, bytes: png.into_inner(), focal35 });
    }
    Ok(Photo { name: format!("photo.{ext}"), rgb, bytes, focal35 })
}

impl Project {
    pub fn new(name: String, photo: &Photo) -> Self {
        Project {
            format: 1,
            name,
            photo: photo.name.clone(),
            width: photo.rgb.width(),
            height: photo.rgb.height(),
            focal35: photo.focal35,
            lens: 0.0,
            distance: 0.0,
            min_opening: 0.0,
            reveal: 0.0,
            plane: None,
            refs: vec![],
            items: vec![],
        }
    }

    pub fn solve(&self) -> Option<Plane> {
        let refs: Vec<Reference> = self.refs.iter().map(|r| Reference { a: r.a, b: r.b, len: r.len }).collect();
        Plane::new(self.width as f64, self.height as f64, self.lens, self.focal35, &self.plane?, &refs)
    }

    /// Correzione per ciò che sporge (appare più grande) o rientra (appare più piccolo).
    pub fn depth_factor(&self, depth: f64) -> f64 {
        if self.distance > 0.0 && depth < self.distance { (self.distance - depth) / self.distance } else { 1.0 }
    }

    pub fn measure(&self, plane: &Plane, it: &Item) -> Option<Measure> {
        if !plane.scaled {
            return None;
        }
        let raw: Vec<P> = it.pts.iter().map(|p| plane.to_metric(*p)).collect::<Option<_>>()?;
        let (c, f) = (geom::centroid(&raw), self.depth_factor(it.depth));
        let pts: Vec<P> = raw.iter().map(|p| [c[0] + (p[0] - c[0]) * f, c[1] + (p[1] - c[1]) * f]).collect();
        let span = |i: usize| pts.iter().map(|p| p[i]).fold(f64::MIN, f64::max) - pts.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
        let (width, height) = if it.shape == ShapeKind::Rect && pts.len() == 4 {
            ((geom::dist(pts[0], pts[1]) + geom::dist(pts[3], pts[2])) / 2.0, (geom::dist(pts[0], pts[3]) + geom::dist(pts[1], pts[2])) / 2.0)
        } else {
            (span(0), span(1))
        };
        let line = it.shape == ShapeKind::Line;
        Some(Measure {
            width,
            height,
            area: if line { 0.0 } else { geom::area(&pts) },
            length: if line { geom::dist(pts[0], pts[1]) } else { geom::perimeter(&pts) },
            crossed: !line && geom::self_intersects(&pts),
            pts,
        })
    }

    pub fn totals(&self, plane: &Plane) -> Totals {
        let mut t = Totals::default();
        let all: Vec<(&Item, Measure)> = self.items.iter().filter(|i| i.shape != ShapeKind::Line).filter_map(|i| Some((i, self.measure(plane, i)?))).collect();
        for k in Kind::ALL {
            let of: Vec<f64> = all.iter().filter(|(i, _)| i.kind == k).map(|(_, m)| m.area).collect();
            if !of.is_empty() {
                t.by_kind.push((k, of.len(), of.iter().sum()));
            }
        }
        for (it, m) in &all {
            if it.kind == Kind::Facade {
                t.gross += m.area;
            } else if it.kind.is_opening() {
                t.openings += m.area;
                t.edges += m.length;
                t.count += 1;
                if m.area >= self.min_opening {
                    t.deducted += m.area;
                    // Due spallette e l'architrave. Con il vuoto per pieno le aperture non detratte le compensano già.
                    t.reveals += (m.length - m.width).max(0.0) * self.reveal;
                }
                let c = geom::centroid(&m.pts);
                if !all.iter().any(|(f, fm)| f.kind == Kind::Facade && geom::contains(&fm.pts, c)) {
                    t.outside += 1;
                }
            }
        }
        t.net = (t.gross - t.deducted).max(0.0);
        t
    }

    /// Nome automatico: «Finestra 3».
    pub fn next_name(&self, kind: Kind, shape: ShapeKind) -> String {
        let base = if shape == ShapeKind::Line { tr("Distanza", "Distance") } else { kind.label() };
        (1..).map(|n| format!("{base} {n}")).find(|s| self.items.iter().all(|i| i.name != *s)).unwrap_or_default()
    }

    /// Copie dell'elemento su righe e colonne: `n` copie nella direzione indicata dal segno del passo (metri).
    /// Salta quelle che uscirebbero dalla foto o coprirebbero un elemento dello stesso tipo già presente.
    pub fn repeat(&self, plane: &Plane, index: usize, (nx, dx): (u32, f64), (ny, dy): (u32, f64)) -> Vec<Item> {
        let Some(it) = self.items.get(index) else { return vec![] };
        let metric = |i: &Item| i.pts.iter().map(|p| plane.to_metric(*p)).collect::<Option<Vec<P>>>();
        let Some(m) = metric(it) else { return vec![] };
        let bounds = |v: &[P]| v.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
        let mut taken: Vec<[f64; 4]> = self.items.iter().filter(|i| i.kind == it.kind && i.shape == it.shape).filter_map(metric).map(|v| bounds(&v)).collect();
        let (w, h) = (self.width as f64, self.height as f64);
        let mut out = vec![];
        for r in 0..=ny {
            for c in 0..=nx {
                if (r, c) == (0, 0) || (c > 0 && dx == 0.0) || (r > 0 && dy == 0.0) {
                    continue;
                }
                let moved: Vec<P> = m.iter().map(|p| [p[0] + dx * c as f64, p[1] + dy * r as f64]).collect();
                let b = bounds(&moved);
                let covers = |t: &[f64; 4]| {
                    let i = (b[2].min(t[2]) - b[0].max(t[0])).max(0.0) * (b[3].min(t[3]) - b[1].max(t[1])).max(0.0);
                    i > 0.3 * ((b[2] - b[0]) * (b[3] - b[1])).min((t[2] - t[0]) * (t[3] - t[1]))
                };
                if it.shape != ShapeKind::Line && taken.iter().any(covers) {
                    continue;
                }
                let Some(pts) = moved.iter().map(|p| plane.to_photo(*p)).collect::<Option<Vec<P>>>() else { continue };
                if pts.iter().any(|p| p[0] < 0.0 || p[1] < 0.0 || p[0] > w || p[1] > h) {
                    continue;
                }
                taken.push(b);
                out.push(Item { pts, ..it.clone() });
            }
        }
        out
    }

    /// Passo consigliato per le copie: la distanza dall'elemento uguale più vicino, in riga e in colonna.
    pub fn pitch(&self, plane: &Plane, index: usize) -> Option<(f64, f64)> {
        let it = self.items.get(index)?;
        let (m, c) = (self.measure(plane, it)?, self.center(plane, it)?);
        let (mut dx, mut dy) = (None::<f64>, None::<f64>);
        for (i, o) in self.items.iter().enumerate() {
            if i == index || o.kind != it.kind || o.shape != it.shape {
                continue;
            }
            let Some(q) = self.center(plane, o) else { continue };
            let (x, y) = ((q[0] - c[0]).abs(), (q[1] - c[1]).abs());
            if y < m.height * 0.5 && x > m.width * 0.8 {
                dx = Some(dx.map_or(x, |v| v.min(x)));
            }
            if x < m.width * 0.5 && y > m.height * 0.8 {
                dy = Some(dy.map_or(y, |v| v.min(y)));
            }
        }
        let cm = |v: f64| (v * 100.0).round() / 100.0;
        Some((cm(dx.unwrap_or((m.width * 2.0).max(0.2))), cm(dy.unwrap_or((m.height * 2.0).max(0.2)))))
    }

    fn center(&self, plane: &Plane, it: &Item) -> Option<P> {
        Some(geom::centroid(&it.pts.iter().map(|p| plane.to_metric(*p)).collect::<Option<Vec<P>>>()?))
    }
}

pub fn default_sheet(n: usize) -> String {
    format!("{} {n}", tr("Prospetto", "Elevation"))
}

pub fn save(info: &Info, sheets: &[(&Project, &[u8])], path: &Path) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let format = if sheets.len() > 1 { 2 } else { 1 };
    // Ogni foto ha un nome diverso dentro lo zip.
    let mut all: Vec<Project> = sheets
        .iter()
        .enumerate()
        .map(|(i, (p, _))| {
            let ext = p.photo.rsplit('.').next().unwrap_or("jpg");
            Project { format, photo: if i == 0 { format!("photo.{ext}") } else { format!("photo-{}.{ext}", i + 1) }, ..(*p).clone() }
        })
        .collect();
    let names: Vec<String> = all.iter().map(|p| p.photo.clone()).collect();
    if all.is_empty() {
        return Err("0".into());
    }
    let mut first = all.remove(0);
    let sheet = std::mem::replace(&mut first.name, info.title.clone());
    let file = File { first, sheet, info: info.clone(), more: all };
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("project.json", o).map_err(|e| err(&e))?;
    z.write_all(&serde_json::to_vec_pretty(&file).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
    for (n, (_, bytes)) in names.iter().zip(sheets) {
        z.start_file(n.as_str(), o.compression_method(zip::CompressionMethod::Stored)).map_err(|e| err(&e))?;
        z.write_all(bytes).map_err(|e| err(&e))?;
    }
    let data = z.finish().map_err(|e| err(&e))?.into_inner();
    // Prima un file temporaneo: se qualcosa va storto, il progetto precedente resta intatto.
    let tmp = path.with_extension("boxmisura-tmp");
    std::fs::write(&tmp, data).map_err(|e| err(&e))?;
    std::fs::rename(&tmp, path).map_err(|e| err(&e))
}

pub fn load(data: &[u8]) -> Result<(Info, Vec<(Project, Photo)>), String> {
    let bad = |e: &dyn std::fmt::Display| format!("{}: {e}", tr("Progetto non valido", "Invalid project"));
    let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| bad(&e))?;
    let mut json = String::new();
    z.by_name("project.json").map_err(|e| bad(&e))?.take(20 << 20).read_to_string(&mut json).map_err(|e| bad(&e))?;
    // La versione si legge per prima: un formato futuro può avere campi che qui non si capiscono.
    let format = serde_json::from_str::<serde_json::Value>(&json).map_err(|e| bad(&e))?["format"].as_u64().unwrap_or(0);
    if format > 2 {
        return Err(tr("Il progetto è stato creato con una versione più recente di BoxMisura.", "This project was created with a newer version of BoxMisura.").into());
    }
    let File { mut first, sheet, mut info, more } = serde_json::from_str(&json).map_err(|e| bad(&e))?;
    info.title = std::mem::replace(&mut first.name, if sheet.is_empty() { default_sheet(1) } else { sheet });
    let mut out = vec![];
    for mut p in std::iter::once(first).chain(more) {
        p.format = 1;
        p.items.retain(|i| match i.shape {
            ShapeKind::Rect => i.pts.len() == 4,
            ShapeKind::Poly => i.pts.len() >= 3,
            ShapeKind::Line => i.pts.len() == 2,
        });
        let mut bytes = vec![];
        z.by_name(&p.photo).map_err(|e| bad(&e))?.take(300 << 20).read_to_end(&mut bytes).map_err(|e| bad(&e))?;
        let photo = decode(bytes)?;
        if (p.width, p.height) != photo.rgb.dimensions() {
            return Err(bad(&tr("la foto non corrisponde", "the photo does not match")));
        }
        out.push((p, photo));
    }
    Ok((info, out))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::geom::tests::cam;

    pub fn rect(kind: Kind, name: &str, x: f64, y: f64, w: f64, h: f64, z: f64) -> Item {
        let c = cam();
        Item { kind, name: name.into(), shape: ShapeKind::Rect, pts: [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].iter().map(|p| c.shot(*p, z)).collect(), depth: 0.0 }
    }

    pub fn sample() -> Project {
        let c = cam();
        let q = [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]].map(|p| c.shot(p, 0.0));
        Project {
            format: 1, name: "Prova è".into(), photo: "photo.png".into(), width: 4000, height: 3000, focal35: None, lens: 0.0, distance: 0.0, min_opening: 0.0, reveal: 0.0,
            plane: Some(q),
            refs: vec![Ref { a: q[0], b: q[1], len: 10.0 }, Ref { a: q[1], b: q[2], len: 8.0 }],
            items: vec![
                rect(Kind::Facade, "Facciata 1", 0.0, 0.0, 10.0, 8.0, 0.0),
                rect(Kind::Window, "Finestra 1", 1.0, 1.0, 1.2, 1.5, 0.0),
                rect(Kind::Window, "Finestra 2", 4.0, 1.0, 0.6, 0.6, 0.0),
                rect(Kind::Door, "Porta 1", 6.0, 5.6, 1.0, 2.4, 0.0),
            ],
        }
    }

    #[test]
    fn superfici() {
        let mut p = sample();
        let pl = p.solve().unwrap();
        let t = p.totals(&pl);
        assert!((t.gross - 80.0).abs() < 1e-6 && (t.net - (80.0 - 1.8 - 0.36 - 2.4)).abs() < 1e-6 && t.outside == 0);
        p.min_opening = 1.0;
        assert!((p.totals(&pl).net - (80.0 - 1.8 - 2.4)).abs() < 1e-6);
        // Spallette di 20 cm: finestra 1,2 + 2×1,5 e porta 1 + 2×2,4. La finestra piccola non è detratta.
        p.reveal = 0.2;
        let t = p.totals(&pl);
        assert!((t.reveals - 0.2 * (4.2 + 5.8)).abs() < 1e-6 && t.count == 3 && (t.edges - (5.4 + 2.4 + 6.8)).abs() < 1e-6);
        assert!((Basis::NetReveals.of(&t) - t.net - 2.0).abs() < 1e-6);
    }

    #[test]
    fn copie_in_fila() {
        let p = sample();
        let pl = p.solve().unwrap();
        // La finestra 1 (x da 1 a 2,2) si ripete ogni 3 m: a 4 m c'è già la 2, più piccola; oltre resta in foto.
        assert_eq!(p.pitch(&pl, 1).map(|v| v.0), Some(2.7));
        let c = p.repeat(&pl, 1, (2, 3.0), (1, 2.5));
        assert_eq!(c.len(), 4);
        let m = p.measure(&pl, &c[1]).unwrap();
        assert!((m.width - 1.2).abs() < 1e-6 && (m.height - 1.5).abs() < 1e-6 && (m.pts[0][1] - m.pts[1][1]).abs() < 1e-6);
        assert!(p.repeat(&pl, 1, (60, 3.0), (0, 1.0)).len() < 60 && p.repeat(&pl, 9, (1, 1.0), (1, 1.0)).is_empty());
    }

    #[test]
    fn elemento_sporgente() {
        let mut p = sample();
        // La fotocamera è a 16 m dal piano; il balcone sporge di 1 m verso chi fotografa.
        let mut b = rect(Kind::Balcony, "Balcone", 3.0, 3.0, 3.0, 1.0, -1.0);
        let pl = p.solve().unwrap();
        assert!((p.measure(&pl, &b).unwrap().width - 3.2).abs() < 1e-6);
        p.distance = 16.0;
        b.depth = 1.0;
        let m = p.measure(&pl, &b).unwrap();
        assert!((m.width - 3.0).abs() < 1e-6 && (m.area - 3.0).abs() < 1e-6);
    }

    #[test]
    fn salva_e_riapre() {
        let img = RgbImage::from_pixel(40, 30, image::Rgb([9, 8, 7]));
        let mut png = Cursor::new(vec![]);
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let photo = decode(png.into_inner()).unwrap();
        let mut p = sample();
        (p.width, p.height, p.photo) = (40, 30, photo.name.clone());
        let f = std::env::temp_dir().join(format!("prova-{}.boxmisura", std::process::id()));
        let info = Info { title: "Casa è".into(), client: "Rossi".into(), address: "Foggia".into(), costs: vec![Cost { name: "Pittura".into(), basis: Basis::NetReveals, price: 12.5 }] };
        save(&info, &[(&p, &photo.bytes)], &f).unwrap();
        let one = std::fs::read(&f).unwrap();
        let (i, l) = load(&one).unwrap();
        assert!(i == info && l.len() == 1 && l[0].0 == p && l[0].1.rgb == photo.rgb);
        let mut q = p.clone();
        (q.name, q.reveal, q.photo) = ("Retro".into(), 0.25, "photo-2.png".into());
        save(&info, &[(&p, &photo.bytes), (&q, &photo.bytes)], &f).unwrap();
        let (i, l) = load(&std::fs::read(&f).unwrap()).unwrap();
        std::fs::remove_file(&f).ok();
        assert!(i == info && l.len() == 2 && l[0].0 == p && l[1].0 == q);
        assert!(load(b"non uno zip").is_err());
        let mut tif = Cursor::new(vec![]);
        img.write_to(&mut tif, image::ImageFormat::Tiff).unwrap();
        let t = decode(tif.into_inner()).unwrap();
        assert!(t.name == "photo.png" && t.rgb == photo.rgb && t.bytes.starts_with(b"\x89PNG"));
    }
}
