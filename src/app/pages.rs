//! Pagina iniziale, guida e informazioni sull'autore.

use super::*;
use crate::icons::Icon;

const MAIL: &str = "info@marcosbox.com";
const REPO: &str = "https://github.com/marcogiannini/boxmisura";

/// Il prospetto quotato della pagina iniziale: mostra che cosa si ottiene dalla foto.
fn elevation(ui: &mut egui::Ui, width: f32) {
    let p = pal(ui);
    let k = (width - 60.0) / 12.0;
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 8.4 * k + 62.0), egui::Sense::hover());
    let o = r.min + Vec2::new(46.0, 12.0);
    let painter = ui.painter();
    let area = |x: f32, y: f32, w: f32, h: f32, kind: Kind, fill: f32| {
        let [r, g, b] = kind.rgb();
        let c = Color32::from_rgb(r, g, b);
        let q = egui::Rect::from_min_size(o + Vec2::new(x, y) * k, Vec2::new(w, h) * k);
        painter.rect(q, CornerRadius::ZERO, c.gamma_multiply(fill), Stroke::new(1.8, c), egui::StrokeKind::Middle);
    };
    area(0.0, 0.0, 12.0, 8.4, Kind::Facade, 0.1);
    for x in [1.2, 3.8, 7.0, 9.6] {
        area(x, 1.0, 1.2, 1.5, Kind::Window, 0.22);
    }
    for x in [1.2, 9.6] {
        area(x, 3.7, 1.2, 1.5, Kind::Window, 0.22);
        area(x, 6.3, 1.2, 1.2, Kind::Window, 0.22);
    }
    for x in [3.8, 7.0] {
        area(x, 3.4, 1.2, 2.1, Kind::Window, 0.22);
    }
    area(3.0, 4.6, 6.0, 0.95, Kind::Balcony, 0.22);
    area(5.1, 6.1, 1.8, 2.3, Kind::Door, 0.25);
    let (w, h) = (12.0 * k, 8.4 * k);
    let f = egui::FontId::proportional(15.0);
    style::quota(painter, o + Vec2::new(0.0, h + 20.0), o + Vec2::new(w, h + 20.0), p.accent, false, [true; 2]);
    painter.text(o + Vec2::new(w / 2.0, h + 36.0), egui::Align2::CENTER_CENTER, i18n::num(12.0, 2), f.clone(), p.text);
    style::quota(painter, o + Vec2::new(-18.0, 0.0), o + Vec2::new(-18.0, h), p.accent, false, [true; 2]);
    let g = painter.layout_no_wrap(i18n::num(8.4, 2), f, p.text);
    let at = o + Vec2::new(-28.0 - g.size().y / 2.0 - 4.0, h / 2.0 + g.size().x / 2.0);
    painter.add(egui::epaint::TextShape::new(at, g, p.text).with_angle(-std::f32::consts::FRAC_PI_2));
}

fn link(ui: &mut egui::Ui, icon: Icon, label: &str, value: &str) -> bool {
    let p = pal(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, value));
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, CornerRadius::same(10), p.accent_soft);
    }
    style::paint_icon(ui.painter(), icon, egui::Rect::from_center_size(r.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(22.0)), p.accent);
    ui.painter().text(r.left_center() + Vec2::new(52.0, -10.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.0), p.weak);
    ui.painter().text(r.left_center() + Vec2::new(52.0, 9.0), egui::Align2::LEFT_CENTER, value, egui::FontId::proportional(15.5), p.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn pal_of(ctx: &egui::Context) -> style::Palette {
    if ctx.global_style().visuals.dark_mode { style::DARK } else { style::LIGHT }
}

fn head(ui: &mut egui::Ui, t: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(t).strong().size(17.0));
}

