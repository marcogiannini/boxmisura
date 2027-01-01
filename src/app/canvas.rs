//! La foto (o il fotopiano) con gli elementi disegnati sopra, e i gesti del mouse.

use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::*;
use crate::export::short;
use crate::geom::{self, Lens};

const HANDLE: f32 = 6.5;
const REACH: f32 = 14.0;
pub(super) const REF_COLOR: Color32 = Color32::from_rgb(0xff, 0x5c, 0x8a);
pub(super) const PLANE_COLOR: Color32 = Color32::from_rgb(0xff, 0x8a, 0x1f);

/// Conversioni tra foto, piano e schermo per l'inquadratura corrente.
pub(super) struct Map {
    rect: Rect,
    view: View,
    flat: bool,
    plane: Option<Plane>,
    lens: Lens,
    curved: bool,
}

impl Map {
    fn screen(&self, p: P) -> Option<Pos2> {
        let q = if self.flat { self.plane.as_ref()?.to_metric(p)? } else { p };
        Some(self.content_to_screen(q))
    }
    fn content_to_screen(&self, q: P) -> Pos2 {
        let c = self.rect.center();
        pos2(c.x + ((q[0] - self.view.center[0]) * self.view.zoom) as f32, c.y + ((q[1] - self.view.center[1]) * self.view.zoom) as f32)
    }
    fn content(&self, s: Pos2) -> P {
        let d = s - self.rect.center();
        [self.view.center[0] + d.x as f64 / self.view.zoom, self.view.center[1] + d.y as f64 / self.view.zoom]
    }
    /// Dallo schermo ai pixel della foto.
    fn photo(&self, s: Pos2) -> Option<P> {
        let c = self.content(s);
        if self.flat { self.plane.as_ref()?.to_photo(c) } else { Some(c) }
    }
    /// Lato tra due punti: con la distorsione corretta, sulla foto è leggermente curvo.
    fn edge(&self, a: P, b: P, out: &mut Vec<Pos2>) {
        if self.curved && !self.flat {
            let (u, v) = (self.lens.undistort(a), self.lens.undistort(b));
            for i in 0..12 {
                let t = i as f64 / 12.0;
                if let Some(q) = self.lens.distort([u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t]) {
                    out.push(self.content_to_screen(q));
                }
            }
        } else {
            out.extend(self.screen(a));
        }
    }
    fn line(&self, pts: &[P], close: bool) -> Vec<Pos2> {
        let mut out = vec![];
        for w in pts.windows(2) {
            self.edge(w[0], w[1], &mut out);
        }
        if let (Some(l), Some(f)) = (pts.last(), pts.first()) {
            if close {
                self.edge(*l, *f, &mut out);
            } else {
                out.extend(self.screen(*l));
            }
        }
        out
    }
}

fn handle(painter: &egui::Painter, p: Pos2, c: Color32, big: bool) {
    let r = if big { HANDLE + 2.0 } else { HANDLE };
    painter.circle(p, r, Color32::from_black_alpha(120), Stroke::new(4.0, Color32::from_black_alpha(140)));
    painter.circle_stroke(p, r, Stroke::new(2.2, c));
    painter.circle_filled(p, 1.6, Color32::WHITE);
}

fn tag(painter: &egui::Painter, at: Pos2, text: &str, c: Color32) {
    let g = painter.layout_no_wrap(text.into(), FontId::proportional(13.0), Color32::WHITE);
    let r = Rect::from_center_size(at, g.size() + vec2(12.0, 6.0));
    painter.rect(r, CornerRadius::same(6), Color32::from_black_alpha(205), Stroke::new(1.0, c), StrokeKind::Inside);
    painter.galley(r.min + vec2(6.0, 3.0), g, Color32::WHITE);
}

/// Rettangolo parallelo agli assi della facciata, dati due vertici opposti (in metri).
pub(super) fn rect_from(pl: &Plane, a: P, b: P) -> Option<Vec<P>> {
    let (x0, x1, y0, y1) = (a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1]));
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].iter().map(|m| pl.to_photo(*m)).collect()
}

