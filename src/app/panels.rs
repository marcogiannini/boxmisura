//! Comandi di ogni passo.

use super::*;
use crate::export;
use crate::geom::{FocalSource, dist};
use crate::i18n::{num, parse};
use crate::project::{Basis, Cost, Totals};

/// Campo per una misura in metri: accetta sia la virgola sia il punto.
fn metres(ui: &mut egui::Ui, v: &mut f64, range: std::ops::RangeInclusive<f64>) -> egui::Response {
    number(ui, v, range, " m")
}
/// Casella numerica: entrando seleziona tutto, così si scrive subito il valore nuovo.
fn number(ui: &mut egui::Ui, v: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str) -> egui::Response {
    let id = ui.next_auto_id().with("numero");
    let text = |v: f64| {
        let s = num(v, 3);
        if v == 0.0 { String::new() } else { s.strip_suffix('0').map(String::from).unwrap_or(s) }
    };
    let focused = ui.memory(|m| m.has_focus(id));
    let mut buf = ui.data(|d| d.get_temp::<String>(id)).filter(|_| focused).unwrap_or_else(|| text(*v));
    ui.horizontal(|ui| {
        let out = egui::TextEdit::singleline(&mut buf).id(id).hint_text(num(0.0, 2)).desired_width(76.0).margin(Margin::symmetric(8, 6)).show(ui);
        let resp = out.response.response.clone();
        if resp.gained_focus() {
            let mut st = out.state;
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(buf.chars().count()))));
            st.store(ui.ctx(), id);
        }
        if resp.changed() {
            if buf.trim().is_empty() {
                *v = 0.0;
            } else if let Some(n) = parse(&buf).filter(|n| n.is_finite()) {
                *v = n.clamp(*range.start(), *range.end());
            }
        }
        ui.data_mut(|d| d.insert_temp(id, buf));
        ui.label(RichText::new(unit.trim()).color(pal(ui).weak));
        resp
    })
    .inner
}

fn title(ui: &mut egui::Ui, t: &str, sub: &str) {
    ui.label(RichText::new(t).size(20.0).strong());
    weak(ui, sub);
    ui.add_space(6.0);
}

fn note(ui: &mut egui::Ui, c: Color32, t: &str) {
    egui::Frame::new().fill(c.gamma_multiply(0.12)).stroke(Stroke::new(1.0, c.gamma_multiply(0.45))).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(t).size(13.5)).wrap());
    });
}

