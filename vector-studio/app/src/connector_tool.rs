//! Connector and Edit Anchor tools. Connector: drag from one object to another to join
//! them with a line that follows them; an end dropped off any object stays free, and the
//! ends of the selected connector can be dragged to other anchors. Edit Anchor: click an
//! object to see its anchors, drag one along the outline, double-click the outline to add
//! one and double-click an anchor (or Delete) to remove it.

use egui::{Color32, Pos2, Stroke};
use egui_material_icons::icons::*;
use vs_core::kurbo::{Affine, Point, Vec2};
use vs_core::{AnchorDirection, Connector, ConnectorEnd, ConnectorKind, ObjectId, Page};

use crate::app::AppState;
use crate::chrome::{icon_button, number_row, segmented};
use crate::effect_tools::{ACCENT, node};
use crate::theme;
use crate::toolbox::Tool;

/// What new connectors take, and the anchor picked with Edit Anchor.
#[derive(Clone, Debug)]
pub struct ConnectorState {
    pub kind: ConnectorKind,
    /// Corner radius of rounded connectors, in points.
    pub radius: f64,
    /// Edit Anchor: the picked anchor, by object and index.
    pub anchor: Option<(ObjectId, usize)>,
}

impl Default for ConnectorState {
    fn default() -> Self {
        Self { kind: ConnectorKind::Straight, radius: Connector::RADIUS, anchor: None }
    }
}

pub enum ConnectorDrag {
    /// A new connector from `start`, pressed at `from`.
    New { start: ConnectorEnd, from: Point },
    /// An end of a connector: its start end if `start`.
    End { object: ObjectId, start: bool },
    /// Edit Anchor: an anchor being moved along its object's outline.
    Anchor { object: ObjectId, index: usize },
}

pub fn is_connector_tool(tool: Tool) -> bool {
    matches!(tool, Tool::Connector | Tool::EditAnchor)
}

/// The one selected connector, unlocked, with its place on the page.
fn selected_connector(state: &AppState) -> Option<(ObjectId, Connector, Affine)> {
    let [id] = state.selection.as_slice() else { return None };
    let obj = state.doc.active_page().object(*id).filter(|o| !o.locked)?;
    Some((obj.id, obj.connector.clone()?, obj.transform))
}

/// The one selected object Edit Anchor works on.
fn anchor_target(state: &AppState) -> Option<ObjectId> {
    let [id] = state.selection.as_slice() else { return None };
    state.doc.active_page().object(*id).filter(|o| !o.locked && o.can_take_anchors()).map(|o| o.id)
}

/// The picked anchor, if it is still on the selected object.
pub fn selected_anchor(state: &AppState) -> Option<(ObjectId, usize)> {
    let (id, index) = state.tools.connector.anchor?;
    let obj = state.doc.active_page().object(anchor_target(state).filter(|t| *t == id)?)?;
    (index < obj.anchor_list().len()).then_some((id, index))
}

/// Where anchor `index` of `id` is on the page.
fn anchor_point(page: &Page, id: ObjectId, index: usize) -> Option<Point> {
    let (obj, parent) = page.find(id)?;
    obj.anchor_list().get(index).map(|a| obj.anchor_place(parent, a).0)
}

/// Where `end` is and which way it leaves, for a connector placed by `transform`.
fn end_place(page: &Page, end: &ConnectorEnd, transform: Affine) -> Option<(Point, Option<Vec2>)> {
    match end {
        ConnectorEnd::Free { at } => Some((transform * *at, None)),
        ConnectorEnd::Anchored { object, anchor } => {
            let (obj, parent) = page.find(*object)?;
            let (p, out) = obj.anchor_place(parent, anchor);
            Some((p, Some(out)))
        }
    }
}

/// `end`, found on the page, as an end of a connector placed by `transform`: a free end
/// keeps its place in the connector's own space.
fn local_end(end: ConnectorEnd, transform: Affine) -> ConnectorEnd {
    match end {
        ConnectorEnd::Free { at } if transform.determinant().abs() > 1e-12 => ConnectorEnd::Free { at: transform.inverse() * at },
        end => end,
    }
}

/// A press with either tool. `tolerance` is the hit distance in points.
pub fn press(state: &mut AppState, p: Point, tolerance: f64, double: bool) -> Option<ConnectorDrag> {
    match state.tool {
        Tool::Connector => press_connector(state, p, tolerance),
        Tool::EditAnchor => press_anchor(state, p, tolerance, double),
        _ => None,
    }
}

fn press_connector(state: &mut AppState, p: Point, tolerance: f64) -> Option<ConnectorDrag> {
    let page = state.doc.active_page();
    if let Some((object, c, t)) = selected_connector(state) {
        for (end, start) in [(&c.end, false), (&c.start, true)] {
            if page.connector_end_point(end, t).is_some_and(|q| (q - p).hypot() <= tolerance) {
                return Some(ConnectorDrag::End { object, start });
            }
        }
    }
    Some(ConnectorDrag::New { start: page.connector_end_at(p, tolerance * 2.0, None), from: p })
}

