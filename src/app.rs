//! Interfaccia grafica: passi in alto, foto al centro, comandi del passo a destra.

mod canvas;
mod pages;
mod panels;

use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{Color32, CornerRadius, Margin, RichText, Stroke, TextureHandle, Vec2};

use crate::config::Config;
use crate::detect;
use crate::geom::{P, Plane};
use crate::i18n::{self, tr};
use crate::icons;
use crate::project::{self, Info, Kind, Photo, Project, ShapeKind};
use crate::rectify::{self, Rectified};
use crate::style::{self, card, icon_button, icon_only, menu_item, pal, primary_button, weak};

static ICON: &[u8] = include_bytes!("../assets/boxmisura.png");
static MARK: &[u8] = include_bytes!("../assets/marchio.png");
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

/// Un prospetto aperto, con la sua storia per «Annulla».
struct Sheet {
    p: Project,
    photo: Photo,
    last: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    tex: TextureHandle,
    flat: Option<Flat>,
}

/// Il progetto aperto. I campi del prospetto scelto si leggono direttamente: `d.p`, `d.photo`…
struct Doc {
    info: Info,
    sheets: Vec<Sheet>,
    cur: usize,
    path: Option<PathBuf>,
    /// Ultima versione salvata su disco.
    saved: Option<(Info, Vec<Project>)>,
}

impl std::ops::Deref for Doc {
    type Target = Sheet;
    fn deref(&self) -> &Sheet {
        &self.sheets[self.cur]
    }
}
impl std::ops::DerefMut for Doc {
    fn deref_mut(&mut self) -> &mut Sheet {
        &mut self.sheets[self.cur]
    }
}

impl Doc {
    fn dirty(&self) -> bool {
        self.saved.as_ref().is_none_or(|(i, l)| *i != self.info || l.len() != self.sheets.len() || l.iter().zip(&self.sheets).any(|(a, b)| *a != b.p))
    }
    fn mark_saved(&mut self) {
        self.saved = Some((self.info.clone(), self.sheets.iter().map(|s| s.p.clone()).collect()));
    }
}

/// Copie in fila dell'elemento scelto, mostrate in anteprima sulla foto.
#[derive(Clone, Copy)]
struct Repeat {
    index: usize,
    nx: u32,
    dx: f64,
    left: bool,
    ny: u32,
    dy: f64,
    up: bool,
}

impl Repeat {
    fn items(&self, p: &Project, pl: &Plane) -> Vec<project::Item> {
        p.repeat(pl, self.index, (self.nx, if self.left { -self.dx } else { self.dx }), (self.ny, if self.up { -self.dy } else { self.dy }))
    }
}

enum Pending {
    Close,
    Open(PathBuf),
    Example,
}

/// Elemento proposto dal riconoscimento: si aggiunge al progetto solo dopo la conferma.
struct Proposal {
    item: project::Item,
    score: f64,
    removed: bool,
}

/// Risultato del riconoscimento, con il progetto da cui è partito.
type Search = std::sync::mpsc::Receiver<(Project, Option<Vec<detect::Found>>)>;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Guide,
    About,
}

pub struct App {
    config: Config,
    icon: Tex,
    logos: [Tex; 2],
    mark: Tex,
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
    search: Option<Search>,
    proposals: Option<Vec<Proposal>>,
    threshold: f64,
    repeat: Option<Repeat>,
    /// Si sta chiedendo conferma per eliminare il prospetto.
    removing: bool,
    page: Option<Page>,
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
            mark: texture(ctx, "marchio", MARK),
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
            search: None,
            proposals: None,
            threshold: detect::DEFAULT_SCORE,
            repeat: None,
            removing: false,
            page: None,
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
        self.proposals = None;
        self.repeat = None;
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

    fn sheet(ctx: &egui::Context, p: Project, photo: Photo) -> Sheet {
        let max = ctx.input(|i| i.max_texture_side).min(8192) as u32;
        let (w, h) = photo.rgb.dimensions();
        let small = (w.max(h) > max).then(|| {
            let s = max as f64 / w.max(h) as f64;
            image::imageops::resize(&photo.rgb, (w as f64 * s) as u32, (h as f64 * s) as u32, image::imageops::FilterType::Triangle)
        });
        let t = small.as_ref().unwrap_or(&photo.rgb);
        let img = egui::ColorImage::from_rgb([t.width() as usize, t.height() as usize], t.as_raw());
        let tex = ctx.load_texture("foto", img, egui::TextureOptions::LINEAR);
        Sheet { last: p.clone(), p, photo, undo: vec![], redo: vec![], tex, flat: None }
    }