impl App {
    /// Foto originale o raddrizzata, e ingrandimento: stanno sulla foto, perché cambiano quello che si vede lì.
    pub(super) fn view_switch(&mut self, ctx: &egui::Context, r: egui::Rect) {
        egui::Area::new(egui::Id::unique("vista")).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(r.center_bottom() - Vec2::new(0.0, 16.0)).show(ctx, |ui| {
            let p = pal(ui);
            egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.card_border)).corner_radius(CornerRadius::same(24)).inner_margin(Margin::same(5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if self.step > Step::Scale {
                        for (on, l, h) in [(false, tr("Foto", "Photo"), tr("La foto originale", "The original photo")), (true, tr("Raddrizzata", "Straightened"), tr("La facciata vista di fronte", "The facade seen square-on"))] {
                            let sel = self.flat_view == on;
                            let t = RichText::new(l).strong().color(if sel { p.on_accent } else { p.text });
                            let b = egui::Button::new(t).fill(if sel { p.accent } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(CornerRadius::same(19)).min_size(Vec2::new(64.0, 36.0));
                            if ui.add(b).on_hover_text(h).clicked() {
                                self.flat_view = on;
                            }
                        }
                    }
                    if icon_only(ui, icons::MINUS, tr("Riduci", "Zoom out"), true).clicked() {
                        self.zoom_by(0.8);
                    }
                    if icon_only(ui, icons::PLUS, tr("Ingrandisci (anche con la rotellina)", "Zoom in (or use the wheel)"), true).clicked() {
                        self.zoom_by(1.25);
                    }
                    if ui.add(egui::Button::new(tr("Adatta", "Fit")).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).corner_radius(CornerRadius::same(19)).min_size(Vec2::new(0.0, 36.0))).clicked() {
                        self.views[usize::from(self.flat_view)] = FIT;
                    }
                });
            });
        });
    }

    /// Azioni fisse in fondo: la principale è sempre a destra.
    pub(super) fn footer(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        let half = (w - 8.0) * 0.42;
        let rest = w - 8.0 - half;
        let second = |ui: &mut egui::Ui, l: &str| ui.add_sized([half, 44.0], egui::Button::new(l).corner_radius(CornerRadius::same(12))).clicked();
        ui.horizontal(|ui| match self.step {
            _ if self.search.is_some() => {}
            Step::Items if self.repeat.is_some() => {
                let n = self.plane().zip(self.doc.as_ref()).zip(self.repeat).map_or(0, |((pl, d), q)| q.items(&d.p, &pl).len());
                if second(ui, tr("Annulla", "Cancel")) {
                    self.repeat = None;
                }
                let t = if n == 1 { tr("Aggiungi 1 copia", "Add 1 copy").to_string() } else { format!("{} {n} {}", tr("Aggiungi", "Add"), tr("copie", "copies")) };
                if primary_button(ui, &t, n > 0, rest).clicked() {
                    self.apply_repeat();
                }
            }
            Step::Items if self.proposals.is_some() => {
                let n = self.proposals.iter().flatten().filter(|q| q.score >= self.threshold && !q.removed).count();
                if second(ui, tr("Scarta", "Discard")) {
                    self.proposals = None;
                }
                let t = if n == 1 { tr("Aggiungi 1 elemento", "Add 1 element").to_string() } else { format!("{} {n} {}", tr("Aggiungi", "Add"), tr("elementi", "elements")) };
                if primary_button(ui, &t, n > 0, rest).clicked() {
                    self.accept();
                }
            }
            Step::Photo => {}
            Step::Plane => {
                if self.doc.as_ref().is_some_and(|d| d.p.plane.is_some()) {
                    if second(ui, tr("Ricomincia", "Start over")) && let Some(d) = &mut self.doc {
                        d.p.plane = None;
                    }
                    if primary_button(ui, tr("Continua", "Continue"), self.enabled(Step::Scale), rest).clicked() {
                        self.go(Step::Scale);
                    }
                }
            }
            Step::Scale => {
                let drawing = self.tool == Tool::Reference;
                if second(ui, if drawing { tr("Annulla", "Cancel") } else { tr("Aggiungi misura", "Add a length") }) {
                    self.tool = if drawing { Tool::Select } else { Tool::Reference };
                    self.draft.clear();
                }
                if primary_button(ui, tr("Continua", "Continue"), self.enabled(Step::Items), rest).clicked() {
                    self.go(Step::Items);
                }
            }
            Step::Items => {
                if self.tool == Tool::Draw(ShapeKind::Poly) && !self.draft.is_empty() {
                    if primary_button(ui, tr("Chiudi il poligono", "Close the polygon"), self.draft.len() > 2, w).clicked() {
                        self.finish_poly();
                    }
                } else if primary_button(ui, tr("Vedi i risultati", "See the results"), self.enabled(Step::Results), w).clicked() {
                    self.go(Step::Results);
                }
            }
            Step::Results => {
                let b = icon_button(ui, icons::SHARE, tr("Esporta", "Export"), true, true, w);
                egui::Popup::menu(&b).show(|ui| self.export_menu(ui));
            }
        });
    }

    /// Scelta del prospetto: sta in cima ai comandi, perché vale per tutti i passi.
    fn sheet_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(d) = &mut self.doc else { return };
        let (mut pick, mut add, mut remove, n) = (None, false, false, d.sheets.len());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = ui.available_width() - 82.0;
            egui::ComboBox::from_id_salt("prospetto").selected_text(RichText::new(&d.p.name).strong()).width(w).truncate().show_ui(ui, |ui| {
                for (i, s) in d.sheets.iter().enumerate() {
                    if ui.selectable_label(i == d.cur, &s.p.name).clicked() {
                        pick = Some(i);
                    }
                }
            });
            add = icon_only(ui, icons::PLUS, tr("Aggiungi un prospetto: la foto di un altro lato", "Add an elevation: the photo of another side"), true).clicked();
            let more = icon_only(ui, icons::MORE, tr("Rinomina o elimina il prospetto", "Rename or delete the elevation"), true);
            egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(270.0);
                ui.label(tr("Nome del prospetto", "Elevation name"));
                ui.add(egui::TextEdit::singleline(&mut d.p.name).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
                if n > 1 {
                    remove = menu_item(ui, icons::CLOSE, tr("Elimina il prospetto", "Delete the elevation"), "");
                }
            });
        });
        ui.add_space(8.0);
        self.removing |= remove;
        if add {
            self.add_sheet(&ctx);
        } else if let Some(i) = pick {
            self.show_sheet(i);
        }
    }

    pub(super) fn panel(&mut self, ui: &mut egui::Ui) {
        if self.search.is_none() && self.proposals.is_none() && self.repeat.is_none() {
            self.sheet_bar(ui);
        }
        match self.step {
            _ if self.search.is_some() => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(26.0));
                    ui.label(RichText::new(tr("Cerco finestre, porte e balconi…", "Looking for windows, doors and balconies…")).size(17.0).strong());
                });
                weak(ui, tr("Tutto avviene su questo computer: la foto non viene inviata a nessuno.", "It all happens on this computer: the photo is not sent to anyone."));
            }
            Step::Items if self.repeat.is_some() => self.repeat_panel(ui),
            Step::Items if self.proposals.is_some() => self.proposal_panel(ui),
            Step::Photo => {}
            Step::Plane => self.plane_panel(ui),
            Step::Scale => self.scale_panel(ui),
            Step::Items => self.items_panel(ui),
            Step::Results => self.results_panel(ui),
        }
    }

    fn plane_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        title(ui, tr("Indica il piano", "Mark the plane"), tr("Fai clic sui 4 angoli di qualcosa che nella realtà è un rettangolo: meglio l'intera facciata, oppure un gruppo di finestre allineate.", "Click the 4 corners of something that is a rectangle in reality: ideally the whole facade, or a block of aligned windows."));
        let done = self.enabled(Step::Scale);
        let left = 4 - self.draft.len();
        if done {
            note(ui, p.ok, tr("Trascina gli angoli per rifinire: la griglia deve seguire davanzali e spigoli.", "Drag the corners to refine: the grid must follow sills and edges."));
        } else {
            note(ui, p.info, &if left == 1 { tr("Manca 1 angolo.", "1 corner to go.").to_string() } else { format!("{} {left} {}", tr("Mancano", ""), tr("angoli.", "corners to go.")).trim().to_string() });
        }
        ui.add_space(10.0);
        let Some(d) = &mut self.doc else { return };
        card(ui, None, |ui| {
            ui.label(RichText::new(tr("Distorsione dell'obiettivo", "Lens distortion")).strong());
            weak(ui, tr("Solo se le linee dritte dell'edificio appaiono curve: muovi il cursore finché i lati seguono gli spigoli.", "Only if the building's straight lines look bent: move the slider until the sides follow the edges."));
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = 180.0;
                ui.add(egui::Slider::new(&mut d.p.lens, -0.3..=0.3).show_value(false));
                ui.label(num(d.p.lens, 2));
                if ui.button("0").on_hover_text(tr("Nessuna correzione", "No correction")).clicked() {
                    d.p.lens = 0.0;
                }
            });
        });
    }

    fn scale_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        title(ui, tr("Misure note", "Known lengths"), tr("Indica dove hai misurato e scrivi la lunghezza reale. Bastano due misure, una orizzontale e una verticale.", "Mark where you measured and type the real length. Two are enough, one horizontal and one vertical."));
        let plane = self.plane();
        if self.tool == Tool::Reference {
            note(ui, p.info, if self.draft.is_empty() { tr("Fai clic sul primo estremo della misura.", "Click the first end of the length.") } else { tr("Ora fai clic sul secondo estremo.", "Now click the second end.") });
        }
        let Some(d) = &mut self.doc else { return };
        if let Some(q) = d.p.plane {
            ui.horizontal_wrapped(|ui| {
                weak(ui, tr("Oppure usa un lato del rettangolo:", "Or use a side of the rectangle:"));
                for (a, b, t) in [(q[3], q[2], tr("base", "bottom")), (q[0], q[3], tr("altezza", "height"))] {
                    let used = d.p.refs.iter().any(|r| r.a == a && r.b == b);
                    if ui.add_enabled(!used, egui::Button::new(t)).clicked() {
                        d.p.refs.push(project::Ref { a, b, len: 0.0 });
                        self.focus_ref = Some(d.p.refs.len() - 1);
                        self.tool = Tool::Select;
                    }
                }
            });
        }
        ui.add_space(4.0);
        let mut remove = None;
        let count = d.p.refs.iter().filter(|r| r.len > 0.0).count();
        for (i, r) in d.p.refs.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                card(ui, Some(super::canvas::REF_COLOR), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("M{}", i + 1)).strong());
                        let resp = metres(ui, &mut r.len, 0.0..=1000.0);
                        if self.focus_ref == Some(i) {
                            resp.request_focus();
                            self.focus_ref = None;
                        }
                        if ui.button("🗑").on_hover_text(tr("Elimina", "Delete")).clicked() {
                            remove = Some(i);
                        }
                    });
                    if r.len <= 0.0 {
                        ui.label(RichText::new(tr("Scrivi la lunghezza reale in metri.", "Type the real length in metres.")).size(13.0).color(p.warn));
                    } else if let Some(pl) = &plane {
                        if count > 2 && let Some((a, b)) = pl.to_metric(r.a).zip(pl.to_metric(r.b)) {
                            let e = (dist(a, b) / r.len - 1.0) * 100.0;
                            let c = if e.abs() < 1.0 { p.ok } else if e.abs() < 3.0 { p.warn } else { p.crit };
                            ui.label(RichText::new(format!("{} {} m ({}{} %)", tr("Risulta", "Comes out as"), num(dist(a, b), 2), if e > 0.0 { "+" } else { "" }, num(e, 1))).size(13.0).color(c));
                        }
                        // Con un errore di 2 pixel nel puntare gli estremi.
                        let e = 200.0 / dist(r.a, r.b).max(1.0);
                        let c = if e < 1.0 { p.weak } else { p.warn };
                        ui.label(RichText::new(format!("{} ±{} %", tr("2 px di errore =", "2 px off ="), num(e, 1))).size(13.0).color(c)).on_hover_text(tr("Più la misura è lunga nella foto, meno conta un clic impreciso.", "The longer the length in the photo, the less an imprecise click matters."));
                    }
                });
            });
        }
        if let Some(i) = remove {
            d.p.refs.remove(i);
        }
        ui.add_space(6.0);
        if let Some(pl) = plane.filter(|p| p.scaled) {
            if pl.two_directions {
                note(ui, p.ok, tr("Larghezze e altezze sono entrambe misurate.", "Widths and heights are both measured."));
            } else {
                let src = match pl.focal {
                    FocalSource::Exif => tr("Manca una misura nell'altra direzione: il rapporto tra altezze e larghezze è stimato con la focale scritta nella foto.", "No length in the other direction: the height/width ratio is estimated from the focal length stored in the photo."),
                    FocalSource::Perspective => tr("Manca una misura nell'altra direzione: il rapporto tra altezze e larghezze è stimato dalla prospettiva.", "No length in the other direction: the height/width ratio is estimated from the perspective."),
                    FocalSource::Assumed => tr("Manca una misura nell'altra direzione e la foto non indica la focale: il rapporto tra altezze e larghezze può essere sbagliato. Aggiungi una seconda misura.", "No length in the other direction and the photo has no focal length: the height/width ratio may be wrong. Add a second length."),
                };
                note(ui, p.warn, src);
            }
        }
    }

    fn items_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        let ctx = ui.ctx().clone();
        let w = ui.available_width();
        let (facade, first) = self.doc.as_ref().map_or((true, false), |d| (d.p.items.iter().any(|i| i.kind == Kind::Facade && i.shape != ShapeKind::Line), d.p.items.iter().all(|i| i.kind == Kind::Facade)));
        title(ui, if first { tr("Trova o disegna gli elementi", "Find or draw the elements") } else { tr("Elementi", "Elements") }, tr("Il programma cerca finestre, porte e balconi: tu controlli e aggiungi quello che manca.", "The program looks for windows, doors and balconies: you check and add what is missing."));
        if !facade && icon_button(ui, icons::K_FACADE, tr("Il rettangolo è tutta la facciata", "The rectangle is the whole facade"), false, true, w).clicked() && let Some(d) = &mut self.doc && let Some(q) = d.p.plane {
            let name = d.p.next_name(Kind::Facade, ShapeKind::Rect);
            d.p.items.push(project::Item { kind: Kind::Facade, name, shape: ShapeKind::Rect, pts: q.to_vec(), depth: 0.0 });
            self.kind = Kind::Window;
            self.tool = Tool::Select;
        }
        if icon_button(ui, icons::WAND, if first { tr("Trova gli elementi", "Find elements") } else { tr("Trova altri elementi", "Find more elements") }, first, true, w).clicked() {
            self.recognise(&ctx);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for k in Kind::ALL {
                let [r, g, b] = k.rgb();
                let on = self.kind == k && matches!(self.tool, Tool::Draw(s) if s != ShapeKind::Line);
                if style::tile(ui, kind_icon(k), kind_short(k), Color32::from_rgb(r, g, b), on, (w - 10.0) / 6.0).on_hover_text(k.label()).clicked() {
                    self.kind = k;
                    if !matches!(self.tool, Tool::Draw(ShapeKind::Rect | ShapeKind::Poly)) {
                        self.tool = Tool::Draw(ShapeKind::Rect);
                    }
                    self.draft.clear();
                    self.selected = None;
                }
            }
        });
        egui::Frame::new().fill(p.raised).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(3)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (t, i, l) in [
                    (Tool::Select, icons::MOVE, tr("Sposta", "Move")),
                    (Tool::Draw(ShapeKind::Rect), icons::RECT, tr("Rettangolo", "Rectangle")),
                    (Tool::Draw(ShapeKind::Poly), icons::POLY, tr("Poligono", "Polygon")),
                    (Tool::Draw(ShapeKind::Line), icons::LINE, tr("Distanza", "Distance")),
                ] {
                    if style::tile(ui, i, l, p.text, self.tool == t, (w - 12.0) / 4.0).clicked() {
                        self.tool = t;
                        self.draft.clear();
                    }
                }
            });
        });
        weak(ui, match self.tool {
            Tool::Draw(ShapeKind::Poly) => format!("{}: {}", self.kind.label(), tr("fai clic su ogni vertice; chiudi tornando sul primo o con Invio.", "click each vertex; close on the first one or press Enter.")),
            Tool::Draw(ShapeKind::Line) => tr("Fai clic sui due estremi.", "Click the two ends.").into(),
            Tool::Draw(_) => format!("{}: {}", self.kind.label(), tr("fai clic su due angoli opposti.", "click two opposite corners.")),
            _ => tr("Fai clic su un elemento per modificarlo, trascinalo per spostarlo.", "Click an element to edit it, drag it to move it.").to_string(),
        });
        ui.add_space(4.0);
        let plane = self.plane();
        let mut action = 0;
        if let (Some(i), Some(d)) = (self.selected, self.doc.as_deref_mut()) && i < d.p.items.len() {
            let m = plane.as_ref().and_then(|pl| d.p.measure(pl, &d.p.items[i]));
            let it = &mut d.p.items[i];
            let [r, g, b] = it.kind.rgb();
            card(ui, Some(Color32::from_rgb(r, g, b)), |ui| {
                ui.add(egui::TextEdit::singleline(&mut it.name).desired_width(f32::INFINITY));
                if it.shape != ShapeKind::Line {
                    egui::ComboBox::from_id_salt("tipo").selected_text(it.kind.label()).width(200.0).show_ui(ui, |ui| {
                        for k in Kind::ALL {
                            ui.selectable_value(&mut it.kind, k, k.label());
                        }
                    });
                }
                if let Some(m) = &m {
                    let row = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(k).color(p.weak));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(v).strong()));
                        });
                    };
                    if it.shape == ShapeKind::Line {
                        row(ui, tr("Lunghezza", "Length"), format!("{} m", num(m.length, 2)));
                    } else {
                        row(ui, tr("Larghezza", "Width"), format!("{} m", num(m.width, 2)));
                        row(ui, tr("Altezza", "Height"), format!("{} m", num(m.height, 2)));
                        row(ui, tr("Superficie", "Area"), format!("{} m²", num(m.area, 2)));
                        row(ui, tr("Perimetro", "Perimeter"), format!("{} m", num(m.length, 2)));
                    }
                    if m.crossed {
                        note(ui, p.crit, tr("I lati si incrociano: la superficie non è valida.", "The sides cross: the area is not valid."));
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(tr("Sporge di", "Projects by"));
                    metres(ui, &mut it.depth, -20.0..=20.0).on_hover_text(tr("Quanto l'elemento esce dal piano della facciata. Un valore negativo indica una rientranza.", "How far the element stands out from the facade plane. Negative means recessed."));
                });
                let deep = it.depth != 0.0;
                if deep || d.p.distance > 0.0 {
                    ui.horizontal(|ui| {
                        ui.label(tr("Foto scattata da", "Photo taken from"));
                        metres(ui, &mut d.p.distance, 0.0..=1000.0).on_hover_text(tr("Distanza tra la fotocamera e il piano della facciata, uguale per tutti gli elementi.", "Distance between the camera and the facade plane, the same for all elements."));
                    });
                }
                if deep && d.p.distance <= 0.0 {
                    note(ui, p.warn, tr("Per correggere la sporgenza serve la distanza di scatto.", "The shooting distance is needed to correct the projection."));
                }
                ui.horizontal(|ui| {
                    if ui.button(tr("Duplica", "Duplicate")).on_hover_text("Ctrl+D").clicked() {
                        action = 1;
                    }
                    if ui.button(tr("Ripeti in fila", "Repeat in rows")).on_hover_text(tr("Copie uguali e allineate, su una o più file", "Identical, aligned copies in one or more rows")).clicked() {
                        action = 3;
                    }
                    if ui.button(RichText::new(tr("Elimina", "Delete")).color(p.crit)).on_hover_text(tr("Canc", "Del")).clicked() {
                        action = 2;
                    }
                });
            });
        }
        match action {
            1 => self.duplicate(),
            2 => self.delete_selected(),
            3 => self.start_repeat(),
            _ => {}
        }
        self.item_list(ui);
    }

    fn repeat_panel(&mut self, ui: &mut egui::Ui) {
        title(ui, tr("Ripeti in fila", "Repeat in rows"), tr("Copie con le stesse dimensioni, allineate all'originale. Il tratteggio sulla foto mostra dove finiscono.", "Copies with the same size, aligned with the original. The dashed outlines show where they go."));
        let Some(q) = &mut self.repeat else { return };
        let count = |ui: &mut egui::Ui, n: &mut u32| {
            ui.horizontal(|ui| {
                if icon_only(ui, icons::MINUS, tr("Una in meno", "One less"), *n > 0).clicked() {
                    *n -= 1;
                }
                ui.add_sized([36.0, 30.0], egui::Label::new(RichText::new(n.to_string()).size(20.0).strong()));
                if icon_only(ui, icons::PLUS, tr("Una in più", "One more"), *n < 60).clicked() {
                    *n += 1;
                }
            });
        };
        for horizontal in [true, false] {
            card(ui, None, |ui| {
                ui.label(RichText::new(if horizontal { tr("Copie di fianco", "Copies alongside") } else { tr("File sopra o sotto", "Rows above or below") }).strong());
                let (n, step, back) = if horizontal { (&mut q.nx, &mut q.dx, &mut q.left) } else { (&mut q.ny, &mut q.dy, &mut q.up) };
                count(ui, n);
                ui.add_enabled_ui(*n > 0, |ui| {
                    ui.horizontal(|ui| {
                        for (v, l) in if horizontal { [(false, tr("a destra", "to the right")), (true, tr("a sinistra", "to the left"))] } else { [(false, tr("in basso", "below")), (true, tr("in alto", "above"))] } {
                            ui.selectable_value(back, v, l);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("Passo", "Spacing"));
                        metres(ui, step, 0.0..=100.0).on_hover_text(tr("Distanza tra lo stesso spigolo di due elementi vicini, non lo spazio vuoto in mezzo.", "Distance between the same edge of two neighbouring elements, not the gap between them."));
                    });
                });
            });
        }
        weak(ui, tr("Le copie fuori dalla foto e quelle sopra un elemento dello stesso tipo non vengono aggiunte.", "Copies outside the photo or on top of an element of the same type are not added."));
    }

    fn proposal_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        let w = ui.available_width();
        let l: Vec<Kind> = self.proposals.iter().flatten().filter(|q| q.score >= self.threshold && !q.removed).map(|q| q.item.kind).collect();
        title(ui, tr("Controlla le proposte", "Check the proposals"), tr("Fai clic sulla foto per togliere un elemento o rimetterlo. I bordi si correggono dopo averli aggiunti.", "Click the photo to remove an element or put it back. You can adjust the edges after adding them."));
        for k in Kind::ALL {
            let n = l.iter().filter(|x| **x == k).count();
            if n > 0 {
                let [r, g, b] = k.rgb();
                ui.horizontal(|ui| {
                    let (q, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                    style::paint_icon(ui.painter(), kind_icon(k), q, Color32::from_rgb(r, g, b));
                    ui.label(RichText::new(format!("{n} {}", if n == 1 { k.label() } else { k.plural() }.to_lowercase())).size(17.0));
                });
            }
        }
        if l.is_empty() {
            note(ui, p.info, tr("Nessun elemento con questa sicurezza: sposta il cursore verso destra.", "No elements this certain: move the slider to the right."));
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Quanti proporne", "How many to propose")).strong());
        ui.spacing_mut().slider_width = w - 12.0;
        let mut v = detect::MAX_SCORE + detect::MIN_SCORE - self.threshold;
        ui.add(egui::Slider::new(&mut v, detect::MIN_SCORE..=detect::MAX_SCORE).show_value(false));
        self.threshold = detect::MAX_SCORE + detect::MIN_SCORE - v;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Solo i più sicuri", "Only the surest")).size(13.0).color(p.weak));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(tr("Anche i dubbi", "Doubtful ones too")).size(13.0).color(p.weak)));
        });
    }

    fn item_list(&mut self, ui: &mut egui::Ui) {
        let Some(pl) = self.plane() else { return };
        let Some(d) = &self.doc else { return };
        if d.p.items.is_empty() {
            return;
        }
        let p = pal(ui);
        let mut pick = None;
        card(ui, None, |ui| {
            for (i, it) in d.p.items.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &it.name));
                if self.selected == Some(i) || resp.hovered() {
                    ui.painter().rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), CornerRadius::same(6), if self.selected == Some(i) { p.accent_soft } else { p.card_border });
                }
                let [r, g, b] = it.kind.rgb();
                style::paint_icon(ui.painter(), kind_icon(it.kind), egui::Rect::from_center_size(rect.left_center() + Vec2::new(8.0, 0.0), Vec2::splat(17.0)), Color32::from_rgb(r, g, b));
                let v = d.p.measure(&pl, it).map_or("–".into(), |m| export::short(it, &m));
                let vg = ui.painter().layout_no_wrap(v, egui::FontId::proportional(13.5), p.weak);
                let vx = rect.right() - vg.size().x;
                let clip = egui::Rect::from_min_max(rect.min, egui::pos2(vx - 6.0, rect.max.y));
                ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).text(rect.left_center() + Vec2::new(24.0, 0.0), egui::Align2::LEFT_CENTER, &it.name, egui::FontId::proportional(14.0), p.text);
                ui.painter().galley(egui::pos2(vx, rect.center().y - vg.size().y / 2.0), vg, p.weak);
                if resp.clicked() {
                    pick = Some(i);
                }
            }
        });
        if pick.is_some() {
            self.selected = pick;
            self.tool = Tool::Select;
            self.draft.clear();
        }
    }

    fn results_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        let Some(pl) = self.plane() else { return };
        ui.label(RichText::new(tr("Risultati", "Results")).size(20.0).strong());
        {
            let Some(d) = &mut self.doc else { return };
            let t = d.p.totals(&pl);
            {
                ui.label(RichText::new(tr("Superficie netta", "Net area")).color(p.weak));
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 66.0), egui::Sense::hover());
                ui.painter().text(r.center() - Vec2::new(0.0, 12.0), egui::Align2::CENTER_CENTER, format!("{} m²", num(t.net, 2)), egui::FontId::proportional(38.0), p.text);
                style::quota(ui.painter(), egui::pos2(r.left() + 5.0, r.bottom() - 10.0), egui::pos2(r.right() - 5.0, r.bottom() - 10.0), p.accent, false, [true; 2]);
                let row = |ui: &mut egui::Ui, k: String, v: f64| {
                    ui.horizontal(|ui| {
                        ui.label(k);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(format!("{} m²", num(v, 2))));
                    });
                };
                row(ui, tr("Superficie lorda", "Gross area").into(), t.gross);
                row(ui, tr("Aperture detratte", "Openings deducted").into(), t.deducted);
                if t.deducted != t.openings {
                    row(ui, tr("Aperture totali", "All openings").into(), t.openings);
                }
                if t.reveals > 0.0 {
                    row(ui, tr("Spallette", "Reveals").into(), t.reveals);
                }
            }
            if t.gross == 0.0 {
                note(ui, p.warn, tr("Manca la facciata: disegnala per avere la superficie netta.", "There is no facade yet: draw it to get the net area."));
            }
            if t.outside > 0 && t.gross > 0.0 {
                note(ui, p.warn, &format!("{} {}", t.outside, if t.outside == 1 { tr("apertura è fuori dalla facciata, ma viene detratta lo stesso.", "opening is outside the facade but is still deducted.") } else { tr("aperture sono fuori dalla facciata, ma vengono detratte lo stesso.", "openings are outside the facade but are still deducted.") }));
            }
            if !pl.two_directions {
                note(ui, p.warn, tr("Le misure note sono in una sola direzione: altezze o larghezze sono stimate.", "The known lengths are in one direction only: heights or widths are estimated."));
            }
            card(ui, None, |ui| {
                ui.label(tr("Detrai solo le aperture da", "Only deduct openings from"));
                number(ui, &mut d.p.min_opening, 0.0..=100.0, " m²").on_hover_text(tr("Vuoto per pieno: le aperture più piccole restano nel computo. Con 0 si detraggono tutte.", "Smaller openings stay in the count. With 0 all of them are deducted."));
                ui.label(tr("Profondità delle spallette", "Depth of the reveals"));
                metres(ui, &mut d.p.reveal, 0.0..=3.0).on_hover_text(tr("Lati e architrave delle aperture detratte. Con 0 non si contano.", "Sides and lintel of the deducted openings. With 0 they are not counted."));
                ui.add_space(4.0);
                for (k, n, a) in &t.by_kind {
                    let [r, g, b] = k.rgb();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("■").color(Color32::from_rgb(r, g, b)));
                        ui.label(format!("{} ({n})", k.plural()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(format!("{} m²", num(*a, 2))));
                    });
                }
            });
        }
        ui.add_space(4.0);
        self.building(ui);
        ui.add_space(4.0);
        self.item_list(ui);
    }

    /// Totali di tutti i prospetti, computo e dati per il PDF.
    fn building(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        let Some(w) = self.work() else { return };
        let t = w.totals();
        let each: Vec<(String, Totals)> = w.parts.iter().map(|x| (x.p.name.clone(), x.p.totals(&x.plane))).collect();
        let Some(d) = &mut self.doc else { return };
        let missing = d.sheets.len() - each.len();
        if d.sheets.len() > 1 {
            card(ui, None, |ui| {
                ui.label(RichText::new(tr("Tutto l'edificio", "Whole building")).strong());
                let line = |ui: &mut egui::Ui, k: &str, v: f64, strong: bool| {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let f = |t: String| if strong { RichText::new(t).strong() } else { RichText::new(t) };
                            ui.label(f(format!("{} m²", num(v, 2))));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(f(k.into())).truncate()));
                        });
                    });
                };
                for (n, t) in &each {
                    line(ui, n, t.net, false);
                }
                line(ui, tr("Superficie netta totale", "Total net area"), t.net, true);
                if missing > 0 {
                    note(ui, p.warn, &if missing == 1 { tr("Un prospetto è ancora da misurare e non è nei totali.", "One elevation is still to be measured and is not in the totals.").to_string() } else { format!("{missing} {}", tr("prospetti sono ancora da misurare e non sono nei totali.", "elevations are still to be measured and are not in the totals.")) });
                }
            });
        }
        card(ui, None, |ui| {
            ui.label(RichText::new(tr("Computo", "Cost estimate")).strong());
            if d.info.costs.is_empty() {
                weak(ui, tr("Aggiungi una lavorazione e scrivi il tuo prezzo: le quantità arrivano dalle misure.", "Add a job and type your own price: the quantities come from the measurements."));
            }
            let (rows, sum) = export::bill(&d.info, &t);
            let mut remove = None;
            for (i, (c, (q, a))) in d.info.costs.iter_mut().zip(rows).enumerate() {
                ui.push_id(("voce", i), |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(ui.available_width() - 60.0).margin(Margin::symmetric(8, 6)));
                        if icon_only(ui, icons::CLOSE, tr("Togli la voce", "Remove the item"), true).clicked() {
                            remove = Some(i);
                        }
                    });
                    egui::ComboBox::from_id_salt("base").selected_text(c.basis.label()).width(ui.available_width() - 12.0).show_ui(ui, |ui| {
                        for b in Basis::ALL {
                            ui.selectable_value(&mut c.basis, b, b.label());
                        }
                    });
                    ui.horizontal(|ui| {
                        number(ui, &mut c.price, 0.0..=1e6, if c.basis.unit() == "m²" { "€/m²" } else if c.basis.unit() == "m" { "€/m" } else { tr("€ l'una", "€ each") });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(format!("€ {}", export::money(a))).strong()));
                    });
                    weak(ui, format!("{} {}", num(q, 2), c.basis.unit()));
                    ui.separator();
                });
            }
            if let Some(i) = remove {
                d.info.costs.remove(i);
            }
            if !d.info.costs.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Totale", "Total")).strong().size(17.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(format!("€ {}", export::money(sum))).strong().size(17.0)));
                });
            }
            let b = icon_button(ui, icons::PLUS, tr("Aggiungi una voce", "Add an item"), false, true, ui.available_width());
            egui::Popup::menu(&b).show(|ui| {
                for (n, basis, hint) in presets() {
                    if menu_item(ui, icons::TABLE, n, hint) {
                        d.info.costs.push(Cost { name: n.into(), basis, price: 0.0 });
                    }
                }
            });
        });
        let before = self.config.studio.clone();
        let studio = &mut self.config.studio;
        card(ui, None, |ui| {
            ui.label(RichText::new(tr("Intestazione del PDF", "PDF heading")).strong());
            let field = |ui: &mut egui::Ui, l: &str, v: &mut String| {
                ui.label(RichText::new(l).size(13.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
            };
            field(ui, tr("Titolo", "Title"), &mut d.info.title);
            field(ui, tr("Committente", "Client"), &mut d.info.client);
            field(ui, tr("Indirizzo dell'edificio", "Building address"), &mut d.info.address);
            ui.add_space(6.0);
            weak(ui, tr("Il tuo studio o la tua impresa: resta uguale in tutti i progetti.", "Your practice or company: it stays the same in every project."));
            field(ui, tr("Nome", "Name"), &mut studio.name);
            ui.label(RichText::new(tr("Indirizzo e recapiti", "Address and contacts")).size(13.0).color(p.weak));
            ui.add(egui::TextEdit::multiline(&mut studio.lines).desired_rows(2).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
            ui.horizontal(|ui| {
                if ui.button(if studio.logo.is_some() { tr("Cambia logo", "Change logo") } else { tr("Scegli il logo", "Choose a logo") }).clicked()
                    && let Some(f) = rfd::FileDialog::new().add_filter(tr("Immagini", "Images"), IMAGES).pick_file()
                {
                    studio.logo = Some(f);
                }
                if let Some(f) = studio.logo.clone() {
                    if ui.button(tr("Togli", "Remove")).clicked() {
                        studio.logo = None;
                    }
                    if f.is_file() {
                        ui.add(egui::Label::new(RichText::new(f.file_name().unwrap_or_default().to_string_lossy()).color(p.weak)).truncate());
                    } else {
                        ui.label(RichText::new(tr("File non trovato", "File not found")).color(p.warn));
                    }
                }
            });
        });
        if self.config.studio != before {
            self.config.save();
        }
    }

    fn export_menu(&mut self, ui: &mut egui::Ui) {
        let Some(pl) = self.plane() else { return };
        let Some(d) = &self.doc else { return };
        let Some(w) = self.work() else { return };
        let save = |ext: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| {
            save_dialog(&d.info.title, ext, &ext.to_uppercase()).map(|f| make().and_then(|b| std::fs::write(&f, b).map_err(|e| e.to_string())).map(|_| format!("{} {}", tr("Salvato:", "Saved:"), f.display())))
        };
        let mut out: Option<Result<String, String>> = None;
        if menu_item(ui, icons::SHEET, "PDF", tr("foto, disegno in scala, computo", "photo, scale drawing, costs")) {
            out = save("pdf", &|| export::pdf(&w));
        }
        if menu_item(ui, icons::DRAWING, "DXF", tr("per AutoCAD, in metri", "for AutoCAD, in metres")) {
            out = save("dxf", &|| Ok(export::dxf(&w).into_bytes()));
        }
        if menu_item(ui, icons::TABLE, "CSV", tr("tabella per Excel", "table for Excel")) {
            out = save("csv", &|| Ok(export::csv(&w).into_bytes()));
        }
        if menu_item(ui, icons::GALLERY, "PNG", tr("foto raddrizzata", "straightened photo"))
            && let Some(e) = rectify::items_extent(&d.p, &pl)
            && let Some(f) = save_dialog(&if d.sheets.len() > 1 { format!("{} - {}", d.info.title, d.p.name) } else { d.info.title.clone() }, "png", "PNG")
        {
            let r = rectify::render(&d.photo.rgb, &d.p, &pl, e, 6000);
            // Il lato in metri serve per mettere in scala l'immagine nel CAD.
            let w = num(r.img.width() as f64 * r.mpp, 3);
            out = Some(r.img.save(&f).map(|_| format!("{} {w} m", tr("Fotopiano salvato. Larghezza reale dell'immagine:", "Photoplan saved. Real width of the image:"))).map_err(|e| e.to_string()));
        }
        if let Some(r) = out {
            self.result(r);
        }
    }
}

/// Lavorazioni pronte: si sceglie la quantità giusta, il prezzo resta da scrivere.
fn presets() -> [(&'static str, Basis, &'static str); 6] {
    [
        (tr("Ponteggio", "Scaffolding"), Basis::Gross, tr("lorda", "gross")),
        (tr("Intonaco", "Render"), Basis::NetReveals, tr("netta + spallette", "net + reveals")),
        (tr("Pittura", "Paint"), Basis::NetReveals, tr("netta + spallette", "net + reveals")),
        (tr("Cappotto", "Insulation"), Basis::Net, tr("netta", "net")),
        (tr("Infissi", "Window frames"), Basis::Openings, tr("area aperture", "openings")),
        (tr("Altra voce", "Other item"), Basis::Net, tr("netta", "net")),
    ]
}

fn kind_icon(k: Kind) -> icons::Icon {
    match k {
        Kind::Facade => icons::K_FACADE,
        Kind::Window => icons::K_WINDOW,
        Kind::Door => icons::K_DOOR,
        Kind::Opening => icons::K_OPENING,
        Kind::Balcony => icons::K_BALCONY,
        Kind::Detail => icons::K_DETAIL,
    }
}

fn kind_short(k: Kind) -> &'static str {
    match k {
        Kind::Opening => tr("Apertura", "Opening"),
        Kind::Detail => tr("Altro", "Other"),
        _ => k.label(),
    }
}