fn press_anchor(state: &mut AppState, p: Point, tolerance: f64, double: bool) -> Option<ConnectorDrag> {
    if let Some(id) = anchor_target(state) {
        let page = state.doc.active_page();
        let obj = page.object(id)?;
        let near = (0..obj.anchor_list().len())
            .filter_map(|i| anchor_point(page, id, i).map(|q| (i, (q - p).hypot())))
            .filter(|(_, d)| *d <= tolerance)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if let Some(index) = near {
            if double {
                state.doc.delete_anchor(id, index);
                state.tools.connector.anchor = None;
                return None;
            }
            state.tools.connector.anchor = Some((id, index));
            state.guide_selection = None;
            return Some(ConnectorDrag::Anchor { object: id, index });
        }
        if double && obj.hit(p, tolerance) {
            state.tools.connector.anchor = state.doc.add_anchor(id, p).map(|i| (id, i));
            return None;
        }
    }
    let page = state.doc.active_page();
    let hit = page.hit_test(p, tolerance).filter(|id| page.object(*id).is_some_and(|o| o.can_take_anchors()));
    state.selection = hit.into_iter().collect();
    state.marquee_selection = None;
    state.guide_selection = None;
    state.tools.connector.anchor = None;
    None
}

/// The pointer moved to `p` while pressed; `moved` once it has gone past a click.
pub fn drag(state: &mut AppState, drag: &ConnectorDrag, p: Point, tolerance: f64, moved: bool) {
    if !moved {
        return;
    }
    match *drag {
        ConnectorDrag::New { .. } => {}
        ConnectorDrag::End { object, start } => {
            let Some((_, mut c, t)) = selected_connector(state).filter(|(id, ..)| *id == object) else { return };
            let end = local_end(state.doc.active_page().connector_end_at(p, tolerance * 2.0, Some(object)), t);
            *(if start { &mut c.start } else { &mut c.end }) = end;
            if let Some(o) = state.doc.active_page_mut().object_mut(object) {
                o.connector = Some(c);
            }
            state.doc.sync_connectors();
        }
        ConnectorDrag::Anchor { object, index } => state.doc.move_anchor(object, index, p),
    }
}

/// The press ended at `p`.
pub fn release(state: &mut AppState, drag: ConnectorDrag, p: Point, tolerance: f64, moved: bool) {
    let ConnectorDrag::New { start, .. } = drag else { return };
    if !moved {
        // A click on a connector selects it; elsewhere it clears the selection.
        let page = state.doc.active_page();
        state.selection = page.hit_test(p, tolerance).filter(|id| page.object(*id).is_some_and(|o| o.connector.is_some())).into_iter().collect();
        state.marquee_selection = None;
        state.guide_selection = None;
        return;
    }
    let end = state.doc.active_page().connector_end_at(p, tolerance * 2.0, None);
    if end == start {
        return;
    }
    let s = &state.tools.connector;
    let id = state.doc.add_connector(Connector::new(s.kind, s.radius, start, end));
    state.selection = vec![id];
    state.marquee_selection = None;
    state.guide_selection = None;
}

/// Delete removes the picked anchor. Returns whether it did.
pub fn delete_selected_anchor(state: &mut AppState) -> bool {
    if state.tool != Tool::EditAnchor {
        return false;
    }
    let Some((id, index)) = selected_anchor(state) else { return false };
    state.doc.delete_anchor(id, index);
    state.tools.connector.anchor = None;
    true
}

fn anchor_mark(painter: &egui::Painter, at: Pos2, filled: bool) {
    let d = 4.5;
    let points = vec![at + egui::vec2(0.0, -d), at + egui::vec2(d, 0.0), at + egui::vec2(0.0, d), at + egui::vec2(-d, 0.0)];
    painter.add(egui::Shape::convex_polygon(points, if filled { ACCENT } else { Color32::WHITE }, Stroke::new(1.0, if filled { Color32::WHITE } else { ACCENT })));
}

fn draw_anchors(painter: &egui::Painter, page: &Page, id: ObjectId, picked: Option<usize>, screen: &impl Fn(Point) -> Pos2) {
    let Some((obj, _)) = page.find(id) else { return };
    for i in 0..obj.anchor_list().len() {
        if let Some(p) = anchor_point(page, id, i) {
            anchor_mark(painter, screen(p), picked == Some(i));
        }
    }
}