    fn set_doc(&mut self, ctx: &egui::Context, info: Info, l: Vec<(Project, Photo)>, path: Option<PathBuf>, saved: bool) {
        let mut d = Doc { info, sheets: l.into_iter().map(|(p, photo)| Self::sheet(ctx, p, photo)).collect(), cur: 0, path, saved: None };
        if saved {
            d.mark_saved();
        }
        self.doc = Some(d);
        self.shown();
    }

    /// È cambiato il prospetto mostrato: riparte da una situazione pulita.
    fn shown(&mut self) {
        self.views = [FIT; 2];
        self.flat_view = false;
        self.selected = None;
        self.search = None;
        self.proposals = None;
        self.repeat = None;
        self.draft.clear();
        self.kind = Kind::Facade;
    }

    fn show_sheet(&mut self, i: usize) {
        let Some(d) = &mut self.doc else { return };
        if i == d.cur || i >= d.sheets.len() {
            return;
        }
        d.cur = i;
        self.shown();
        if self.enabled(self.step) { self.go(self.step) } else { self.resume() }
    }

    /// Aggiunge la foto di un altro lato dell'edificio.
    fn add_sheet(&mut self, ctx: &egui::Context) {
        let Some(f) = rfd::FileDialog::new().set_title(tr("Foto di un altro prospetto", "Photo of another elevation")).add_filter(tr("Foto", "Photos"), IMAGES).pick_file() else { return };
        let photo = match std::fs::read(&f).map_err(|e| e.to_string()).and_then(project::decode) {
            Ok(p) => p,
            Err(e) => return self.notify(false, e),
        };
        let Some(d) = &mut self.doc else { return };
        let name = (d.sheets.len() + 1..).map(project::default_sheet).find(|n| d.sheets.iter().all(|s| s.p.name != *n)).unwrap_or_default();
        let mut p = Project::new(name, &photo);
        (p.min_opening, p.reveal) = (d.p.min_opening, d.p.reveal);
        d.sheets.push(Self::sheet(ctx, p, photo));
        d.cur = d.sheets.len() - 1;
        self.shown();
        self.go(Step::Plane);
    }

    fn remove_sheet(&mut self) {
        if let Some(d) = &mut self.doc && d.sheets.len() > 1 {
            d.sheets.remove(d.cur);
            d.cur = d.cur.min(d.sheets.len() - 1);
            self.shown();
            self.resume();
        }
    }