impl App {
    pub(super) fn photo_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        let total = ui.available_width().min(1120.0);
        let art = (total * 0.44).clamp(280.0, 460.0);
        ui.add_space((ui.available_height() * 0.08).min(60.0));
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(total - art - 48.0);
                ui.add(egui::Label::new(RichText::new(tr("Fotografa una facciata, scrivi due misure e ottieni tutte le altre", "Photograph a facade, type two lengths and get all the others")).size(31.0).strong()).wrap());
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(tr("Finestre, porte e balconi li cerca il programma. Superfici e dimensioni si esportano in PDF, DXF e CSV.", "The program looks for windows, doors and balconies. Areas and sizes export to PDF, DXF and CSV.")).size(16.5).color(p.weak)).wrap());
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if icon_button(ui, icons::FOLDER, tr("Apri foto o progetto", "Open photo or project"), true, true, 230.0).clicked() {
                        self.choose_file(&ctx);
                    }
                    if icon_button(ui, icons::BUILDING, tr("Prova con un esempio", "Try an example"), false, true, 220.0).clicked() {
                        self.request(&ctx, Pending::Example);
                    }
                });
                weak(ui, tr("Puoi anche trascinare il file in questa finestra. I progetti salvati dall'app Android si aprono qui.", "You can also drop the file onto this window. Projects saved by the Android app open here."));
                if self.doc.is_some() {
                    ui.add_space(12.0);
                    self.current_project(ui);
                }
                ui.add_space(18.0);
                ui.label(RichText::new(tr("Per una foto che si misura bene", "For a photo that measures well")).size(18.0).strong());
                for (i, t) in [
                    (icons::CAMERA, tr("Mettiti il più possibile di fronte, senza tagliare gli angoli dell'edificio, con l'obiettivo normale e non il grandangolo.", "Stand as square-on as you can, without cropping the building's corners, with the normal lens and not the wide-angle one.")),
                    (icons::LINE, tr("Prendi almeno due misure sul posto, una orizzontale e una verticale: più sono lunghe, meglio è.", "Take at least two lengths on site, one horizontal and one vertical: the longer, the better.")),
                    (icons::K_BALCONY, tr("Segna anche la distanza da cui scatti: serve per correggere balconi e parti sporgenti.", "Note how far away you stand too: it corrects balconies and projecting parts.")),
                ] {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                        style::paint_icon(ui.painter(), i, r.shrink(1.0), p.accent);
                        ui.add(egui::Label::new(RichText::new(t).color(p.weak)).wrap());
                    });
                }
            });
            ui.add_space(40.0);
            ui.vertical(|ui| elevation(ui, art));
        });
    }

    fn current_project(&mut self, ui: &mut egui::Ui) {
        let mut go = false;
        if let Some(d) = &mut self.doc {
            card(ui, None, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Progetto aperto", "Open project"));
                    ui.add(egui::TextEdit::singleline(&mut d.info.title).desired_width(240.0).margin(Margin::symmetric(8, 6)));
                    go = ui.button(tr("Continua", "Continue")).clicked();
                });
                let f = d.p.focal35.map_or(tr("focale non indicata nella foto", "focal length not in the photo").to_string(), |f| format!("{} {f:.0} mm", tr("focale equivalente", "equivalent focal length")));
                let n = d.sheets.len();
                let sheets = if n > 1 { format!("{n} {}, ", tr("prospetti", "elevations")) } else { String::new() };
                weak(ui, format!("{sheets}{} × {} px, {f}", d.p.width, d.p.height));
            });
        }
        if go {
            self.go(Step::Plane);
            self.resume();
        }
    }

    pub(super) fn info_page(&mut self, ctx: &egui::Context) {
        let Some(page) = self.page else { return };
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let r = egui::Modal::new(egui::Id::unique("informazioni")).frame(egui::Frame::new().fill(pal_of(ctx).card).corner_radius(CornerRadius::same(18)).inner_margin(Margin { left: 26, right: 18, top: 20, bottom: 18 })).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(if page == Page::Guide { tr("Come funziona", "How it works") } else { tr("Autore e informazioni", "Author and information") }).size(21.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_only(ui, icons::CLOSE, tr("Chiudi", "Close"), true).clicked() {
                        close = true;
                    }
                });
            });
            let h = (ctx.content_rect().height() - 160.0).min(600.0);
            egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).show(ui, |ui| {
                ui.set_width(544.0);
                if page == Page::Guide { guide(ui) } else { self.about(ui) }
            });
        });
        if close || r.should_close() {
            self.page = None;
        }
    }

    fn about(&self, ui: &mut egui::Ui) {
        let p = pal(ui);
        ui.horizontal(|ui| {
            show_image(ui, &self.mark, 84.0);
            ui.vertical(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new("BoxMisura").size(26.0).strong());
                ui.label(RichText::new(format!("{} {}", tr("Versione", "Version"), env!("CARGO_PKG_VERSION"))).color(p.weak));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(r) = show_image(ui, &self.logos[usize::from(self.config.light)], 170.0)
                    && r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("www.marcosbox.com").clicked()
                {
                    open_url("https://www.marcosbox.com");
                }
            });
        });
        head(ui, tr("Creato da Marco Giannini", "Created by Marco Giannini"));
        weak(ui, tr("BoxMisura è un progetto di Marco's Box, il blog su Linux, open source, sicurezza e privacy. Per domande, segnalazioni o suggerimenti scrivimi pure.", "BoxMisura is a project by Marco's Box, the blog about Linux, open source, security and privacy. For questions, bug reports or suggestions, feel free to write to me."));
        ui.add_space(4.0);
        if link(ui, icons::MAIL, "Email", MAIL) {
            // Senza un programma di posta l'indirizzo resta comunque negli appunti.
            ui.ctx().copy_text(MAIL.into());
            open_url(&format!("mailto:{MAIL}?subject=BoxMisura%20{}", env!("CARGO_PKG_VERSION")));
        }
        if link(ui, icons::GLOBE, tr("Sito", "Website"), "www.marcosbox.com") {
            open_url("https://www.marcosbox.com");
        }
        if link(ui, icons::CODE, tr("Codice sorgente", "Source code"), "github.com/marcogiannini/boxmisura") {
            open_url(REPO);
        }
        if link(ui, icons::HEART, tr("Sostieni il progetto", "Support the project"), "ko-fi.com/marcosbox") {
            open_url("https://ko-fi.com/marcosbox");
        }
        head(ui, "Privacy");
        weak(ui, tr("Il programma non usa internet. Foto, misure e riconoscimento degli elementi restano sul computer.", "The program does not use the internet. Photos, measurements and element recognition stay on the computer."));
        head(ui, tr("Precisione delle misure", "Measurement accuracy"));
        weak(ui, tr("Le misure ricavate da una foto sono indicative e dipendono dallo scatto e dalle lunghezze note. Per computi definitivi e pratiche, verificale sul posto.", "Measurements taken from a photo are approximate and depend on the shot and on the known lengths. For final quantities and official documents, check them on site."));
        head(ui, tr("Riconoscimento degli elementi", "Element recognition"));
        weak(ui, tr("Il modello è stato addestrato con CMP Facade Database (R. Tyleček e R. Šára, licenza CC BY-SA) e con le facciate di San Pietroburgo di Urban Research Lab (CC0), partendo da MobileNetV2 di timm (Apache 2.0).", "The model was trained on the CMP Facade Database (R. Tyleček and R. Šára, CC BY-SA licence) and on the Saint Petersburg facades by Urban Research Lab (CC0), starting from timm's MobileNetV2 (Apache 2.0)."));
        head(ui, tr("Licenza", "Licence"));
        weak(ui, tr("Il codice è libero, con licenza MIT. © 2026 Marco Giannini. Il modello di riconoscimento ha licenza CC BY-SA.", "The code is free software under the MIT licence. © 2026 Marco Giannini. The recognition model is licensed under CC BY-SA."));
        ui.add_space(6.0);
    }
}

