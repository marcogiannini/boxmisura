//! Il progetto: foto, piano, misure note ed elementi. Il file `.boxmisura` è uno zip con
//! `project.json` e la foto originale, uguale su computer e su Android.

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
    #[serde(default)]
    pub plane: Option<[P; 4]>,
    #[serde(default)]
    pub refs: Vec<Ref>,
    #[serde(default)]
    pub items: Vec<Item>,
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
    /// Aperture il cui centro non cade in nessuna facciata.
    pub outside: usize,
    pub by_kind: Vec<(Kind, usize, f64)>,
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
                if m.area >= self.min_opening {
                    t.deducted += m.area;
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

    pub fn save(&self, photo: &[u8], path: &Path) -> Result<(), String> {
        let err = |e: &dyn std::fmt::Display| e.to_string();
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("project.json", o).map_err(|e| err(&e))?;
        z.write_all(&serde_json::to_vec_pretty(self).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
        z.start_file(self.photo.as_str(), o.compression_method(zip::CompressionMethod::Stored)).map_err(|e| err(&e))?;
        z.write_all(photo).map_err(|e| err(&e))?;
        let data = z.finish().map_err(|e| err(&e))?.into_inner();
        // Prima un file temporaneo: se qualcosa va storto, il progetto precedente resta intatto.
        let tmp = path.with_extension("boxmisura-tmp");
        std::fs::write(&tmp, data).map_err(|e| err(&e))?;
        std::fs::rename(&tmp, path).map_err(|e| err(&e))
    }

    pub fn load(data: &[u8]) -> Result<(Project, Photo), String> {
        let bad = |e: &dyn std::fmt::Display| format!("{}: {e}", tr("Progetto non valido", "Invalid project"));
        let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| bad(&e))?;
        let mut json = String::new();
        z.by_name("project.json").map_err(|e| bad(&e))?.take(20 << 20).read_to_string(&mut json).map_err(|e| bad(&e))?;
        let mut p: Project = serde_json::from_str(&json).map_err(|e| bad(&e))?;
        if p.format > 1 {
            return Err(tr("Il progetto è stato creato con una versione più recente di BoxMisura.", "This project was created with a newer version of BoxMisura.").into());
        }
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
        Ok((p, photo))
    }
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
            format: 1, name: "Prova è".into(), photo: "photo.png".into(), width: 4000, height: 3000, focal35: None, lens: 0.0, distance: 0.0, min_opening: 0.0,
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
        p.save(&photo.bytes, &f).unwrap();
        let (q, ph) = Project::load(&std::fs::read(&f).unwrap()).unwrap();
        std::fs::remove_file(&f).ok();
        assert_eq!(p, q);
        assert_eq!(ph.rgb, photo.rgb);
        assert!(Project::load(b"non uno zip").is_err());
        let mut tif = Cursor::new(vec![]);
        img.write_to(&mut tif, image::ImageFormat::Tiff).unwrap();
        let t = decode(tif.into_inner()).unwrap();
        assert!(t.name == "photo.png" && t.rgb == photo.rgb && t.bytes.starts_with(b"\x89PNG"));
    }
}