    /// I prospetti già misurati, pronti per i totali e per l'esportazione.
    fn work(&self) -> Option<crate::export::Work<'_>> {
        let d = self.doc.as_ref()?;
        let parts = d.sheets.iter().filter(|s| !s.p.items.is_empty()).filter_map(|s| Some(crate::export::Part { p: &s.p, plane: s.p.solve().filter(|p| p.scaled)?, photo: &s.photo })).collect();
        Some(crate::export::Work { info: &d.info, studio: &self.config.studio, parts })
    }

    fn open(&mut self, ctx: &egui::Context, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return self.notify(false, e.to_string()),
        };
        // Lo zip inizia con «PK»: è un progetto, altrimenti è una foto.
        if bytes.starts_with(b"PK") {
            match project::load(&bytes) {
                Ok((info, l)) => {
                    self.set_doc(ctx, info, l, Some(path.into()), true);
                    self.resume();
                }
                Err(e) => self.notify(false, e),
            }
        } else {
            match project::decode(bytes) {
                Ok(photo) => {
                    let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let p = Project::new(project::default_sheet(1), &photo);
                    self.set_doc(ctx, Info { title, ..Default::default() }, vec![(p, photo)], None, false);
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
        match project::load(EXAMPLE) {
            Ok((info, l)) => {
                self.set_doc(ctx, info, l, None, true);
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
            _ => save_dialog(&d.info.title, "boxmisura", tr("Progetto BoxMisura", "BoxMisura project")),
        };
        let Some(path) = path else { return false };
        let l: Vec<(&Project, &[u8])> = d.sheets.iter().map(|s| (&s.p, s.photo.bytes.as_slice())).collect();
        let r = project::save(&d.info, &l, &path);
        if r.is_ok() {
            d.mark_saved();
            d.path = Some(path.clone());
        }
        let ok = r.is_ok();
        self.result(r.map(|_| format!("{} {}", tr("Salvato:", "Saved:"), path.display())));
        ok
    }

    fn undo(&mut self, back: bool) {
        let Some(d) = self.doc.as_deref_mut() else { return };
        let (from, to) = if back { (&mut d.undo, &mut d.redo) } else { (&mut d.redo, &mut d.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut d.p, p));
            d.last = d.p.clone();
            self.selected = None;
            self.proposals = None;
            self.repeat = None;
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
        if let Some(d) = self.doc.as_deref_mut() && d.p != d.last {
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
        if esc && self.repeat.take().is_none() && self.proposals.take().is_none() {
            if self.draft.is_empty() {
                self.tool = Tool::Select;
                self.selected = None;
            }
            self.draft.clear();
        }
        if enter {
            if self.repeat.is_some() { self.apply_repeat() } else { self.finish_poly() }
        }
    }

    /// Prepara le copie in fila dell'elemento scelto, con il passo degli elementi uguali già disegnati.
    fn start_repeat(&mut self) {
        let (Some(index), Some(pl)) = (self.selected, self.plane()) else { return };
        let Some(d) = &self.doc else { return };
        let Some((dx, dy)) = d.p.pitch(&pl, index) else { return };
        let mut q = Repeat { index, nx: 3, dx, left: false, ny: 0, dy, up: false };
        // Se a destra non c'è posto si parte verso sinistra.
        if q.items(&d.p, &pl).is_empty() {
            q.left = true;
        }
        self.repeat = Some(q);
        self.tool = Tool::Select;
        self.draft.clear();
    }

    fn apply_repeat(&mut self) {
        let Some(pl) = self.plane() else { return };
        let Some(q) = self.repeat.take() else { return };
        let Some(d) = &mut self.doc else { return };
        for mut it in q.items(&d.p, &pl) {
            it.name = d.p.next_name(it.kind, it.shape);
            d.p.items.push(it);
        }
        self.selected = None;
    }

    /// Barra in alto: nome del progetto, passi e azioni sempre disponibili.
    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let full = ui.max_rect();
        let open = self.doc.is_some() && self.step != Step::Photo;
        ui.horizontal_centered(|ui| {
            show_image(ui, &self.icon, 40.0);
            ui.label(RichText::new("BoxMisura").strong().size(19.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let more = icon_only(ui, icons::MORE, "Menu", true);
                egui::Popup::menu(&more).show(|ui| self.menu(ui, &ctx));
                if open {
                    let (u, r, dirty) = self.doc.as_ref().map_or((false, false, false), |d| (!d.undo.is_empty() || d.p != d.last, !d.redo.is_empty(), d.dirty()));
                    if icon_only(ui, icons::SAVE, tr("Salva il progetto (Ctrl+S)", "Save the project (Ctrl+S)"), dirty).clicked() {
                        self.save(false);
                    }
                    if icon_only(ui, icons::REDO, tr("Ripeti (Ctrl+Y)", "Redo (Ctrl+Y)"), r).clicked() {
                        self.undo(false);
                    }
                    if icon_only(ui, icons::UNDO, tr("Annulla (Ctrl+Z)", "Undo (Ctrl+Z)"), u).clicked() {
                        self.undo(true);
                    }
                }
            });
        });
        if open {
            let steps = [(Step::Plane, tr("Piano", "Plane")), (Step::Scale, tr("Misure", "Lengths")), (Step::Items, tr("Elementi", "Elements")), (Step::Results, tr("Risultati", "Results"))];
            let l: Vec<(&str, bool)> = steps.iter().map(|(s, l)| (*l, self.enabled(*s))).collect();
            let now = steps.iter().position(|(s, _)| *s == self.step).unwrap_or(0);
            let w = ((full.width() - 460.0) / 4.0).clamp(90.0, 140.0);
            let r = egui::Rect::from_center_size(full.center() + Vec2::new(10.0, 2.0), Vec2::new(w * 4.0, 46.0));
            let pick = ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| style::rail(ui, &l, now, w)).inner;
            if let Some(i) = pick {
                self.go(steps[i].0);
            }
        }
        ui.painter().hline(full.expand(20.0).x_range(), full.bottom() + 8.0, Stroke::new(1.0, p.card_border));
    }

    fn menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if menu_item(ui, icons::FOLDER, tr("Apri foto o progetto", "Open photo or project"), "Ctrl+O") {
            self.choose_file(ctx);
        }
        if self.doc.is_some() {
            if menu_item(ui, icons::SAVE, tr("Salva con nome", "Save as"), "Ctrl+Shift+S") {
                self.save(true);
            }
            if self.step != Step::Photo && menu_item(ui, icons::GALLERY, tr("Pagina iniziale", "Start page"), "") {
                self.go(Step::Photo);
            }
        }
        if menu_item(ui, icons::BUILDING, tr("Apri l'esempio", "Open the example"), "") {
            self.request(ctx, Pending::Example);
        }
        ui.separator();
        if menu_item(ui, icons::THEME, if self.config.light { tr("Tema scuro", "Dark theme") } else { tr("Tema chiaro", "Light theme") }, "") {
            self.config.light = !self.config.light;
            self.config.save();
            self.apply_theme(ctx);
        }
        if menu_item(ui, icons::GLOBE, tr("English", "Italiano"), "") {
            i18n::set_english(!i18n::english());
            self.config.english = Some(i18n::english());
            self.config.save();
        }
        ui.separator();
        if menu_item(ui, icons::HELP, tr("Come funziona", "How it works"), "") {
            self.page = Some(Page::Guide);
        }
        if menu_item(ui, icons::INFO, tr("Autore e informazioni", "Author and information"), "") {
            self.page = Some(Page::About);
        }
        if menu_item(ui, icons::HEART, tr("Sostieni BoxMisura", "Support BoxMisura"), "Ko-fi") {
            open_url("https://ko-fi.com/marcosbox");
        }
    }

    // Riconoscimento automatico.

    fn recognise(&mut self, ctx: &egui::Context) {
        let Some(pl) = self.plane() else { return };
        let Some(d) = &self.doc else { return };
        let (p, rgb, ctx) = (d.p.clone(), d.photo.rgb.clone(), ctx.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let found = detect::area(&p, &pl).and_then(|a| {
                let side = detect::side(a.1[0] - a.0[0], a.1[1] - a.0[1]);
                detect::find(&rectify::render(&rgb, &p, &pl, a, side * 3), &p, &pl)
            });
            let _ = tx.send((p, found));
            ctx.request_repaint();
        });
        self.search = Some(rx);
        self.selected = None;
        self.draft.clear();
        self.tool = Tool::Select;
    }

    fn receive(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = &self.search else { return };
        let r = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            r => r.ok(),
        };
        self.search = None;
        let Some((p, Some(found))) = r else {
            return self.notify(false, tr("Il riconoscimento non è riuscito. Puoi disegnare gli elementi a mano.", "Recognition failed. You can draw the elements by hand."));
        };
        if self.step != Step::Items || self.doc.as_ref().is_none_or(|d| d.p != p) {
            return;
        }
        let Some(pl) = self.plane() else { return };
        let l: Vec<Proposal> = found
            .iter()
            .filter_map(|f| Some(Proposal { item: project::Item { kind: f.kind, name: String::new(), shape: ShapeKind::Rect, pts: canvas::rect_from(&pl, f.lo, f.hi)?, depth: 0.0 }, score: f.score, removed: false }))
            .collect();
        if l.is_empty() {
            return self.notify(true, tr("Nessun nuovo elemento trovato. Puoi disegnarli a mano.", "No new elements found. You can draw them by hand."));
        }
        self.threshold = if l.iter().any(|q| q.score >= detect::DEFAULT_SCORE) { detect::DEFAULT_SCORE } else { detect::MIN_SCORE };
        self.proposals = Some(l);
        self.flat_view = true;
    }

    fn accept(&mut self) {
        let Some(pl) = self.plane() else { return };
        let Some(l) = self.proposals.take() else { return };
        let Some(d) = &mut self.doc else { return };
        // Dall'alto a sinistra: così la numerazione segue i piani.
        let mut l: Vec<(P, f64, project::Item)> = l
            .into_iter()
            .filter(|q| q.score >= self.threshold && !q.removed)
            .filter_map(|q| {
                let (a, b) = pl.to_metric(q.item.pts[0]).zip(pl.to_metric(q.item.pts[2]))?;
                Some((a, b[1] - a[1], q.item))
            })
            .collect();
        l.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let mut h: Vec<f64> = l.iter().map(|x| x.1).collect();
        h.sort_by(f64::total_cmp);
        let gap = h.get(h.len() / 2).copied().unwrap_or(1.0) * 0.6;
        let (mut row, mut top) = (0, f64::MIN);
        let mut rows: Vec<(usize, f64, project::Item)> = vec![];
        for (a, _, it) in l {
            if a[1] - top > gap {
                row += 1;
                top = a[1];
            }
            rows.push((row, a[0], it));
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for (_, _, mut it) in rows {
            it.name = d.p.next_name(it.kind, it.shape);
            d.p.items.push(it);
        }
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

impl App {
    fn remove_dialog(&mut self, ctx: &egui::Context) {
        if !self.removing {
            return;
        }
        let name = self.doc.as_ref().map(|d| d.p.name.clone()).unwrap_or_default();
        let mut choice = ctx.input(|i| i.key_pressed(egui::Key::Escape)).then_some(false);
        egui::Modal::new(egui::Id::unique("elimina-prospetto")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(RichText::new(tr("Eliminare il prospetto?", "Delete the elevation?")).size(19.0).strong());
            ui.add_space(4.0);
            weak(ui, format!("{name}: {}", tr("la foto e le misure vengono tolte dal progetto e non si possono recuperare con Annulla.", "its photo and measurements leave the project and Undo cannot bring them back.")));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, tr("Elimina", "Delete"), true, 110.0).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Annulla", "Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        if let Some(c) = choice {
            self.removing = false;
            if c {
                self.remove_sheet();
            }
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
        if self.pending.is_none() && !self.removing {
            self.keys(&ctx);
        }
        let title = match &self.doc {
            Some(d) => format!("{}{} - BoxMisura", if d.dirty() { "• " } else { "" }, d.info.title),
            None => "BoxMisura".into(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }

        let p = pal(ui);
        self.receive();
        egui::Panel::top("testata").exact_size(64.0).show_separator_line(false).frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::symmetric(16, 8))).show(ui, |ui| self.header(ui));

        if self.doc.is_none() || self.step == Step::Photo {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::symmetric(32, 16))).show(ui, |ui| {
                self.status_line(ui);
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.photo_page(ui));
            });
        } else {
            egui::Panel::right("comandi").resizable(false).exact_size(372.0).show_separator_line(false).frame(egui::Frame::new().fill(p.card)).show(ui, |ui| {
                egui::Panel::bottom("azioni").show_separator_line(false).frame(egui::Frame::new().fill(p.card).inner_margin(Margin { left: 18, right: 18, top: 10, bottom: 16 })).show(ui, |ui| self.footer(ui));
                egui::CentralPanel::default().frame(egui::Frame::new().fill(p.card).inner_margin(Margin { left: 18, right: 8, top: 16, bottom: 0 })).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 10.0).max(100.0));
                        self.panel(ui);
                    });
                });
            });
            if self.flat_view {
                self.update_flat(&ctx);
            }
            egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
                let r = ui.available_rect_before_wrap();
                self.canvas(ui);
                self.view_switch(&ctx, r);
                if self.status.is_some() {
                    egui::Area::new(egui::Id::unique("messaggio")).pivot(egui::Align2::CENTER_TOP).fixed_pos(r.center_top() + Vec2::new(0.0, 14.0)).show(&ctx, |ui| {
                        egui::Frame::new().fill(p.card).corner_radius(CornerRadius::same(8)).show(ui, |ui| self.status_line(ui));
                    });
                }
            });
        }
        self.info_page(&ctx);
        self.unsaved_dialog(&ctx);
        self.remove_dialog(&ctx);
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
                ui.set_max_width(620.0);
                ui.add(egui::Label::new(RichText::new(msg).color(c)).wrap());
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}
