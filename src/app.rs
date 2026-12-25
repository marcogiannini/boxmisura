//! Interfaccia grafica: passi a sinistra, foto al centro, comandi del passo a destra.

mod canvas;
mod panels;

use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{Color32, CornerRadius, Margin, RichText, Stroke, TextureHandle, Vec2};

use crate::config::Config;
use crate::geom::{P, Plane};
use crate::i18n::{self, tr};
use crate::project::{self, Kind, Photo, Project, ShapeKind};
use crate::rectify::{self, Rectified};
use crate::style::{self, card, pal, primary_button, weak};

static ICON: &[u8] = include_bytes!("../assets/boxmisura.png");
static LOGO_DARK: &[u8] = include_bytes!("../assets/logo-on-dark.png");
static LOGO_LIGHT: &[u8] = include_bytes!("../assets/logo-on-light.png");
static EXAMPLE: &[u8] = include_bytes!("../assets/esempio.boxmisura");
const IMAGES: &[&str] = &["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp"];

type Tex = Option<(TextureHandle, Vec2)>;

fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Tex {
    let i = eframe::icon_data::from_png_bytes(bytes).ok()?;
    let img = egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    Some((ctx.load_texture(name, img, egui::TextureOptions::LINEAR), Vec2::new(i.width as f32, i.height as f32)))
}

fn show_image(ui: &mut egui::Ui, tex: &Tex, width: f32) -> Option<egui::Response> {
    let (t, s) = tex.as_ref()?;
    Some(ui.add(egui::Image::new((t.id(), Vec2::new(width, width * s.y / s.x)))))
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).creation_flags(0x0800_0000).spawn();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd)]
enum Step {
    Photo,
    Plane,
    Scale,
    Items,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Reference,
    Draw(ShapeKind),
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Pan,
    Corner(usize),
    RefEnd(usize, bool),
    Vertex(usize, usize),
    Move(usize),
}

/// Inquadratura: punto al centro e punti dello schermo per unità (pixel della foto o metri).
#[derive(Clone, Copy)]
struct View {
    center: P,
    zoom: f64,
    fit: bool,
}
const FIT: View = View { center: [0.0; 2], zoom: 1.0, fit: true };

/// Ciò che determina il fotopiano: se cambia, va ricalcolato.
type FlatKey = (Option<[P; 4]>, f64, Vec<project::Ref>);

struct Flat {
    key: FlatKey,
    tex: TextureHandle,
    r: Rectified,
}

struct Doc {
    p: Project,
    photo: Photo,
    path: Option<PathBuf>,
    /// Ultima versione salvata su disco.
    saved: Option<Project>,
    last: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    tex: TextureHandle,
    flat: Option<Flat>,
}

impl Doc {
    fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.p)
    }
}

enum Pending {
    Close,
    Open(PathBuf),
    Example,
}

