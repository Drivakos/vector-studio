//! Connectors: lines that join objects and follow them. Each end is free or attached to
//! one of an object's anchors, and the line is routed again whenever what it joins moves.
//! Anchors sit at a place in their object's frame, so they follow its moves, scaling and
//! rotation; the Edit Anchor tool adds, moves and removes them.

use std::collections::HashMap;

use kurbo::{Affine, BezPath, ParamCurve as _, ParamCurveNearest as _, PathEl, Point, Rect, Shape as _, Vec2};
use serde::{Deserialize, Serialize};

use crate::document::{Document, Object, ObjectId, Page, Shape, Style};

/// Which way a connector leaves an anchor, in its object's own frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorDirection {
    /// Out through the nearest side of the object.
    #[default]
    Auto,
    Right,
    Up,
    Left,
    Down,
}

impl AnchorDirection {
    pub const ALL: [AnchorDirection; 5] = [Self::Auto, Self::Right, Self::Up, Self::Left, Self::Down];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::Right => "Right",
            Self::Up => "Up",
            Self::Left => "Left",
            Self::Down => "Down",
        }
    }

    fn vector(self) -> Option<Vec2> {
        Some(match self {
            Self::Auto => return None,
            Self::Right => Vec2::new(1.0, 0.0),
            Self::Up => Vec2::new(0.0, -1.0),
            Self::Left => Vec2::new(-1.0, 0.0),
            Self::Down => Vec2::new(0.0, 1.0),
        })
    }
}

/// A place connectors attach to: `at` is in the object's frame, (0, 0) its top-left
/// corner and (1, 1) its bottom-right.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub at: Point,
    #[serde(default)]
    pub direction: AnchorDirection,
}

impl Anchor {
    pub fn new(at: Point) -> Self {
        Self { at, direction: AnchorDirection::Auto }
    }

    /// The way out in the object's frame: the set direction, or else out through the
    /// side of the frame the anchor is nearest.
    fn local_direction(&self) -> Vec2 {
        self.direction.vector().unwrap_or_else(|| {
            let Point { x, y } = self.at;
            [(x, Vec2::new(-1.0, 0.0)), (1.0 - x, Vec2::new(1.0, 0.0)), (y, Vec2::new(0.0, -1.0)), (1.0 - y, Vec2::new(0.0, 1.0))]
                .into_iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, v)| v)
                .unwrap_or(Vec2::new(1.0, 0.0))
        })
    }
}

/// How a connector runs between its ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorKind {
    #[default]
    Straight,
    /// Horizontal and vertical runs only.
    RightAngle,
    /// Right-angle, with its corners rounded.
    Rounded,
}

impl ConnectorKind {
    pub const ALL: [ConnectorKind; 3] = [Self::Straight, Self::RightAngle, Self::Rounded];

    pub fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight connector",
            Self::RightAngle => "Right-angle connector",
            Self::Rounded => "Rounded right-angle connector",
        }
    }
}

/// One end of a connector.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum ConnectorEnd {
    /// Not attached: `at` is in the connector's own space, so it moves with the connector.
    Free { at: Point },
    /// On an anchor of another object, following it.
    Anchored { object: ObjectId, anchor: Anchor },
}