fn guide(ui: &mut egui::Ui) {
    for (t, s) in [
        (tr("Piano", "Plane"), tr("Fai clic sui 4 angoli di qualcosa che nella realtà è un rettangolo: meglio l'intera facciata. Il programma raddrizza la prospettiva.", "Click the 4 corners of something that is a rectangle in reality: ideally the whole facade. The program straightens the perspective.")),
        (tr("Misure", "Lengths"), tr("Scrivi due lunghezze prese sul posto, una orizzontale e una verticale. Più sono lunghe, più il risultato è preciso.", "Type two lengths taken on site, one horizontal and one vertical. The longer they are, the more accurate the result.")),
        (tr("Elementi", "Elements"), tr("Premi «Trova gli elementi»: il programma propone finestre, porte e balconi. Togli quelli sbagliati con un clic, poi aggiungi a mano quello che manca.", "Press “Find elements”: the program proposes windows, doors and balconies. Remove wrong ones with a click, then add by hand what is missing.")),
        (tr("Risultati", "Results"), tr("Superficie lorda, aperture e superficie netta. Puoi non detrarre le aperture piccole (vuoto per pieno) ed esportare in PDF, DXF, CSV e PNG.", "Gross area, openings and net area. You can leave small openings in the count, and export to PDF, DXF, CSV and PNG.")),
        (tr("Balconi e parti sporgenti", "Balconies and projecting parts"), tr("Ciò che sporge appare più grande del vero. Scegli l'elemento, scrivi di quanto sporge e la distanza da cui hai scattato: il programma corregge la misura.", "Anything that stands out looks larger than it is. Select the element, type how far it projects and the distance you shot from: the program corrects the size.")),
        (tr("Più prospetti", "More elevations"), tr("Un edificio ha più lati: aggiungi una foto per ciascuno. Si scelgono dal menu in cima ai comandi, rinominarli o aggiungerne altri. I totali si sommano.", "A building has several sides: add a photo for each one. Use the menu above the controls to choose, rename or add them. The totals are summed.")),
        (tr("Finestre tutte uguali", "Identical windows"), tr("Disegnane una, premi «Ripeti in fila» e scegli quante copie vuoi di fianco e sopra o sotto, con il passo in metri.", "Draw one, press “Repeat in rows” and choose how many copies you want alongside, above or below, with the spacing in metres.")),
        (tr("Computo e PDF", "Costs and PDF"), tr("Nei risultati aggiungi le lavorazioni con i tuoi prezzi: le quantità arrivano dalle misure, spallette comprese. Il PDF contiene foto, disegno quotato in scala, tabelle e computo, con il nome e il logo del tuo studio.", "In the results, add the jobs with your own prices: the quantities come from the measurements, reveals included. The PDF has the photo, a dimensioned scale drawing, tables and costs, with your practice name and logo.")),
        (tr("Mouse e tastiera", "Mouse and keyboard"), tr("Rotellina per ingrandire, trascina lo sfondo per spostarti. Ctrl+Z annulla, Ctrl+D duplica, Canc elimina, Ctrl+S salva.", "Wheel to zoom, drag the background to move. Ctrl+Z undoes, Ctrl+D duplicates, Del deletes, Ctrl+S saves.")),
    ] {
        head(ui, t);
        weak(ui, s);
    }
    ui.add_space(6.0);
}