pub struct App {
    config: Config,
    icon: Tex,
    logos: [Tex; 2],
    doc: Option<Doc>,
    step: Step,
    tool: Tool,
    kind: Kind,
    draft: Vec<P>,
    selected: Option<usize>,
    drag: Option<Drag>,
    /// Scarto tra il puntatore e il punto afferrato.
    grab: Vec2,
    flat_view: bool,
    views: [View; 2],
    status: Option<(bool, String, Instant)>,
    pending: Option<Pending>,
    focus_ref: Option<usize>,
    closing: bool,
    title: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config, open: Option<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        style::install(ctx);
        let mut a = App {
            icon: texture(ctx, "icona", ICON),
            logos: [texture(ctx, "logo-scuro", LOGO_DARK), texture(ctx, "logo-chiaro", LOGO_LIGHT)],
            config,
            doc: None,
            step: Step::Photo,
            tool: Tool::Select,
            kind: Kind::Facade,
            draft: vec![],
            selected: None,
            drag: None,
            grab: Vec2::ZERO,
            flat_view: false,
            views: [FIT; 2],
            status: None,
            pending: None,
            focus_ref: None,
            closing: false,
            title: String::new(),
        };
        a.apply_theme(ctx);
        if let Some(p) = open {
            a.open(ctx, &p);
        }
        a
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.config.light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
    }

    fn notify(&mut self, ok: bool, msg: impl Into<String>) {
        self.status = Some((ok, msg.into(), Instant::now()));
    }

    fn result(&mut self, r: Result<String, String>) {
        match r {
            Ok(m) => self.notify(true, m),
            Err(m) => self.notify(false, m),
        }
    }

    fn plane(&self) -> Option<Plane> {
        self.doc.as_ref()?.p.solve()
    }

    fn enabled(&self, s: Step) -> bool {
        let plane = self.plane();
        match s {
            Step::Photo => true,
            Step::Plane => self.doc.is_some(),
            Step::Scale => plane.is_some(),
            Step::Items => plane.is_some_and(|p| p.scaled),
            Step::Results => plane.is_some_and(|p| p.scaled) && self.doc.as_ref().is_some_and(|d| !d.p.items.is_empty()),
        }
    }

    fn go(&mut self, s: Step) {
        self.step = s;
        self.draft.clear();
        self.drag = None;
        self.tool = Tool::Select;
        if s < Step::Items {
            self.selected = None;
        }
        if s <= Step::Scale {
            self.flat_view = false;
        }
        if s == Step::Scale && self.doc.as_ref().is_some_and(|d| d.p.refs.is_empty()) {
            self.tool = Tool::Reference;
        }
        if s == Step::Items && let Some(d) = &self.doc && d.p.items.is_empty() {
            self.kind = Kind::Facade;
            self.tool = Tool::Draw(ShapeKind::Rect);
        }
    }

    fn set_doc(&mut self, ctx: &egui::Context, p: Project, photo: Photo, path: Option<PathBuf>, saved: bool) {
        let max = ctx.input(|i| i.max_texture_side).min(8192) as u32;
        let (w, h) = photo.rgb.dimensions();
        let small = (w.max(h) > max).then(|| {
            let s = max as f64 / w.max(h) as f64;
            image::imageops::resize(&photo.rgb, (w as f64 * s) as u32, (h as f64 * s) as u32, image::imageops::FilterType::Triangle)
        });
        let t = small.as_ref().unwrap_or(&photo.rgb);
        let img = egui::ColorImage::from_rgb([t.width() as usize, t.height() as usize], t.as_raw());
        let tex = ctx.load_texture("foto", img, egui::TextureOptions::LINEAR);
        self.doc = Some(Doc { last: p.clone(), saved: saved.then(|| p.clone()), p, photo, path, undo: vec![], redo: vec![], tex, flat: None });
        self.views = [FIT; 2];
        self.flat_view = false;
        self.selected = None;
        self.kind = Kind::Facade;
    }

    fn open(&mut self, ctx: &egui::Context, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return self.notify(false, e.to_string()),
        };
        // Lo zip inizia con «PK»: è un progetto, altrimenti è una foto.
        if bytes.starts_with(b"PK") {
            match Project::load(&bytes) {
                Ok((p, photo)) => {
                    self.set_doc(ctx, p, photo, Some(path.into()), true);
                    self.resume();
                }
                Err(e) => self.notify(false, e),
            }
        } else {
            match project::decode(bytes) {
                Ok(photo) => {
                    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.set_doc(ctx, Project::new(name, &photo), photo, None, false);
                    self.go(Step::Plane);
                }
                Err(e) => self.notify(false, e),
            }
        }
    }

    /// Riparte dal primo passo ancora da fare.
    fn resume(&mut self) {
        let s = [Step::Items, Step::Scale, Step::Plane].into_iter().find(|s| self.enabled(*s)).unwrap_or(Step::Photo);
        self.go(s);
    }

    fn example(&mut self, ctx: &egui::Context) {
        match Project::load(EXAMPLE) {
            Ok((p, photo)) => {
                self.set_doc(ctx, p, photo, None, true);
                self.resume();
            }
            Err(e) => self.notify(false, e),
        }
    }

    /// Apre qualcos'altro, chiedendo prima se ci sono modifiche non salvate.
    fn request(&mut self, ctx: &egui::Context, what: Pending) {
        if self.doc.as_ref().is_some_and(|d| d.dirty()) {
            self.pending = Some(what);
        } else {
            self.perform(ctx, what);
        }
    }

    fn perform(&mut self, ctx: &egui::Context, what: Pending) {
        match what {
            Pending::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::Open(p) => self.open(ctx, &p),
            Pending::Example => self.example(ctx),
        }
    }

    fn choose_file(&mut self, ctx: &egui::Context) {
        let mut all = IMAGES.to_vec();
        all.push("boxmisura");
        let f = rfd::FileDialog::new()
            .set_title(tr("Scegli una foto o un progetto", "Choose a photo or a project"))
            .add_filter(tr("Foto e progetti BoxMisura", "Photos and BoxMisura projects"), &all)
            .pick_file();
        if let Some(f) = f {
            self.request(ctx, Pending::Open(f));
        }
    }

    /// Restituisce `true` se il progetto è stato salvato.
    fn save(&mut self, ask: bool) -> bool {
        let Some(d) = &mut self.doc else { return false };
        let path = match &d.path {
            Some(p) if !ask => Some(p.clone()),
            _ => save_dialog(&d.p.name, "boxmisura", tr("Progetto BoxMisura", "BoxMisura project")),
        };
        let Some(path) = path else { return false };
        let r = d.p.save(&d.photo.bytes, &path);
        if r.is_ok() {
            d.saved = Some(d.p.clone());
            d.path = Some(path.clone());
        }
        let ok = r.is_ok();
        self.result(r.map(|_| format!("{} {}", tr("Salvato:", "Saved:"), path.display())));
        ok
    }

    fn undo(&mut self, back: bool) {
        let Some(d) = &mut self.doc else { return };
        let (from, to) = if back { (&mut d.undo, &mut d.redo) } else { (&mut d.redo, &mut d.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut d.p, p));
            d.last = d.p.clone();
            self.selected = None;
            self.draft.clear();
            if !self.enabled(self.step) {
                self.resume();
            }
        }
    }

    /// Registra una modifica per «Annulla» quando il gesto è finito.
    fn track_undo(&mut self, ctx: &egui::Context) {
        if self.drag.is_some() || ctx.input(|i| i.pointer.any_down()) || ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if let Some(d) = &mut self.doc && d.p != d.last {
            d.undo.push(std::mem::replace(&mut d.last, d.p.clone()));
            d.redo.clear();
            if d.undo.len() > 200 {
                d.undo.remove(0);
            }
        }
    }

    /// Calcola il fotopiano se serve.
    fn update_flat(&mut self, ctx: &egui::Context) {
        // Durante un trascinamento o mentre si scrive un numero si aspetta: è un calcolo pesante.
        if self.drag.is_some() || (ctx.memory(|m| m.focused().is_some()) && self.doc.as_ref().is_some_and(|d| d.flat.is_some())) {
            return;
        }
        let Some(plane) = self.plane() else { return };
        let Some(d) = &mut self.doc else { return };
        let key: FlatKey = (d.p.plane, d.p.lens, d.p.refs.clone());
        if d.flat.as_ref().is_some_and(|f| f.key == key) {
            return;
        }
        let Some(ext) = rectify::extent(&d.p, &plane) else { return };
        let side = ctx.input(|i| i.max_texture_side).min(3000) as u32;
        let r = rectify::render(&d.photo.rgb, &d.p, &plane, ext, side);
        let img = egui::ColorImage::from_rgba_unmultiplied([r.img.width() as usize, r.img.height() as usize], r.img.as_raw());
        d.flat = Some(Flat { key, tex: ctx.load_texture("fotopiano", img, egui::TextureOptions::LINEAR), r });
        self.views[1] = FIT;
    }

    fn delete_selected(&mut self) {
        if let (Some(i), Some(d)) = (self.selected.take(), &mut self.doc) && i < d.p.items.len() {
            d.p.items.remove(i);
        }
    }

    /// Copia l'elemento scelto un po' più a destra: utile per le finestre uguali.
    fn duplicate(&mut self) {
        let (Some(i), Some(pl)) = (self.selected, self.plane()) else { return };
        let Some(d) = &mut self.doc else { return };
        let Some(mut it) = d.p.items.get(i).cloned() else { return };
        let Some(m) = it.pts.iter().map(|p| pl.to_metric(*p)).collect::<Option<Vec<_>>>() else { return };
        let w = m.iter().map(|p| p[0]).fold(f64::MIN, f64::max) - m.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let moved = |dx: f64| m.iter().map(|p| pl.to_photo([p[0] + dx, p[1]])).collect::<Option<Vec<_>>>();
        let step = (w * 1.3).max(0.2);
        let inside = |v: &Vec<P>| v.iter().all(|p| p[0] >= 0.0 && p[0] <= d.p.width as f64);
        let Some(pts) = moved(step).filter(inside).or_else(|| moved(-step)) else { return };
        it.pts = pts;
        it.name = d.p.next_name(it.kind, it.shape);
        d.p.items.push(it);
        self.selected = Some(d.p.items.len() - 1);
        self.tool = Tool::Select;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut as Ks, Modifiers as M};
        let hit = |m, k| ctx.input_mut(|i| i.consume_shortcut(&Ks::new(m, k)));
        if hit(M::COMMAND | M::SHIFT, Key::S) {
            self.save(true);
        }
        if hit(M::COMMAND, Key::S) {
            self.save(false);
        }
        if hit(M::COMMAND, Key::O) {
            self.choose_file(ctx);
        }
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if hit(M::COMMAND | M::SHIFT, Key::Z) || hit(M::COMMAND, Key::Y) {
            self.undo(false);
        }
        if hit(M::COMMAND, Key::Z) {
            self.undo(true);
        }
        if hit(M::COMMAND, Key::D) {
            self.duplicate();
        }
        let (del, esc, enter) = ctx.input(|i| (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace), i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
        if del
            && self.draft.pop().is_none() && self.step == Step::Items {
                self.delete_selected();
            }
        if esc {
            if self.draft.is_empty() {
                self.tool = Tool::Select;
                self.selected = None;
            }
            self.draft.clear();
        }
        if enter {
            self.finish_poly();
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        ui.horizontal(|ui| {
            show_image(ui, &self.icon, 38.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("BoxMisura").strong().size(19.0));
                ui.label(RichText::new(tr("Misura facciate da una foto", "Measure facades from a photo")).size(12.0).color(p.weak));
            });
        });
        ui.add_space(18.0);
        let steps = [
            (Step::Photo, "1", tr("Foto", "Photo")),
            (Step::Plane, "2", tr("Piano", "Plane")),
            (Step::Scale, "3", tr("Misure note", "Known lengths")),
            (Step::Items, "4", tr("Elementi", "Elements")),
            (Step::Results, "5", tr("Risultati", "Results")),
        ];
        for (i, (s, n, label)) in steps.iter().enumerate() {
            let done = steps.get(i + 1).is_some_and(|x| self.enabled(x.0));
            if style::nav_item(ui, self.step == *s, self.enabled(*s), n, label, done).clicked() {
                self.go(*s);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).size(12.0).color(p.weak));
            let logo = &self.logos[usize::from(self.config.light)];
            if ui.available_height() > 190.0
                && let Some(r) = show_image(ui, logo, 180.0)
                && r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("www.marcosbox.com").clicked()
            {
                open_url("https://www.marcosbox.com");
            }
            ui.add_space(6.0);
            let wide = |ui: &mut egui::Ui, t: RichText| {
                let s = Vec2::new(ui.available_width(), 30.0);
                ui.add(egui::Button::new(t.size(13.5)).min_size(s)).clicked()
            };
            if wide(ui, RichText::new(tr("♥  Sostieni BoxMisura", "♥  Support BoxMisura")).color(p.accent)) {
                open_url("https://ko-fi.com/marcosbox");
            }
            if wide(ui, RichText::new(tr("🌐  English", "🌐  Italiano"))) {
                i18n::set_english(!i18n::english());
                self.config.english = Some(i18n::english());
                self.config.save();
            }
            if wide(ui, RichText::new(if self.config.light { tr("🌙  Tema scuro", "🌙  Dark theme") } else { tr("☀  Tema chiaro", "☀  Light theme") })) {
                self.config.light = !self.config.light;
                self.config.save();
                self.apply_theme(&ctx);
            }
        });
    }

    fn unsaved_dialog(&mut self, ctx: &egui::Context) {
        if self.pending.is_none() {
            return;
        }
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("non-salvato")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(RichText::new(tr("Salvare le modifiche?", "Save your changes?")).size(19.0).strong());
            ui.add_space(4.0);
            weak(ui, tr("Il progetto aperto contiene modifiche non ancora salvate.", "The open project has changes that are not saved yet."));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, tr("Salva", "Save"), true, 110.0).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Non salvare", "Don't save")).clicked() {
                    choice = Some(2);
                }
                if ui.button(tr("Annulla", "Cancel")).clicked() {
                    choice = Some(0);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            choice = Some(0);
        }
        match choice {
            Some(0) => self.pending = None,
            Some(1) if !self.save(false) => {}
            Some(_) => {
                if let Some(w) = self.pending.take() {
                    self.perform(ctx, w);
                }
            }
            None => {}
        }
    }
}