impl App {
    pub(super) fn finish_poly(&mut self) {
        if self.tool == Tool::Draw(ShapeKind::Poly) && self.draft.len() >= 3 {
            let pts = std::mem::take(&mut self.draft);
            self.add_item(ShapeKind::Poly, pts);
        }
    }

    fn add_item(&mut self, shape: ShapeKind, pts: Vec<P>) {
        let kind = self.kind;
        let Some(d) = &mut self.doc else { return };
        let name = d.p.next_name(kind, shape);
        d.p.items.push(project::Item { kind, name, shape, pts, depth: 0.0 });
        self.selected = Some(d.p.items.len() - 1);
        // Dopo la facciata di solito si passa alle finestre.
        if kind == Kind::Facade && shape != ShapeKind::Line {
            self.kind = Kind::Window;
            self.tool = Tool::Draw(ShapeKind::Rect);
        }
    }

    fn drawing(&self) -> bool {
        if self.proposals.is_some() || self.search.is_some() {
            return false;
        }
        match self.step {
            Step::Plane => self.doc.as_ref().is_some_and(|d| d.p.plane.is_none()),
            Step::Scale | Step::Items => self.tool != Tool::Select,
            _ => false,
        }
    }

    fn place(&mut self, s: Pos2, map: &Map) {
        let Some(mut q) = map.photo(s) else { return };
        let Some(d) = &mut self.doc else { return };
        q = [q[0].clamp(0.0, d.p.width as f64), q[1].clamp(0.0, d.p.height as f64)];
        match (self.step, self.tool) {
            (Step::Plane, _) => {
                self.draft.push(q);
                if self.draft.len() == 4 {
                    let quad = geom::order_quad([self.draft[0], self.draft[1], self.draft[2], self.draft[3]]);
                    self.draft.clear();
                    if geom::is_convex(&quad) {
                        d.p.plane = Some(quad);
                    } else {
                        self.notify(false, tr("I quattro punti non formano un rettangolo in prospettiva: riprova.", "The four points don't form a rectangle in perspective: try again."));
                    }
                }
            }
            (Step::Scale, Tool::Reference) => {
                self.draft.push(q);
                if self.draft.len() == 2 {
                    let (a, b) = (self.draft[0], self.draft[1]);
                    self.draft.clear();
                    if geom::dist(a, b) > 2.0 {
                        d.p.refs.push(project::Ref { a, b, len: 0.0 });
                        self.focus_ref = Some(d.p.refs.len() - 1);
                        self.tool = Tool::Select;
                    }
                }
            }
            (Step::Items, Tool::Draw(shape)) => {
                if shape == ShapeKind::Poly && self.draft.len() >= 3 && map.screen(self.draft[0]).is_some_and(|f| f.distance(s) < REACH) {
                    return self.finish_poly();
                }
                self.draft.push(q);
                if shape != ShapeKind::Poly && self.draft.len() == 2 {
                    let (a, b) = (self.draft[0], self.draft[1]);
                    if map.screen(a).zip(map.screen(b)).is_some_and(|(a, b)| a.distance(b) < 4.0) {
                        self.draft.pop();
                        return;
                    }
                    self.draft.clear();
                    let pts = if shape == ShapeKind::Line {
                        Some(vec![a, b])
                    } else {
                        map.plane.as_ref().and_then(|pl| rect_from(pl, pl.to_metric(a)?, pl.to_metric(b)?))
                    };
                    if let Some(pts) = pts {
                        self.add_item(shape, pts);
                    }
                }
            }
            _ => {}
        }
    }

    /// Cosa c'è sotto il puntatore da poter trascinare.
    fn grab_at(&self, s: Pos2, map: &Map) -> Option<(Drag, Pos2)> {
        if self.proposals.is_some() || self.search.is_some() {
            return None;
        }
        let d = self.doc.as_ref()?;
        let near = |p: P| map.screen(p).filter(|q| q.distance(s) < REACH);
        match self.step {
            Step::Plane => d.p.plane?.iter().enumerate().filter_map(|(i, p)| Some((Drag::Corner(i), near(*p)?))).min_by(|a, b| a.1.distance(s).total_cmp(&b.1.distance(s))),
            Step::Scale => d.p.refs.iter().enumerate().flat_map(|(i, r)| [(Drag::RefEnd(i, false), near(r.a)), (Drag::RefEnd(i, true), near(r.b))]).filter_map(|(g, p)| Some((g, p?))).min_by(|a, b| a.1.distance(s).total_cmp(&b.1.distance(s))),
            Step::Items => {
                let i = self.selected?;
                let it = d.p.items.get(i)?;
                if let Some(v) = it.pts.iter().enumerate().filter_map(|(k, p)| Some((Drag::Vertex(i, k), near(*p)?))).min_by(|a, b| a.1.distance(s).total_cmp(&b.1.distance(s))) {
                    return Some(v);
                }
                (self.item_at(s, map) == Some(i)).then_some((Drag::Move(i), s))
            }
            _ => None,
        }
    }