/// What the tools show on the canvas: the anchors of the object under the pointer (or the
/// one picked), the connector being drawn and the ends of the selected connector.
pub fn draw(painter: &egui::Painter, state: &AppState, drag: Option<&ConnectorDrag>, pointer: Option<Point>, tolerance: f64, screen: impl Fn(Point) -> Pos2) {
    let page = state.doc.active_page();
    match state.tool {
        Tool::Connector => {
            let skip = selected_connector(state).map(|(id, ..)| id);
            let hover = pointer.and_then(|p| page.objects.iter().rev().find(|o| o.can_take_anchors() && page.is_selectable(o) && o.hit(p, tolerance * 2.0)).map(|o| o.id));
            if let Some(id) = hover {
                draw_anchors(painter, page, id, None, &screen);
            }
            if let (Some(ConnectorDrag::New { start, from }), Some(p)) = (drag, pointer) {
                if let Some(id) = start.object().filter(|id| Some(*id) != hover) {
                    draw_anchors(painter, page, id, None, &screen);
                }
                let a = end_place(page, start, Affine::IDENTITY).unwrap_or((*from, None));
                let b = end_place(page, &page.connector_end_at(p, tolerance * 2.0, skip), Affine::IDENTITY).unwrap_or((p, None));
                let s = &state.tools.connector;
                let path = vs_core::connector::route(s.kind, s.radius, a, b);
                crate::effect_tools::polyline(painter, &path, &screen, Stroke::new(1.0, ACCENT));
            }
            if let Some((_, c, t)) = selected_connector(state) {
                for end in [&c.start, &c.end] {
                    if let Some(p) = page.connector_end_point(end, t) {
                        node(painter, screen(p), end.object().is_some());
                    }
                }
            }
        }
        Tool::EditAnchor => {
            if let Some(id) = anchor_target(state) {
                draw_anchors(painter, page, id, selected_anchor(state).map(|(_, i)| i), &screen);
            }
        }
        _ => {}
    }
}

pub fn property_bar(ui: &mut egui::Ui, state: &mut AppState) {
    match state.tool {
        Tool::Connector => connector_bar(ui, state),
        Tool::EditAnchor => anchor_bar(ui, state),
        _ => {}
    }
    theme::vsep(ui);
    ui.label(egui::RichText::new(hint(state)).color(theme::TEXT_DIM));
}

fn connector_bar(ui: &mut egui::Ui, state: &mut AppState) {
    let selected = selected_connector(state);
    let (mut kind, mut radius) = selected.as_ref().map_or((state.tools.connector.kind, state.tools.connector.radius), |(_, c, _)| (c.kind, c.radius));
    let icons = [ICON_TRENDING_FLAT, ICON_TURN_RIGHT, ICON_ROUNDED_CORNER];
    let segments: Vec<_> = ConnectorKind::ALL.iter().zip(icons).map(|(k, icon)| (icon, k.label(), *k == kind)).collect();
    let mut changed = false;
    if let Some(i) = segmented(ui, "connector_kind", &segments) {
        changed = ConnectorKind::ALL[i] != kind;
        kind = ConnectorKind::ALL[i];
    }
    if kind == ConnectorKind::Rounded {
        theme::vsep(ui);
        let unit = state.doc.display_unit;
        let mut r = unit.from_points(radius);
        if number_row(ui, Some(ICON_ROUNDED_CORNER), "Corner radius", &mut r, unit.suffix(), 0.0..=unit.from_points(Connector::MAX_RADIUS), unit.step(), unit.decimals()) {
            radius = unit.to_points(r).clamp(0.0, Connector::MAX_RADIUS);
            changed = true;
        }
    }
    if changed {
        state.tools.connector.kind = kind;
        state.tools.connector.radius = radius;
        if let Some((id, ..)) = selected {
            state.doc.restyle_connectors(&[id], kind, radius);
        }
    }
}

fn anchor_bar(ui: &mut egui::Ui, state: &mut AppState) {
    let picked = selected_anchor(state);
    let current = picked.and_then(|(id, i)| state.doc.active_page().object(id)?.anchor_list().get(i).copied());
    let mut direction = current.map_or(AnchorDirection::Auto, |a| a.direction);
    ui.add_enabled_ui(picked.is_some(), |ui| {
        let combo = egui::ComboBox::from_id_salt("anchor_direction").selected_text(direction.label()).width(110.0).show_ui(ui, |ui| {
            for d in AnchorDirection::ALL {
                ui.selectable_value(&mut direction, d, d.label());
            }
        });
        crate::a11y::name(&combo.response, "Anchor direction");
    });
    if let (Some((id, i)), Some(a)) = (picked, current)
        && a.direction != direction
    {
        state.doc.set_anchor_direction(id, i, direction);
    }
    if icon_button(ui, ICON_DELETE, "Delete anchor", picked.is_some()).clicked() {
        delete_selected_anchor(state);
    }
}

pub fn hint(state: &AppState) -> String {
    match state.tool {
        Tool::EditAnchor if anchor_target(state).is_none() => "Click an object to edit its anchors".into(),
        Tool::EditAnchor => "Drag an anchor along the outline · double-click the outline to add one · double-click an anchor or press Delete to remove it".into(),
        _ if selected_connector(state).is_some() => "Drag an end to another anchor · drag between objects for a new connector".into(),
        _ => "Drag from one object to another to join them · an end off any object stays free".into(),
    }
}