impl ConnectorEnd {
    pub fn object(&self) -> Option<ObjectId> {
        match self {
            Self::Anchored { object, .. } => Some(*object),
            Self::Free { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    pub kind: ConnectorKind,
    /// Corner radius of a rounded connector, in points.
    #[serde(default = "Connector::default_radius")]
    pub radius: f64,
    pub start: ConnectorEnd,
    pub end: ConnectorEnd,
}

impl Connector {
    pub const RADIUS: f64 = 10.0;
    pub const MAX_RADIUS: f64 = 200.0;
    /// How far a right-angle connector runs straight out of an anchor before it turns.
    pub const STUB: f64 = 10.0;

    fn default_radius() -> f64 {
        Self::RADIUS
    }

    pub fn new(kind: ConnectorKind, radius: f64, start: ConnectorEnd, end: ConnectorEnd) -> Self {
        Self { kind, radius, start, end }
    }
}

/// `local` as a place in frame `r`; a frame with no width or height counts its middle.
fn to_frame(r: Rect, local: Point) -> Point {
    let part = |v: f64, lo: f64, size: f64| if size.abs() < 1e-9 { 0.5 } else { (v - lo) / size };
    Point::new(part(local.x, r.x0, r.width()), part(local.y, r.y0, r.height()))
}

fn from_frame(r: Rect, at: Point) -> Point {
    Point::new(r.x0 + at.x * r.width(), r.y0 + at.y * r.height())
}

/// The point of `path` nearest to `p`, or `p` on an empty path.
fn nearest_on(path: &BezPath, p: Point) -> Point {
    path.segments()
        .map(|seg| {
            let n = seg.nearest(p, 1e-6);
            (n.distance_sq, seg.eval(n.t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(p, |(_, q)| q)
}

/// The first and last points of `path`.
fn path_ends(path: &BezPath) -> Option<(Point, Point)> {
    let first = match path.elements().first()? {
        PathEl::MoveTo(p) => *p,
        _ => return None,
    };
    let last = path.elements().iter().rev().find_map(|el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => Some(*p),
        PathEl::ClosePath => None,
    })?;
    Some((first, last))
}

impl Object {
    /// Whether connectors can attach to this object: anything but a connector.
    pub fn can_take_anchors(&self) -> bool {
        self.connector.is_none()
    }

    /// The outline anchors sit on, in local space: text uses its frame, not its glyphs.
    fn anchor_outline(&self) -> BezPath {
        match &self.shape {
            Shape::Text(_) => self.shape.frame().to_path(0.01),
            shape => shape.to_path(),
        }
    }

    /// An anchor on each side, at the outline point nearest the middle of that side of
    /// the object's frame.
    pub fn default_anchors(&self) -> Vec<Anchor> {
        let r = self.shape.frame();
        let outline = self.anchor_outline();
        let sides = [Point::new(0.5, 0.0), Point::new(1.0, 0.5), Point::new(0.5, 1.0), Point::new(0.0, 0.5)];
        sides.into_iter().map(|side| Anchor::new(to_frame(r, nearest_on(&outline, from_frame(r, side))))).collect()
    }

    /// The anchors connectors can attach to.
    pub fn anchor_list(&self) -> Vec<Anchor> {
        self.anchors.clone().unwrap_or_else(|| self.default_anchors())
    }

    /// Where `anchor` is on the page and which way a connector leaves it; `parent`
    /// places this object.
    pub fn anchor_place(&self, parent: Affine, anchor: &Anchor) -> (Point, Vec2) {
        let t = parent * self.transform;
        let local = from_frame(self.shape.frame(), anchor.at);
        let out = t * (local + anchor.local_direction()) - t * local;
        let out = if out.hypot() > 1e-12 { out / out.hypot() } else { Vec2::new(1.0, 0.0) };
        (t * local, out)
    }

    /// An anchor at the point of this object's outline nearest page point `p`; `parent`
    /// places this object.
    pub fn anchor_on_outline(&self, parent: Affine, p: Point) -> Anchor {
        let t = parent * self.transform;
        let local = if t.determinant().abs() > 1e-12 { t.inverse() * p } else { p };
        Anchor::new(to_frame(self.shape.frame(), nearest_on(&self.anchor_outline(), local)))
    }

    /// Point the connector ends on this object that were at `old` to `new`, or free them
    /// where they are when `new` is `None`.
    fn reanchor(&mut self, object: ObjectId, old: Anchor, new: Option<Anchor>) {
        let ends = match &self.shape {
            Shape::Curve { path } => path_ends(path),
            _ => None,
        };
        let Some(c) = &mut self.connector else { return };
        for (end, at) in [(&mut c.start, ends.map(|e| e.0)), (&mut c.end, ends.map(|e| e.1))] {
            if *end == (ConnectorEnd::Anchored { object, anchor: old }) {
                *end = match new {
                    Some(anchor) => ConnectorEnd::Anchored { object, anchor },
                    None => ConnectorEnd::Free { at: at.unwrap_or_default() },
                };
            }
        }
    }
}

/// An axis-aligned unit vector nearest `v`.
fn axis(v: Vec2) -> Vec2 {
    if v.x.abs() >= v.y.abs() {
        Vec2::new(if v.x < 0.0 { -1.0 } else { 1.0 }, 0.0)
    } else {
        Vec2::new(0.0, v.y.signum())
    }
}

/// `points` without repeats and without points in the middle of a straight run.
fn tidy(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| (p - *q).hypot() < 1e-9) {
            continue;
        }
        if let [.., a, b] = out.as_slice() {
            let (u, v) = (*b - *a, p - *b);
            if u.cross(v).abs() < 1e-9 * u.hypot().max(1.0) * v.hypot().max(1.0) && u.dot(v) > 0.0 {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// A right-angle route from `a`, leaving along `da`, to `b`, arriving against `db`.
fn orthogonal(a: Point, da: Vec2, b: Point, db: Vec2) -> Vec<Point> {
    let (da, db) = (axis(da), axis(db));
    let (a1, b1) = (a + da * Connector::STUB, b + db * Connector::STUB);
    let (mx, my) = ((a1.x + b1.x) / 2.0, (a1.y + b1.y) / 2.0);
    // On a tie the first wins: turning halfway between the ends looks balanced.
    let middles = [
        vec![Point::new(mx, a1.y), Point::new(mx, b1.y)],
        vec![Point::new(a1.x, my), Point::new(b1.x, my)],
        vec![Point::new(b1.x, a1.y)],
        vec![Point::new(a1.x, b1.y)],
    ];
    let cost = |route: &[Point]| {
        let length: f64 = route.windows(2).map(|w| (w[1] - w[0]).hypot()).sum();
        let runs: Vec<Vec2> = route.windows(2).map(|w| w[1] - w[0]).collect();
        let turns = runs.windows(2).filter(|w| w[0].cross(w[1]).abs() > 1e-9).count();
        // Doubling back along itself.
        let reversals = runs.windows(2).filter(|w| w[0].dot(w[1]) < -1e-9).count();
        length + turns as f64 * Connector::STUB + reversals as f64 * 1e6
    };
    middles
        .into_iter()
        .map(|mid| tidy([vec![a, a1], mid, vec![b1, b]].concat()))
        .min_by(|x, y| cost(x).total_cmp(&cost(y)))
        .unwrap_or_else(|| vec![a, b])
}

/// `points` as a path, its corners rounded to `radius` where there is room.
fn rounded(points: &[Point], radius: f64) -> BezPath {
    // A quarter circle's control points sit this far along its tangents.
    const KAPPA: f64 = 0.552_284_75;
    let mut path = BezPath::new();
    let Some(first) = points.first() else { return path };
    path.move_to(*first);
    for i in 1..points.len() {
        let p = points[i];
        match points.get(i + 1) {
            Some(next) if radius > 0.0 => {
                let (u, v) = (p - points[i - 1], *next - p);
                let r = radius.min(u.hypot() / 2.0).min(v.hypot() / 2.0);
                let (u, v) = (u / u.hypot(), v / v.hypot());
                path.line_to(p - u * r);
                path.curve_to(p - u * r * (1.0 - KAPPA), p + v * r * (1.0 - KAPPA), p + v * r);
            }
            _ => path.line_to(p),
        }
    }
    path
}

/// The connector path from `a` to `b`, each with the way out of its anchor if it has
/// one. A free end leaves toward the other end.
pub fn route(kind: ConnectorKind, radius: f64, a: (Point, Option<Vec2>), b: (Point, Option<Vec2>)) -> BezPath {
    let (pa, pb) = (a.0, b.0);
    if kind == ConnectorKind::Straight {
        let mut path = BezPath::new();
        path.move_to(pa);
        path.line_to(pb);
        return path;
    }
    let da = a.1.unwrap_or_else(|| pb - pa);
    let db = b.1.unwrap_or_else(|| pa - pb);
    let points = orthogonal(pa, da, pb, db);
    rounded(&points, if kind == ConnectorKind::Rounded { radius } else { 0.0 })
}

/// Every connector among `objects`, at the top or inside groups that open, with the
/// transform that places it on the page; `parent` places `objects`.
fn connectors<'a>(objects: &'a [Object], parent: Affine, out: &mut Vec<(&'a Object, Affine)>) {
    for o in objects {
        let t = parent * o.transform;
        if o.connector.is_some() {
            out.push((o, t));
        }
        if let Shape::Group { children } = &o.shape
            && o.opens()
        {
            connectors(children, t, out);
        }
    }
}

/// `f` on each of `objects` and everything inside them.
fn each_mut(objects: &mut [Object], f: &mut impl FnMut(&mut Object)) {
    for o in objects {
        f(o);
        if let Shape::Group { children } = &mut o.shape {
            each_mut(children, f);
        }
        each_mut(&mut o.contents, f);
    }
}

impl Page {
    /// Where connector end `end` is on the page and which way it leaves, `transform`
    /// placing the connector. `None` for an end on an object no longer on the page.
    fn end_place(&self, end: &ConnectorEnd, transform: Affine) -> Option<(Point, Option<Vec2>)> {
        match end {
            ConnectorEnd::Free { at } => Some((transform * *at, None)),
            ConnectorEnd::Anchored { object, anchor } => {
                let (obj, parent) = self.find(*object).filter(|(o, _)| o.can_take_anchors())?;
                let (p, out) = obj.anchor_place(parent, anchor);
                Some((p, Some(out)))
            }
        }
    }

    /// The path of `connector` placed by `transform`, in its own space.
    fn connector_path(&self, connector: &Connector, transform: Affine) -> Option<BezPath> {
        let a = self.end_place(&connector.start, transform)?;
        let b = self.end_place(&connector.end, transform)?;
        let mut path = route(connector.kind, connector.radius, a, b);
        path.apply_affine(transform.inverse());
        Some(path)
    }

    /// Route each connector again, those in groups too; an end whose object is gone comes
    /// free where it was.
    fn sync_connectors(&mut self) {
        // Runs every frame: pages without connectors cost one pass.
        let mut found = Vec::new();
        connectors(&self.objects, Affine::IDENTITY, &mut found);
        // Only connectors whose route changed are looked up again, to write it back.
        let mut updates = Vec::new();
        for (obj, transform) in found {
            let Some(c) = &obj.connector else { continue };
            if transform.determinant().abs() < 1e-12 {
                continue;
            }
            let mut c = c.clone();
            let ends = match &obj.shape {
                Shape::Curve { path } => path_ends(path),
                _ => None,
            };
            for (end, at) in [(&mut c.start, ends.map(|e| e.0)), (&mut c.end, ends.map(|e| e.1))] {
                if self.end_place(end, transform).is_none() {
                    *end = ConnectorEnd::Free { at: at.unwrap_or_default() };
                }
            }
            if let Some(path) = self.connector_path(&c, transform)
                && (obj.connector.as_ref() != Some(&c) || !matches!(&obj.shape, Shape::Curve { path: p } if *p == path))
            {
                updates.push((obj.id, c, path));
            }
        }
        for (id, c, path) in updates {
            let Some(obj) = self.find_mut(id) else { continue };
            if obj.connector.as_ref() != Some(&c) {
                obj.connector = Some(c);
            }
            if !matches!(&obj.shape, Shape::Curve { path: p } if *p == path) {
                obj.shape = Shape::Curve { path };
            }
        }
    }

    /// The anchor nearest `p` within `tolerance`, on the topmost object it can be on.
    /// `skip` is left out, as are connectors.
    pub fn anchor_at(&self, p: Point, tolerance: f64, skip: Option<ObjectId>) -> Option<(ObjectId, Anchor)> {
        self.objects
            .iter()
            .rev()
            .filter(|o| o.can_take_anchors() && Some(o.id) != skip && self.is_selectable(o))
            .flat_map(|o| o.anchor_list().into_iter().map(move |a| (o.id, a, (o.anchor_place(Affine::IDENTITY, &a).0 - p).hypot())))
            .filter(|(_, _, d)| *d <= tolerance)
            .min_by(|x, y| x.2.total_cmp(&y.2))
            .map(|(id, a, _)| (id, a))
    }

    /// Where a connector end dropped at `p` goes: the anchor within `tolerance`, else the
    /// nearest anchor of the object under `p`, else free at `p`. `skip` is the connector
    /// being edited.
    pub fn connector_end_at(&self, p: Point, tolerance: f64, skip: Option<ObjectId>) -> ConnectorEnd {
        if let Some((object, anchor)) = self.anchor_at(p, tolerance, skip) {
            return ConnectorEnd::Anchored { object, anchor };
        }
        let under = self.objects.iter().rev().find(|o| o.can_take_anchors() && Some(o.id) != skip && self.is_selectable(o) && o.hit(p, tolerance));
        let nearest = under.and_then(|o| {
            o.anchor_list()
                .into_iter()
                .min_by(|a, b| (o.anchor_place(Affine::IDENTITY, a).0 - p).hypot().total_cmp(&(o.anchor_place(Affine::IDENTITY, b).0 - p).hypot()))
                .map(|anchor| ConnectorEnd::Anchored { object: o.id, anchor })
        });
        nearest.unwrap_or(ConnectorEnd::Free { at: p })
    }

    /// Where `end` is on the page, for a connector placed by `transform`.
    pub fn connector_end_point(&self, end: &ConnectorEnd, transform: Affine) -> Option<Point> {
        self.end_place(end, transform).map(|(p, _)| p)
    }

    /// Point every connector end at anchor `old` of `object` to `new`, or free it.
    fn reanchor(&mut self, object: ObjectId, old: Anchor, new: Option<Anchor>) {
        each_mut(&mut self.objects, &mut |o| o.reanchor(object, old, new));
    }
}

/// Keep connectors among `copies`, and inside them, attached to the objects copied with
/// them (`map` takes each original id to its copy's); an end on an object not copied comes
/// free where it is.
pub(crate) fn relink(copies: &mut [Object], map: &HashMap<ObjectId, ObjectId>) {
    each_mut(copies, &mut |copy| {
        let ends = match &copy.shape {
            Shape::Curve { path } => path_ends(path),
            _ => None,
        };
        let Some(c) = &mut copy.connector else { return };
        for (end, at) in [(&mut c.start, ends.map(|e| e.0)), (&mut c.end, ends.map(|e| e.1))] {
            if let ConnectorEnd::Anchored { object, anchor } = *end {
                *end = match map.get(&object) {
                    Some(new) => ConnectorEnd::Anchored { object: *new, anchor },
                    None => ConnectorEnd::Free { at: at.unwrap_or_default() },
                };
            }
        }
    });
}

impl Document {
    /// Route every connector again, following the objects it joins.
    pub fn sync_connectors(&mut self) {
        for page in &mut self.pages {
            page.sync_connectors();
        }
    }

    /// A connector from `start` to `end` on the active layer, with a thin black outline.
    pub fn add_connector(&mut self, connector: Connector) -> ObjectId {
        let page = self.active_page();
        let path = page.connector_path(&connector, Affine::IDENTITY).unwrap_or_default();
        let id = self.add_object(Shape::Curve { path }, Style::new_object());
        if let Some(o) = self.active_page_mut().object_mut(id) {
            o.connector = Some(connector);
        }
        self.sync_connectors();
        id
    }

    /// The anchors of `id` to edit: none on a locked object or a connector.
    fn anchors_of(&mut self, id: ObjectId) -> Option<Vec<Anchor>> {
        let o = self.active_page().object(id).filter(|o| !o.locked && o.can_take_anchors())?;
        Some(o.anchor_list())
    }

    fn set_anchors(&mut self, id: ObjectId, anchors: Vec<Anchor>) {
        if let Some(o) = self.active_page_mut().object_mut(id) {
            o.anchors = Some(anchors);
        }
    }

    /// Add an anchor to `id` on its outline nearest page point `p`. Returns its index.
    pub fn add_anchor(&mut self, id: ObjectId, p: Point) -> Option<usize> {
        let mut anchors = self.anchors_of(id)?;
        let anchor = self.active_page().object(id)?.anchor_on_outline(Affine::IDENTITY, p);
        anchors.push(anchor);
        self.set_anchors(id, anchors);
        Some(self.active_page().object(id)?.anchors.as_ref()?.len() - 1)
    }

    /// Move anchor `index` of `id` to its outline nearest page point `p`, taking the
    /// connectors on it along.
    pub fn move_anchor(&mut self, id: ObjectId, index: usize, p: Point) {
        let Some(mut anchors) = self.anchors_of(id) else { return };
        let Some(old) = anchors.get(index).copied() else { return };
        let Some(obj) = self.active_page().object(id) else { return };
        let new = Anchor { direction: old.direction, ..obj.anchor_on_outline(Affine::IDENTITY, p) };
        anchors[index] = new;
        self.set_anchors(id, anchors);
        self.active_page_mut().reanchor(id, old, Some(new));
        self.sync_connectors();
    }

    /// Set which way connectors leave anchor `index` of `id`.
    pub fn set_anchor_direction(&mut self, id: ObjectId, index: usize, direction: AnchorDirection) {
        let Some(mut anchors) = self.anchors_of(id) else { return };
        let Some(old) = anchors.get(index).copied() else { return };
        let new = Anchor { direction, ..old };
        anchors[index] = new;
        self.set_anchors(id, anchors);
        self.active_page_mut().reanchor(id, old, Some(new));
        self.sync_connectors();
    }

    /// Remove anchor `index` of `id`; connectors on it come free where they are.
    pub fn delete_anchor(&mut self, id: ObjectId, index: usize) {
        let Some(mut anchors) = self.anchors_of(id) else { return };
        if index >= anchors.len() {
            return;
        }
        let old = anchors.remove(index);
        self.set_anchors(id, anchors);
        self.active_page_mut().reanchor(id, old, None);
        self.sync_connectors();
    }

    /// Set the kind and corner radius of the connectors among `ids`.
    pub fn restyle_connectors(&mut self, ids: &[ObjectId], kind: ConnectorKind, radius: f64) {
        for o in self.active_page_mut().objects.iter_mut().filter(|o| ids.contains(&o.id) && !o.locked) {
            if let Some(c) = &mut o.connector
                && (c.kind != kind || c.radius != radius)
            {
                c.kind = kind;
                c.radius = radius;
            }
        }
        self.sync_connectors();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Vec2;

    fn rect(doc: &mut Document, x0: f64, y0: f64, x1: f64, y1: f64) -> ObjectId {
        doc.add_object(Shape::Rectangle { rect: Rect::new(x0, y0, x1, y1), corner_radius: 0.0 }, Style::new_object())
    }

    fn obj(doc: &Document, id: ObjectId) -> &Object {
        doc.active_page().object(id).unwrap()
    }

    fn ends(doc: &Document, id: ObjectId) -> (Point, Point) {
        path_ends(&obj(doc, id).world_path()).unwrap()
    }

    fn anchored(doc: &Document, object: ObjectId, side: usize) -> ConnectorEnd {
        ConnectorEnd::Anchored { object, anchor: obj(doc, object).anchor_list()[side] }
    }

    fn near(a: Point, b: Point) -> bool {
        (a - b).hypot() < 1e-6
    }

    /// Two boxes side by side, joined right side to left side.
    fn joined(kind: ConnectorKind) -> (Document, ObjectId, ObjectId, ObjectId) {
        let mut doc = Document::default();
        let a = rect(&mut doc, 0.0, 0.0, 40.0, 40.0);
        let b = rect(&mut doc, 100.0, 60.0, 140.0, 100.0);
        let c = Connector::new(kind, Connector::RADIUS, anchored(&doc, a, 1), anchored(&doc, b, 3));
        let id = doc.add_connector(c);
        (doc, a, b, id)
    }

    #[test]
    fn default_anchors_are_the_middles_of_the_sides_on_the_outline() {
        let mut doc = Document::default();
        let r = rect(&mut doc, 0.0, 0.0, 40.0, 20.0);
        let o = obj(&doc, r);
        let places: Vec<Point> = o.anchor_list().iter().map(|a| o.anchor_place(Affine::IDENTITY, a).0).collect();
        assert_eq!(places, vec![Point::new(20.0, 0.0), Point::new(40.0, 10.0), Point::new(20.0, 20.0), Point::new(0.0, 10.0)]);
        let outs: Vec<Vec2> = o.anchor_list().iter().map(|a| o.anchor_place(Affine::IDENTITY, a).1).collect();
        assert_eq!(outs, vec![Vec2::new(0.0, -1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0)]);

        // A star's sides fall on its outline, not on the empty corners of its frame.
        let star = doc.add_object(Shape::Star { rect: Rect::new(0.0, 0.0, 100.0, 100.0), points: 5, inner_ratio: 0.4 }, Style::new_object());
        let o = obj(&doc, star);
        let outline = o.world_path();
        for a in o.anchor_list() {
            let p = o.anchor_place(Affine::IDENTITY, &a).0;
            assert!((nearest_on(&outline, p) - p).hypot() < 1e-6, "{p:?} on the outline");
        }
    }

    #[test]
    fn straight_connectors_follow_the_objects_they_join() {
        let (mut doc, a, b, id) = joined(ConnectorKind::Straight);
        assert_eq!(obj(&doc, id).label(), "Connector");
        assert_eq!(ends(&doc, id), (Point::new(40.0, 20.0), Point::new(100.0, 80.0)));

        doc.move_objects(&[b], Vec2::new(50.0, 0.0));
        doc.sync_connectors();
        assert_eq!(ends(&doc, id).1, Point::new(150.0, 80.0));

        // Turned a quarter about its centre, the right side of `a` faces down.
        doc.active_page_mut().object_mut(a).unwrap().transform = Affine::rotate_about(std::f64::consts::FRAC_PI_2, Point::new(20.0, 20.0));
        doc.sync_connectors();
        assert!(near(ends(&doc, id).0, Point::new(20.0, 40.0)), "{:?}", ends(&doc, id));
    }

    #[test]
    fn right_angle_connectors_run_level_and_upright() {
        let (doc, _, _, id) = joined(ConnectorKind::RightAngle);
        let Shape::Curve { path } = &obj(&doc, id).shape else { panic!() };
        let points: Vec<Point> = path.elements().iter().filter_map(|el| el.end_point()).collect();
        assert_eq!(points, vec![Point::new(40.0, 20.0), Point::new(70.0, 20.0), Point::new(70.0, 80.0), Point::new(100.0, 80.0)]);
        assert!(points.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y));

        // Out of a top side and into a left side: up first, then across and down.
        let mut doc = Document::default();
        let a = rect(&mut doc, 0.0, 100.0, 40.0, 140.0);
        let b = rect(&mut doc, 100.0, 0.0, 140.0, 40.0);
        let c = Connector::new(ConnectorKind::RightAngle, 0.0, anchored(&doc, a, 0), anchored(&doc, b, 3));
        let id = doc.add_connector(c);
        let Shape::Curve { path } = &obj(&doc, id).shape else { panic!() };
        let points: Vec<Point> = path.elements().iter().filter_map(|el| el.end_point()).collect();
        assert_eq!(points, vec![Point::new(20.0, 100.0), Point::new(20.0, 20.0), Point::new(100.0, 20.0)]);
    }

    #[test]
    fn rounded_connectors_round_their_corners() {
        let (doc, _, _, id) = joined(ConnectorKind::Rounded);
        let Shape::Curve { path } = &obj(&doc, id).shape else { panic!() };
        assert_eq!(path.elements().iter().filter(|el| matches!(el, PathEl::CurveTo(..))).count(), 2);
        assert_eq!(path_ends(path), Some((Point::new(40.0, 20.0), Point::new(100.0, 80.0))));
        let b = path.bounding_box();
        assert!(b.x0 >= 40.0 - 1e-9 && b.x1 <= 100.0 + 1e-9);
    }

    #[test]
    fn a_free_end_moves_with_the_connector_and_a_deleted_object_frees_its_end() {
        let mut doc = Document::default();
        let a = rect(&mut doc, 0.0, 0.0, 40.0, 40.0);
        let c = Connector::new(ConnectorKind::Straight, 0.0, anchored(&doc, a, 1), ConnectorEnd::Free { at: Point::new(100.0, 20.0) });
        let id = doc.add_connector(c);
        doc.move_objects(&[id], Vec2::new(0.0, 30.0));
        doc.sync_connectors();
        assert!(near(ends(&doc, id).0, Point::new(40.0, 20.0)), "the attached end stays: {:?}", ends(&doc, id));
        assert!(near(ends(&doc, id).1, Point::new(100.0, 50.0)), "the free end moves: {:?}", ends(&doc, id));

        doc.delete_objects(&[a]);
        doc.sync_connectors();
        let c = obj(&doc, id).connector.clone().unwrap();
        assert!(matches!(c.start, ConnectorEnd::Free { .. }));
        assert!(near(ends(&doc, id).0, Point::new(40.0, 20.0)), "left where it was");
    }

    #[test]
    fn copies_keep_connectors_on_the_objects_copied_with_them() {
        let (mut doc, a, b, id) = joined(ConnectorKind::Straight);
        let copies = doc.duplicate_objects(&[a, b, id], Vec2::new(0.0, 200.0));
        doc.sync_connectors();
        let c = obj(&doc, copies[2]).connector.clone().unwrap();
        assert_eq!(c.start.object(), Some(copies[0]));
        assert_eq!(c.end.object(), Some(copies[1]));
        assert_eq!(ends(&doc, copies[2]), (Point::new(40.0, 220.0), Point::new(100.0, 280.0)));

        // A connector copied alone comes free of the originals, where its copy is.
        let lone = doc.duplicate_objects(&[id], Vec2::new(0.0, 10.0))[0];
        doc.sync_connectors();
        let c = obj(&doc, lone).connector.clone().unwrap();
        assert!(c.start.object().is_none() && c.end.object().is_none());
        assert!(near(ends(&doc, lone).0, Point::new(40.0, 30.0)), "{:?}", ends(&doc, lone));

        let page = doc.duplicate_page(0).unwrap();
        let copy = &doc.pages[page];
        let c = copy.objects.iter().find_map(|o| o.connector.clone().filter(|c| c.start.object().is_some())).unwrap();
        assert!(copy.object(c.start.object().unwrap()).is_some(), "joins the copies on the new page");
    }

    #[test]
    fn edit_anchor_adds_moves_turns_and_deletes_anchors() {
        let (mut doc, a, _, id) = joined(ConnectorKind::Straight);
        assert!(obj(&doc, a).anchors.is_none());
        let i = doc.add_anchor(a, Point::new(45.0, 35.0)).unwrap();
        assert_eq!(i, 4);
        let o = obj(&doc, a);
        assert_eq!(o.anchor_place(Affine::IDENTITY, &o.anchor_list()[4]).0, Point::new(40.0, 35.0), "on the outline");

        // Moving the anchor the connector is on takes the connector along.
        doc.move_anchor(a, 1, Point::new(41.0, 5.0));
        assert_eq!(ends(&doc, id).0, Point::new(40.0, 5.0));
        doc.set_anchor_direction(a, 1, AnchorDirection::Up);
        let c = obj(&doc, id).connector.clone().unwrap();
        assert!(matches!(c.start, ConnectorEnd::Anchored { anchor: Anchor { direction: AnchorDirection::Up, .. }, .. }));

        doc.delete_anchor(a, 1);
        assert_eq!(obj(&doc, a).anchor_list().len(), 4);
        let c = obj(&doc, id).connector.clone().unwrap();
        assert!(matches!(c.start, ConnectorEnd::Free { .. }), "comes free");
        assert_eq!(ends(&doc, id).0, Point::new(40.0, 5.0));
        assert!(doc.add_anchor(id, Point::ZERO).is_none(), "connectors have no anchors");
    }

    #[test]
    fn ends_snap_to_anchors_and_objects_and_survive_saving() {
        let (doc, a, b, id) = joined(ConnectorKind::Rounded);
        let page = doc.active_page();
        assert_eq!(page.connector_end_at(Point::new(41.0, 21.0), 3.0, None), anchored(&doc, a, 1));
        assert_eq!(page.connector_end_at(Point::new(135.0, 99.0), 3.0, None), anchored(&doc, b, 2), "on its outline: its nearest anchor");
        assert_eq!(page.connector_end_at(Point::new(300.0, 300.0), 3.0, None), ConnectorEnd::Free { at: Point::new(300.0, 300.0) });
        assert_eq!(page.connector_end_at(Point::new(70.0, 50.0), 3.0, None), ConnectorEnd::Free { at: Point::new(70.0, 50.0) }, "not on the connector");

        let back: Document = serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(back.active_page().object(id).unwrap().connector, obj(&doc, id).connector);
    }

    /// The first and last points of `id`, inside groups too.
    fn ends_anywhere(doc: &Document, id: ObjectId) -> (Point, Point) {
        let (o, parent) = doc.active_page().find(id).unwrap();
        let mut path = o.world_path();
        path.apply_affine(parent);
        path_ends(&path).unwrap()
    }

    #[test]
    fn connectors_in_groups_follow_the_objects_they_join() {
        let (mut doc, a, b, id) = joined(ConnectorKind::Straight);
        let group = doc.group_objects(&[a, id]).unwrap();
        doc.move_objects(&[b], Vec2::new(50.0, 0.0));
        doc.sync_connectors();
        assert!(near(ends_anywhere(&doc, id).1, Point::new(150.0, 80.0)), "{:?}", ends_anywhere(&doc, id));

        // Moving the group takes the attached end along with its box.
        doc.move_objects(&[group], Vec2::new(0.0, 10.0));
        doc.sync_connectors();
        assert!(near(ends_anywhere(&doc, id).0, Point::new(40.0, 30.0)), "{:?}", ends_anywhere(&doc, id));

        // Editing an anchor reaches the connector in the group.
        let (mut doc, a, _, id) = joined(ConnectorKind::Straight);
        let spare = rect(&mut doc, 300.0, 300.0, 340.0, 340.0);
        doc.group_objects(&[id, spare]).unwrap();
        doc.move_anchor(a, 1, Point::new(41.0, 5.0));
        assert!(near(ends_anywhere(&doc, id).0, Point::new(40.0, 5.0)), "{:?}", ends_anywhere(&doc, id));
    }

    #[test]
    fn a_copied_group_keeps_its_connector_on_the_copies() {
        let (mut doc, a, b, id) = joined(ConnectorKind::Straight);
        let group = doc.group_objects(&[a, b, id]).unwrap();
        let copy = doc.duplicate_objects(&[group], Vec2::new(0.0, 200.0))[0];
        let members = doc.ungroup_objects(&[copy]);
        doc.sync_connectors();
        let c = members.iter().find_map(|m| obj(&doc, *m).connector.clone()).unwrap();
        assert!(members.contains(&c.start.object().unwrap()) && members.contains(&c.end.object().unwrap()), "on the copied boxes");
        let line = *members.iter().find(|m| obj(&doc, **m).connector.is_some()).unwrap();
        assert_eq!(ends(&doc, line), (Point::new(40.0, 220.0), Point::new(100.0, 280.0)));
    }

    #[test]
    fn combining_into_a_connector_keeps_the_combined_curve() {
        let (mut doc, _, _, id) = joined(ConnectorKind::Straight);
        let other = rect(&mut doc, 300.0, 300.0, 340.0, 340.0);
        doc.combine_objects(&[id, other], id).unwrap();
        doc.sync_connectors();
        let o = obj(&doc, id);
        assert!(o.connector.is_none(), "a plain curve now");
        assert!(o.world_path().bounding_box().x1 >= 340.0 - 1e-9, "the other object's outline stays in it");
    }

    #[test]
    fn convert_to_curves_and_restyling() {
        let (mut doc, _, b, id) = joined(ConnectorKind::Straight);
        doc.restyle_connectors(&[id], ConnectorKind::RightAngle, 5.0);
        assert_eq!(obj(&doc, id).connector.as_ref().unwrap().kind, ConnectorKind::RightAngle);
        assert!(obj(&doc, id).can_convert_to_curves());
        doc.convert_to_curves(&[id]);
        assert!(obj(&doc, id).connector.is_none());
        let before = obj(&doc, id).shape.clone();
        doc.move_objects(&[b], Vec2::new(50.0, 0.0));
        doc.sync_connectors();
        assert_eq!(obj(&doc, id).shape, before, "a plain curve now");
    }
}
