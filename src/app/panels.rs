//! Pagina iniziale, barra degli strumenti e comandi di ogni passo.

use super::*;
use crate::export;
use crate::geom::{FocalSource, dist};
use crate::i18n::{num, parse};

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
    pub(super) fn photo_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.set_max_width(820.0);
        ui.label(RichText::new(tr("Misura una facciata da una foto", "Measure a facade from a photo")).size(26.0));
        weak(ui, tr("Scegli la foto, indica un rettangolo sulla facciata e scrivi una o due misure prese sul posto: BoxMisura calcola tutte le altre.", "Pick a photo, mark a rectangle on the facade and type one or two lengths taken on site: BoxMisura works out all the others."));
        ui.add_space(12.0);
        card(ui, None, |ui| {
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, tr("Apri foto o progetto", "Open photo or project"), true, 220.0).clicked() {
                    self.choose_file(&ctx);
                }
                if ui.add(egui::Button::new(tr("Prova con un esempio", "Try an example")).min_size(Vec2::new(170.0, 42.0))).clicked() {
                    self.request(&ctx, Pending::Example);
                }
            });
            weak(ui, tr("Puoi anche trascinare il file in questa finestra. I progetti salvati dall'app Android si aprono qui.", "You can also drop the file onto this window. Projects saved by the Android app open here."));
        });
        if let Some(d) = &mut self.doc {
            ui.add_space(8.0);
            card(ui, None, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Nome del progetto", "Project name"));
                    ui.add(egui::TextEdit::singleline(&mut d.p.name).desired_width(320.0));
                });
                let f = d.p.focal35.map_or(tr("focale non indicata nella foto", "focal length not in the photo").to_string(), |f| format!("{} {f:.0} mm", tr("focale equivalente", "equivalent focal length")));
                weak(ui, format!("{} × {} px, {f}", d.p.width, d.p.height));
            });
            ui.add_space(4.0);
            if ui.button(tr("Continua", "Continue")).clicked() {
                self.go(Step::Plane);
            }
        }
        ui.add_space(14.0);
        ui.label(RichText::new(tr("Per una foto che si misura bene", "For a photo that measures well")).size(19.0));
        ui.add_space(4.0);
        card(ui, None, |ui| {
            for t in [
                tr("Mettiti il più possibile di fronte, senza tagliare gli angoli dell'edificio.", "Stand as square-on as you can, without cropping the building's corners."),
                tr("Usa l'obiettivo normale del telefono, non il grandangolo 0,5x.", "Use the phone's normal lens, not the 0.5x ultra-wide."),
                tr("Prendi almeno due misure sul posto, una orizzontale e una verticale: più sono lunghe, meglio è.", "Take at least two lengths on site, one horizontal and one vertical: the longer, the better."),
                tr("Segna anche la distanza da cui scatti: serve per correggere balconi e parti sporgenti.", "Note how far away you stand too: it corrects balconies and projecting parts."),
            ] {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("•").color(pal(ui).accent));
                    ui.add(egui::Label::new(t).wrap());
                });
            }
        });
    }

    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        egui::Frame::new().fill(p.sidebar).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (u, r, dirty) = self.doc.as_ref().map_or((false, false, false), |d| (!d.undo.is_empty() || d.p != d.last, !d.redo.is_empty(), d.dirty()));
                if ui.selectable_label(!self.flat_view, tr("Foto", "Photo")).clicked() {
                    self.flat_view = false;
                }
                let can = self.step > Step::Scale;
                if ui.add_enabled(can, egui::Button::selectable(self.flat_view, tr("Raddrizzata", "Straightened"))).on_hover_text(tr("La facciata vista di fronte", "The facade seen square-on")).clicked() {
                    self.flat_view = true;
                }
                ui.separator();
                if ui.button("−").on_hover_text(tr("Riduci", "Zoom out")).clicked() {
                    self.zoom_by(0.8);
                }
                if ui.button("+").on_hover_text(tr("Ingrandisci (anche con la rotellina)", "Zoom in (or use the wheel)")).clicked() {
                    self.zoom_by(1.25);
                }
                if ui.button(tr("Adatta", "Fit")).clicked() {
                    self.views[usize::from(self.flat_view)] = FIT;
                }
                ui.separator();
                if ui.add_enabled(u, egui::Button::new("↩")).on_hover_text(tr("Annulla (Ctrl+Z)", "Undo (Ctrl+Z)")).clicked() {
                    self.undo(true);
                }
                if ui.add_enabled(r, egui::Button::new("↪")).on_hover_text(tr("Ripeti (Ctrl+Y)", "Redo (Ctrl+Y)")).clicked() {
                    self.undo(false);
                }
                if ui.add_enabled(dirty, egui::Button::new(tr("Salva", "Save"))).on_hover_text("Ctrl+S").clicked() {
                    self.save(false);
                }
                self.status_line(ui);
            });
        });
    }

    pub(super) fn panel(&mut self, ui: &mut egui::Ui) {
        match self.step {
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
        ui.add_space(6.0);
        if primary_button(ui, tr("Continua", "Continue"), done, 320.0).clicked() {
            self.go(Step::Scale);
        }
        if done && ui.button(tr("Ricomincia i 4 angoli", "Redo the 4 corners")).clicked() && let Some(d) = &mut self.doc {
            d.p.plane = None;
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
        let drawing = self.tool == Tool::Reference;
        let text = if drawing { tr("Fai clic sui due estremi…", "Click the two ends…") } else { tr("Aggiungi una misura", "Add a length") };
        let full = drawing || self.doc.as_ref().is_some_and(|d| d.p.refs.is_empty());
        let clicked = if full { primary_button(ui, text, true, 320.0).clicked() } else { ui.button(text).clicked() };
        if clicked {
            self.tool = if drawing { Tool::Select } else { Tool::Reference };
            self.draft.clear();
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
        ui.add_space(6.0);
        if primary_button(ui, tr("Continua", "Continue"), self.enabled(Step::Items), 320.0).clicked() {
            self.go(Step::Items);
        }
    }

    fn items_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        title(ui, tr("Disegna gli elementi", "Draw the elements"), tr("Parti dalla facciata, poi finestre, porte e balconi. Per un rettangolo bastano due angoli opposti.", "Start with the facade, then windows, doors and balconies. A rectangle needs just two opposite corners."));
        card(ui, None, |ui| {
            ui.horizontal_wrapped(|ui| {
                for k in Kind::ALL {
                    let [r, g, b] = k.rgb();
                    let on = self.kind == k && matches!(self.tool, Tool::Draw(s) if s != ShapeKind::Line);
                    let text = RichText::new(k.label()).size(14.0);
                    let b = egui::Button::new(text).stroke(Stroke::new(if on { 2.0 } else { 1.0 }, Color32::from_rgb(r, g, b).gamma_multiply(if on { 1.0 } else { 0.55 }))).fill(if on { Color32::from_rgb(r, g, b).gamma_multiply(0.28) } else { Color32::TRANSPARENT });
                    if ui.add(b).clicked() {
                        self.kind = k;
                        if !matches!(self.tool, Tool::Draw(ShapeKind::Rect | ShapeKind::Poly)) {
                            self.tool = Tool::Draw(ShapeKind::Rect);
                        }
                        self.draft.clear();
                        self.selected = None;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (t, l) in [
                    (Tool::Select, tr("Scegli e sposta", "Select and move")),
                    (Tool::Draw(ShapeKind::Rect), tr("Rettangolo", "Rectangle")),
                    (Tool::Draw(ShapeKind::Poly), tr("Poligono", "Polygon")),
                    (Tool::Draw(ShapeKind::Line), tr("Distanza", "Distance")),
                ] {
                    if ui.selectable_label(self.tool == t, l).clicked() {
                        self.tool = t;
                        self.draft.clear();
                    }
                }
            });
            weak(ui, match self.tool {
                Tool::Draw(ShapeKind::Poly) => tr("Fai clic su ogni vertice; chiudi tornando sul primo o con Invio.", "Click each vertex; close on the first one or press Enter."),
                Tool::Draw(ShapeKind::Line) => tr("Fai clic sui due estremi.", "Click the two ends."),
                Tool::Draw(_) => tr("Fai clic su due angoli opposti.", "Click two opposite corners."),
                _ => tr("Fai clic su un elemento per modificarlo, trascinalo per spostarlo.", "Click an element to edit it, drag it to move it."),
            });
        });
        ui.add_space(4.0);
        let plane = self.plane();
        let mut action = 0;
        if let (Some(i), Some(d)) = (self.selected, &mut self.doc) && i < d.p.items.len() {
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
                    if ui.button(RichText::new(tr("Elimina", "Delete")).color(p.crit)).on_hover_text(tr("Canc", "Del")).clicked() {
                        action = 2;
                    }
                });
            });
        }
        match action {
            1 => self.duplicate(),
            2 => self.delete_selected(),
            _ => {}
        }
        self.item_list(ui);
        ui.add_space(6.0);
        if primary_button(ui, tr("Vedi i risultati", "See the results"), self.enabled(Step::Results), 320.0).clicked() {
            self.go(Step::Results);
        }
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
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), egui::Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &it.name));
                if self.selected == Some(i) || resp.hovered() {
                    ui.painter().rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), CornerRadius::same(6), if self.selected == Some(i) { p.accent_soft } else { p.card_border });
                }
                let [r, g, b] = it.kind.rgb();
                ui.painter().circle_filled(rect.left_center() + Vec2::new(6.0, 0.0), 5.0, Color32::from_rgb(r, g, b));
                let v = d.p.measure(&pl, it).map_or("–".into(), |m| export::short(it, &m));
                let vg = ui.painter().layout_no_wrap(v, egui::FontId::proportional(13.5), p.weak);
                let vx = rect.right() - vg.size().x;
                let clip = egui::Rect::from_min_max(rect.min, egui::pos2(vx - 6.0, rect.max.y));
                ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).text(rect.left_center() + Vec2::new(18.0, 0.0), egui::Align2::LEFT_CENTER, &it.name, egui::FontId::proportional(14.0), p.text);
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
        let mut out: Option<Result<String, String>> = None;
        {
            let Some(d) = &mut self.doc else { return };
            let t = d.p.totals(&pl);
            card(ui, Some(p.accent), |ui| {
                ui.label(RichText::new(tr("Superficie netta", "Net area")).color(p.weak));
                ui.label(RichText::new(format!("{} m²", num(t.net, 2))).size(32.0).strong().color(p.accent));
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
            });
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
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Esporta", "Export")).size(17.0));
            let name = d.p.name.clone();
            let save = |ext: &str, label: &str, make: &mut dyn FnMut() -> Result<Vec<u8>, String>| {
                save_dialog(&name, ext, label).map(|f| {
                    make().and_then(|b| std::fs::write(&f, b).map_err(|e| e.to_string())).map(|_| format!("{} {}", tr("Salvato:", "Saved:"), f.display()))
                })
            };
            ui.horizontal_wrapped(|ui| {
                if ui.button("DXF").on_hover_text(tr("Per AutoCAD e simili, in metri, un layer per tipo", "For AutoCAD and similar, in metres, one layer per type")).clicked() {
                    out = save("dxf", "DXF", &mut || Ok(export::dxf(&d.p, &pl).into_bytes()));
                }
                if ui.button("PDF").on_hover_text(tr("Scheda con foto raddrizzata e tabella", "Sheet with straightened photo and table")).clicked() {
                    out = save("pdf", "PDF", &mut || export::pdf(&d.p, &pl, &d.photo));
                }
                if ui.button("CSV").on_hover_text(tr("Per Excel e LibreOffice", "For Excel and LibreOffice")).clicked() {
                    out = save("csv", "CSV", &mut || Ok(export::csv(&d.p, &pl).into_bytes()));
                }
                if ui.button("PNG").on_hover_text(tr("Fotopiano: la facciata raddrizzata", "Photoplan: the straightened facade")).clicked()
                    && let Some(e) = rectify::items_extent(&d.p, &pl)
                    && let Some(f) = save_dialog(&d.p.name, "png", "PNG")
                {
                    let r = rectify::render(&d.photo.rgb, &d.p, &pl, e, 6000);
                    // Il lato in metri serve per mettere in scala l'immagine nel CAD.
                    let w = num(r.img.width() as f64 * r.mpp, 3);
                    out = Some(r.img.save(&f).map(|_| format!("{} {w} m", tr("Fotopiano salvato. Larghezza reale dell'immagine:", "Photoplan saved. Real width of the image:"))).map_err(|e| e.to_string()));
                }
            });
        }
        if let Some(r) = out {
            self.result(r);
        }
        ui.add_space(4.0);
        self.item_list(ui);
    }
}