    /// L'elemento più piccolo sotto il puntatore: così una finestra vince sulla facciata.
    fn item_at(&self, s: Pos2, map: &Map) -> Option<usize> {
        let d = self.doc.as_ref()?;
        let c = [s.x as f64, s.y as f64];
        let mut best: Option<(usize, f64)> = None;
        for (i, it) in d.p.items.iter().enumerate() {
            let v: Vec<P> = map.line(&it.pts, it.shape != ShapeKind::Line).iter().map(|p| [p.x as f64, p.y as f64]).collect();
            if v.len() < 2 {
                continue;
            }
            let size = if it.shape == ShapeKind::Line {
                let (a, b) = (pos2(v[0][0] as f32, v[0][1] as f32), pos2(v[1][0] as f32, v[1][1] as f32));
                let t = ((s - a).dot(b - a) / (b - a).length_sq().max(1.0)).clamp(0.0, 1.0);
                if (a + (b - a) * t).distance(s) > 8.0 {
                    continue;
                }
                0.0
            } else if geom::contains(&v, c) {
                geom::area(&v)
            } else {
                continue;
            };
            if best.is_none_or(|b| size < b.1) {
                best = Some((i, size));
            }
        }
        best.map(|b| b.0)
    }

    /// Toglie o rimette la proposta sotto il puntatore: la più piccola, se sono più d'una.
    fn toggle_at(&mut self, s: Pos2, map: &Map) {
        let c = [s.x as f64, s.y as f64];
        let t = self.threshold;
        let hit = self.proposals.iter_mut().flatten().filter(|q| q.score >= t).filter_map(|q| {
            let v: Vec<P> = map.line(&q.item.pts, true).iter().map(|p| [p.x as f64, p.y as f64]).collect();
            (v.len() > 2 && geom::contains(&v, c)).then(|| (geom::area(&v), q))
        });
        if let Some((_, q)) = hit.min_by(|a, b| a.0.total_cmp(&b.0)) {
            q.removed = !q.removed;
        }
    }

    /// Proposte del riconoscimento: colorate quelle da aggiungere, solo un filo bianco per quelle tolte.
    fn draw_proposals(&self, painter: &egui::Painter, map: &Map) {
        for q in self.proposals.iter().flatten().filter(|q| q.score >= self.threshold) {
            let pts = map.line(&q.item.pts, true);
            if q.removed {
                painter.add(Shape::closed_line(pts, Stroke::new(1.0, Color32::from_white_alpha(150))));
                continue;
            }
            let [r, g, b] = q.item.kind.rgb();
            let c = Color32::from_rgb(r, g, b);
            if pts.len() == 4 {
                painter.add(Shape::convex_polygon(pts.clone(), c.gamma_multiply(0.25), Stroke::NONE));
            }
            painter.add(Shape::closed_line(pts.clone(), Stroke::new(4.2, Color32::from_black_alpha(100))));
            painter.add(Shape::closed_line(pts, Stroke::new(2.2, c)));
        }
    }