fn save_dialog(name: &str, ext: &str, label: &str) -> Option<PathBuf> {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " ._-".contains(c) { c } else { '_' }).collect();
    let f = rfd::FileDialog::new().set_file_name(format!("{}.{ext}", clean.trim())).add_filter(label, &[ext]).save_file()?;
    // Alcuni sistemi non aggiungono l'estensione da soli.
    Some(if f.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { f } else { PathBuf::from(format!("{}.{ext}", f.display())) })
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.doc.as_ref().is_some_and(|d| d.dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| p.is_file())) {
            self.request(&ctx, Pending::Open(f));
        }
        if self.pending.is_none() {
            self.keys(&ctx);
        }
        let title = match &self.doc {
            Some(d) => format!("{}{} - BoxMisura", if d.dirty() { "• " } else { "" }, d.p.name),
            None => "BoxMisura".into(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }

        let p = pal(ui);
        egui::Panel::left("passi")
            .resizable(false)
            .exact_size(224.0)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(Margin::symmetric(12, 14)).stroke(Stroke::new(1.0, p.card_border)))
            .show(ui, |ui| self.sidebar(ui));

        if self.doc.is_none() || self.step == Step::Photo {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::symmetric(28, 20))).show(ui, |ui| {
                self.status_line(ui);
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.photo_page(ui));
            });
        } else {
            egui::Panel::right("comandi")
                .resizable(false)
                .exact_size(352.0)
                .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::symmetric(14, 14)).stroke(Stroke::new(1.0, p.card_border)))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 10.0).max(100.0));
                        self.panel(ui);
                    });
                });
            if self.flat_view {
                self.update_flat(&ctx);
            }
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                self.toolbar(ui);
                self.canvas(ui);
            });
        }
        self.unsaved_dialog(&ctx);
        self.track_undo(&ctx);
    }
}

impl App {
    fn status_line(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        if let Some((ok, msg, t)) = &self.status {
            // I messaggi di conferma spariscono da soli, gli errori restano più a lungo.
            let secs = if *ok { 5 } else { 15 };
            if t.elapsed().as_secs() >= secs {
                self.status = None;
                return;
            }
            let c: Color32 = if *ok { p.ok } else { p.crit };
            egui::Frame::new().fill(c.gamma_multiply(0.14)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(10, 5)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(msg).color(c)).truncate());
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}