    fn drag_to(&mut self, s: Pos2, delta: Vec2, map: &Map) {
        let at = s + self.grab;
        let Some(drag) = self.drag else { return };
        if drag == Drag::Pan {
            let v = &mut self.views[usize::from(map.flat)];
            v.center[0] -= delta.x as f64 / v.zoom;
            v.center[1] -= delta.y as f64 / v.zoom;
            return;
        }
        let Some(q) = map.photo(at) else { return };
        let Some(d) = &mut self.doc else { return };
        match drag {
            Drag::Corner(i) => {
                if let Some(mut quad) = d.p.plane {
                    quad[i] = q;
                    if geom::is_convex(&quad) {
                        d.p.plane = Some(quad);
                    }
                }
            }
            Drag::RefEnd(i, b) => {
                if let Some(r) = d.p.refs.get_mut(i) {
                    *(if b { &mut r.b } else { &mut r.a }) = q;
                }
            }
            Drag::Vertex(i, k) => {
                let Some(it) = d.p.items.get_mut(i) else { return };
                if it.shape == ShapeKind::Rect {
                    let Some(pl) = &map.plane else { return };
                    let Some((o, m)) = pl.to_metric(it.pts[(k + 2) % 4]).zip(pl.to_metric(q)) else { return };
                    if (o[0] - m[0]).abs() < 0.01 || (o[1] - m[1]).abs() < 0.01 {
                        return;
                    }
                    if let Some(pts) = rect_from(pl, o, m) {
                        it.pts = pts;
                        // Se si supera il vertice opposto, si continua con quello giusto.
                        let n = (0..4).min_by(|&a, &b| geom::dist(it.pts[a], q).total_cmp(&geom::dist(it.pts[b], q))).unwrap_or(k);
                        self.drag = Some(Drag::Vertex(i, n));
                    }
                } else {
                    it.pts[k] = q;
                }
            }
            Drag::Move(i) => {
                let Some(pl) = &map.plane else { return };
                let (Some(a), Some(b)) = (map.photo(s - delta).and_then(|p| pl.to_metric(p)), map.photo(s).and_then(|p| pl.to_metric(p))) else { return };
                let Some(it) = d.p.items.get_mut(i) else { return };
                let moved: Option<Vec<P>> = it.pts.iter().map(|p| pl.to_metric(*p).and_then(|m| pl.to_photo([m[0] + b[0] - a[0], m[1] + b[1] - a[1]]))).collect();
                if let Some(m) = moved {
                    it.pts = m;
                }
            }
            Drag::Pan => {}
        }
    }

    pub(super) fn zoom_by(&mut self, k: f64) {
        let v = &mut self.views[usize::from(self.flat_view)];
        v.zoom *= k;
        v.fit = false;
    }

    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let Some(d) = &self.doc else { return };
        let flat = self.flat_view && d.flat.is_some();
        let (tex, origin, size) = match (&d.flat, flat) {
            (Some(f), true) => (f.tex.id(), f.r.origin, [f.r.img.width() as f64 * f.r.mpp, f.r.img.height() as f64 * f.r.mpp]),
            _ => (d.tex.id(), [0.0; 2], [d.p.width as f64, d.p.height as f64]),
        };
        let v = &mut self.views[usize::from(flat)];
        let fit = ((rect.width() as f64 - 30.0) / size[0]).min((rect.height() as f64 - 30.0) / size[1]).max(1e-6);
        if v.fit {
            *v = View { center: [origin[0] + size[0] / 2.0, origin[1] + size[1] / 2.0], zoom: fit, fit: true };
        }
        // Rotellina e gesti: si ingrandisce intorno al puntatore.
        if let Some(h) = resp.hover_pos() {
            let k = ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta().y * 0.004).exp()) as f64;
            if (k - 1.0).abs() > 1e-6 {
                let d = h - rect.center();
                let nz = (v.zoom * k).clamp(fit * 0.4, fit * 80.0);
                for (c, d) in v.center.iter_mut().zip([d.x as f64, d.y as f64]) {
                    *c += d / v.zoom - d / nz;
                }
                v.zoom = nz;
                v.fit = false;
            }
        }
        let map = Map { rect, view: *v, flat, plane: d.p.solve(), lens: Lens::new(d.p.width as f64, d.p.height as f64, d.p.lens), curved: d.p.lens != 0.0 };

        if resp.drag_started() {
            let s = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let primary = resp.drag_started_by(PointerButton::Primary);
            let g = if primary && !(self.drawing() && self.tool != Tool::Select) { self.grab_at(s, &map) } else { None };
            self.grab = g.map_or(Vec2::ZERO, |(_, p)| p - s);
            self.drag = Some(g.map_or(Drag::Pan, |(d, _)| d));
        }
        if resp.dragged()
            && let Some(s) = resp.interact_pointer_pos()
        {
            if self.drag == Some(Drag::Pan) {
                self.views[usize::from(flat)].fit = false;
            }
            self.drag_to(s, resp.drag_delta(), &map);
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked() {
            ui.ctx().memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
            if let Some(s) = resp.interact_pointer_pos() {
                if self.proposals.is_some() {
                    self.toggle_at(s, &map);
                } else if self.drawing() {
                    self.place(s, &map);
                } else if matches!(self.step, Step::Items | Step::Results) {
                    self.selected = self.item_at(s, &map);
                }
            }
        }
        if resp.double_clicked() {
            self.finish_poly();
        }

        // Disegno.
        let map = Map { view: self.views[usize::from(flat)], ..map };
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, if ui.visuals().dark_mode { Color32::from_rgb(0x0a, 0x0b, 0x0e) } else { Color32::from_rgb(0xdd, 0xe0, 0xe5) });
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let area = Rect::from_min_max(map.content_to_screen(origin), map.content_to_screen([origin[0] + size[0], origin[1] + size[1]]));
        painter.image(tex, area, full, Color32::WHITE);

        let hover = resp.hover_pos();
        self.draw_overlay(&painter, &map);
        self.draw_proposals(&painter, &map);
        self.draw_draft(&painter, &map, hover);

        let target = if self.drag.is_some_and(|g| !matches!(g, Drag::Pan | Drag::Move(_))) {
            hover.map(|h| h + self.grab)
        } else if self.drawing() && self.drag.is_none() {
            hover
        } else {
            None
        };
        if let Some(t) = target {
            // Lente: mostra ingrandito il punto esatto sotto il puntatore.
            let side = 168.0;
            let mut r = Rect::from_min_size(rect.min + vec2(12.0, 12.0), Vec2::splat(side));
            if r.expand(40.0).contains(t) {
                r = r.translate(vec2(rect.width() - side - 24.0, 0.0));
            }
            let (zoom, c) = ((map.view.zoom * 4.0).min(fit * 160.0), map.content(t));
            let half = side as f64 / 2.0 / zoom;
            let uv = |p: P| pos2(((p[0] - origin[0]) / size[0]) as f32, ((p[1] - origin[1]) / size[1]) as f32);
            painter.rect_filled(r, CornerRadius::same(10), Color32::BLACK);
            let lp = painter.with_clip_rect(r);
            lp.image(tex, r, Rect::from_min_max(uv([c[0] - half, c[1] - half]), uv([c[0] + half, c[1] + half])), Color32::WHITE);
            let o = r.center();
            for (a, b) in [(vec2(-side, 0.0), vec2(-5.0, 0.0)), (vec2(5.0, 0.0), vec2(side, 0.0)), (vec2(0.0, -side), vec2(0.0, -5.0)), (vec2(0.0, 5.0), vec2(0.0, side))] {
                lp.line_segment([o + a, o + b], Stroke::new(3.0, Color32::from_black_alpha(130)));
                lp.line_segment([o + a, o + b], Stroke::new(1.2, PLANE_COLOR));
            }
            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(2.0, PLANE_COLOR), StrokeKind::Inside);
        }
        if let Some(h) = hover {
            let cur = match self.drag {
                Some(Drag::Pan) => CursorIcon::Grabbing,
                Some(_) => CursorIcon::Crosshair,
                None if self.drawing() => CursorIcon::Crosshair,
                None => match self.grab_at(h, &map) {
                    Some((Drag::Move(_), _)) => CursorIcon::Move,
                    Some(_) => CursorIcon::Grab,
                    None => CursorIcon::Default,
                },
            };
            ui.ctx().set_cursor_icon(cur);
        }
    }

    fn draw_overlay(&self, painter: &egui::Painter, map: &Map) {
        let Some(d) = &self.doc else { return };
        let shade = Stroke::new(5.0, Color32::from_black_alpha(110));
        if let Some(q) = d.p.plane.filter(|_| matches!(self.step, Step::Plane | Step::Scale)) {
            let on = self.step == Step::Plane;
            let pts = map.line(&q, true);
            if on {
                painter.add(Shape::closed_line(pts.clone(), shade));
                // Griglia: se segue le linee della facciata, il piano è giusto.
                if let Some(pl) = &map.plane {
                    let m: Option<Vec<P>> = q.iter().map(|p| pl.to_metric(*p)).collect();
                    if let Some(m) = m {
                        let grid = |a: P, b: P| Some([pl.to_photo(a)?, pl.to_photo(b)?]);
                        for i in 1..6 {
                            let t = i as f64 / 6.0;
                            let (x, y) = (m[0][0] + (m[1][0] - m[0][0]) * t, m[0][1] + (m[3][1] - m[0][1]) * t);
                            for s in [grid([x, m[0][1]], [x, m[3][1]]), grid([m[0][0], y], [m[1][0], y])].into_iter().flatten() {
                                painter.add(Shape::line(map.line(&s, false), Stroke::new(1.0, PLANE_COLOR.gamma_multiply(0.55))));
                            }
                        }
                    }
                }
            }
            painter.add(Shape::closed_line(pts, Stroke::new(if on { 2.2 } else { 1.0 }, if on { PLANE_COLOR } else { PLANE_COLOR.gamma_multiply(0.6) })));
            if on {
                for (i, p) in q.iter().enumerate() {
                    if let Some(s) = map.screen(*p) {
                        handle(painter, s, PLANE_COLOR, self.drag == Some(Drag::Corner(i)));
                    }
                }
            }
        }
        if self.step == Step::Scale {
            for (i, r) in d.p.refs.iter().enumerate() {
                let pts = map.line(&[r.a, r.b], false);
                painter.add(Shape::line(pts.clone(), shade));
                painter.add(Shape::line(pts, Stroke::new(2.4, REF_COLOR)));
                let (Some(a), Some(b)) = (map.screen(r.a), map.screen(r.b)) else { continue };
                handle(painter, a, REF_COLOR, self.drag == Some(Drag::RefEnd(i, false)));
                handle(painter, b, REF_COLOR, self.drag == Some(Drag::RefEnd(i, true)));
                let n = if r.len > 0.0 { format!("M{}: {} m", i + 1, i18n::num(r.len, 2)) } else { format!("M{}: ?", i + 1) };
                // Le misure verticali hanno l'etichetta di lato, quelle orizzontali sotto: così non si coprono.
                let off = if (b.y - a.y).abs() > (b.x - a.x).abs() { vec2(52.0, 0.0) } else { vec2(0.0, 22.0) };
                tag(painter, a + (b - a) * 0.5 + off, &n, REF_COLOR);
            }
        }
        if !matches!(self.step, Step::Items | Step::Results) {
            return;
        }
        let mut order: Vec<usize> = (0..d.p.items.len()).collect();
        order.sort_by_key(|i| (Some(*i) == self.selected, d.p.items[*i].kind != Kind::Facade));
        for &i in &order {
            let it = &d.p.items[i];
            let sel = self.selected == Some(i);
            let [r, g, b] = it.kind.rgb();
            let c = Color32::from_rgb(r, g, b);
            let pts = map.line(&it.pts, it.shape != ShapeKind::Line);
            if pts.len() < 2 {
                continue;
            }
            if it.shape != ShapeKind::Line && it.kind != Kind::Facade && it.pts.len() == 4 && !map.curved {
                painter.add(Shape::convex_polygon(pts.clone(), c.gamma_multiply(if sel { 0.34 } else { 0.2 }), Stroke::NONE));
            }
            let w = if sel { 3.0 } else { 1.8 };
            let mk = |s: Stroke| if it.shape == ShapeKind::Line { Shape::line(pts.clone(), s) } else { Shape::closed_line(pts.clone(), s) };
            painter.add(mk(Stroke::new(w + 2.0, Color32::from_black_alpha(100))));
            painter.add(mk(Stroke::new(w, c)));
        }
        // Anteprima delle copie: solo il contorno, tratteggiato.
        if let (Some(q), Some(pl)) = (&self.repeat, &map.plane) {
            for it in q.items(&d.p, pl) {
                let [r, g, b] = it.kind.rgb();
                let pts = map.line(&it.pts, it.shape != ShapeKind::Line);
                let mut closed = pts.clone();
                if it.shape != ShapeKind::Line {
                    closed.extend(pts.first());
                }
                painter.add(Shape::line(closed.clone(), Stroke::new(3.5, Color32::from_black_alpha(120))));
                painter.extend(Shape::dashed_line(&closed, Stroke::new(2.0, Color32::from_rgb(r, g, b)), 7.0, 4.0));
            }
        }
        for &i in &order {
            let it = &d.p.items[i];
            let sel = self.selected == Some(i);
            let [r, g, b] = it.kind.rgb();
            let c = Color32::from_rgb(r, g, b);
            let s: Vec<Pos2> = it.pts.iter().filter_map(|p| map.screen(*p)).collect();
            if s.len() < 2 {
                continue;
            }
            if sel && self.step == Step::Items {
                for (k, p) in s.iter().enumerate() {
                    handle(painter, *p, c, self.drag == Some(Drag::Vertex(i, k)));
                }
            }
            let bb = Rect::from_points(&s);
            let Some(m) = map.plane.as_ref().and_then(|pl| d.p.measure(pl, it)) else { continue };
            let text = short(it, &m);
            // Le etichette che non ci stanno compaiono scegliendo l'elemento o ingrandendo.
            if sel {
                tag(painter, pos2(bb.center().x, bb.top() - 20.0), &format!("{}  {}", it.name, text), c);
            } else if it.kind == Kind::Facade && it.shape != ShapeKind::Line {
                tag(painter, pos2(bb.center().x, s[0].y.min(s[1].y) - 14.0), &format!("{}  {}", it.name, text), c);
            } else if bb.width().max(bb.height()) > 95.0 {
                tag(painter, bb.center(), &text, c);
            }
        }
    }

    fn draw_draft(&self, painter: &egui::Painter, map: &Map, hover: Option<Pos2>) {
        if !self.drawing() || self.draft.is_empty() {
            return;
        }
        let c = match (self.step, self.tool) {
            (Step::Plane, _) => PLANE_COLOR,
            (_, Tool::Reference) => REF_COLOR,
            _ => {
                let [r, g, b] = self.kind.rgb();
                Color32::from_rgb(r, g, b)
            }
        };
        let mut pts = self.draft.clone();
        let cur = hover.and_then(|h| map.photo(h));
        let mut close = false;
        if let Some(q) = cur {
            let rect = (self.tool == Tool::Draw(ShapeKind::Rect) && self.step == Step::Items).then(|| map.plane.as_ref().and_then(|pl| rect_from(pl, pl.to_metric(pts[0])?, pl.to_metric(q)?))).flatten();
            if let Some(r) = rect {
                if let Some((d, pl)) = self.doc.as_ref().zip(map.plane.as_ref()) {
                    let it = project::Item { kind: self.kind, name: String::new(), shape: ShapeKind::Rect, pts: r.clone(), depth: 0.0 };
                    if let (Some(m), Some(h)) = (d.p.measure(pl, &it), hover) {
                        tag(painter, h + vec2(0.0, 28.0), &short(&it, &m), c);
                    }
                }
                pts = r;
                close = true;
            } else {
                pts.push(q);
            }
        }
        // Il piano si può indicare in qualsiasi ordine: si mostra già il contorno giusto.
        if self.step == Step::Plane && pts.len() > 2 {
            let c = geom::centroid(&pts);
            pts.sort_by(|a, b| (a[1] - c[1]).atan2(a[0] - c[0]).total_cmp(&(b[1] - c[1]).atan2(b[0] - c[0])));
            close = true;
        }
        let l = map.line(&pts, close);
        if l.len() > 1 {
            let mk = |s: Stroke| if close { Shape::closed_line(l.clone(), s) } else { Shape::line(l.clone(), s) };
            painter.add(mk(Stroke::new(4.5, Color32::from_black_alpha(110))));
            painter.add(mk(Stroke::new(2.0, c)));
        }
        for (i, p) in self.draft.iter().enumerate() {
            if let Some(s) = map.screen(*p) {
                handle(painter, s, c, false);
                if self.step == Step::Plane {
                    painter.text(s + vec2(14.0, -14.0), Align2::CENTER_CENTER, i + 1, FontId::proportional(15.0), c);
                }
            }
        }
    }
}
