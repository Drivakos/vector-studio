//! Connector and Edit Anchor tools: a connector dragged between two objects stays on their
//! anchors as they move, its kind set on the property bar and its ends dragged to other
//! places; Edit Anchor moves, turns, adds and deletes anchors.

use egui::{Key, Modifiers};
use vector_studio::toolbox::Tool;
use vs_core::kurbo::{PathEl, Point};
use vs_core::{AnchorDirection, Connector, ConnectorEnd, ConnectorKind, Object, ObjectId};

use crate::support::{E2e, temp_dir};

fn object(app: &E2e, id: ObjectId) -> &Object {
    app.objects().iter().find(|o| o.id == id).expect("on the page")
}

fn connector(app: &E2e, id: ObjectId) -> Connector {
    object(app, id).connector.clone().expect("a connector")
}

/// The first and last points of the connector, on the page.
fn ends(app: &E2e, id: ObjectId) -> (Point, Point) {
    let points = points(app, id);
    (points[0], *points.last().unwrap())
}

fn points(app: &E2e, id: ObjectId) -> Vec<Point> {
    object(app, id).world_path().elements().iter().filter_map(PathEl::end_point).collect()
}

fn near(a: Point, b: Point) -> bool {
    (a - b).hypot() < 0.5
}

fn inked(px: [u8; 4]) -> bool {
    px[..3].iter().all(|v| *v < 180)
}

#[test]
fn connector_tool_joins_objects_and_follows_them() {
    let mut app = E2e::new();
    let dir = temp_dir("connectors");
    let a = app.draw_rect(100.0, 100.0, 200.0, 200.0);
    let b = app.draw_rect(400.0, 300.0, 500.0, 400.0);
    app.click("Connector");
    assert_eq!(app.state().tool, Tool::Connector);
    assert!(app.is_selected("Straight connector"));

    // From the right side of one box to the left side of the other.
    app.drag_doc((201.0, 151.0), (399.0, 349.0));
    assert_eq!(app.objects().len(), 3);
    let id = *app.ids().last().unwrap();
    assert_eq!(app.selection(), vec![id], "the new connector is selected");
    assert_eq!(object(&app, id).label(), "Connector");
    let c = connector(&app, id);
    assert_eq!((c.start.object(), c.end.object()), (Some(a), Some(b)), "on both boxes");
    let (s, e) = ends(&app, id);
    assert!(near(s, Point::new(200.0, 150.0)) && near(e, Point::new(400.0, 350.0)), "on their anchors: {s:?} {e:?}");
    app.pick_tool();
    app.click_doc(700.0, 700.0);
    let px = app.pixels_in(296.0, 246.0, 304.0, 254.0);
    assert!(px.iter().copied().any(inked), "drawn on the canvas: {:?}", px.iter().map(|p| p[0]).min());

    // Moving a box takes the connector along, in one undo step.
    app.drag_doc((450.0, 400.0), (450.0, 500.0));
    assert!(near(ends(&app, id).1, Point::new(400.0, 450.0)), "{:?}", ends(&app, id));
    app.shortcut(Modifiers::COMMAND, Key::Z);
    assert!(near(ends(&app, id).1, Point::new(400.0, 350.0)), "undo: {:?}", ends(&app, id));

    // A click with the tool selects a connector; the property bar changes its kind.
    app.click("Connector");
    app.click_doc(300.0, 250.0);
    assert_eq!(app.selection(), vec![id]);
    app.click("Right-angle connector");
    assert_eq!(connector(&app, id).kind, ConnectorKind::RightAngle);
    let route = points(&app, id);
    assert!(route.len() > 2 && route.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "level and upright: {route:?}");
    app.click("Rounded right-angle connector");
    let unit = app.doc().display_unit;
    app.fill("Corner radius", &unit.from_points(4.0).to_string());
    let c = connector(&app, id);
    assert_eq!(c.kind, ConnectorKind::Rounded);
    assert!((c.radius - 4.0).abs() < 1e-6);
    assert!(object(&app, id).world_path().elements().iter().any(|el| matches!(el, PathEl::CurveTo(..))), "rounded corners");

    // Dragging an end off the boxes leaves it free there.
    app.drag_doc((400.0, 350.0), (600.0, 600.0));
    let c = connector(&app, id);
    assert_eq!(c.start.object(), Some(a));
    assert!(matches!(c.end, ConnectorEnd::Free { .. }));
    assert!(near(ends(&app, id).1, Point::new(600.0, 600.0)), "{:?}", ends(&app, id));
    // And back onto the other box, to its nearest anchor.
    app.drag_doc((600.0, 600.0), (450.0, 301.0));
    assert_eq!(connector(&app, id).end.object(), Some(b));
    assert!(near(ends(&app, id).1, Point::new(450.0, 300.0)), "the top anchor: {:?}", ends(&app, id));

    // A short drag in empty space draws nothing; a drag off both boxes a free connector.
    app.click_doc(700.0, 100.0);
    assert!(app.selection().is_empty(), "a click on nothing clears the selection");
    app.drag_doc((700.0, 100.0), (800.0, 100.0));
    assert_eq!(app.objects().len(), 4);

    let path = dir.join("connectors.vstudio");
    app.script.borrow_mut().save_paths.push_back(path.clone());
    app.shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
    let back = vs_io::open_document(&path).unwrap();
    assert_eq!(back.active_page().objects[2].connector, Some(connector(&app, id)), "saved with the drawing");
}

#[test]
fn edit_anchor_tool_moves_adds_and_deletes_anchors() {
    let mut app = E2e::new();
    let a = app.draw_rect(100.0, 100.0, 200.0, 200.0);
    app.draw_rect(400.0, 100.0, 500.0, 200.0);
    app.click("Connector");
    app.drag_doc((200.0, 150.0), (400.0, 150.0));
    let id = *app.ids().last().unwrap();

    app.flyout_tool("Connector", "Edit Anchor");
    assert_eq!(app.state().tool, Tool::EditAnchor);
    assert!(!app.is_enabled("Delete anchor (property bar)"), "no anchor picked");
    app.click_doc(100.0, 120.0);
    assert_eq!(app.selection(), vec![a], "a click on the outline picks the object");

    // The anchor slides along the outline and the connector follows, one undo step.
    app.drag_doc((200.0, 150.0), (210.0, 180.0));
    assert!(near(ends(&app, id).0, Point::new(200.0, 180.0)), "{:?}", ends(&app, id));
    app.shortcut(Modifiers::COMMAND, Key::Z);
    assert!(near(ends(&app, id).0, Point::new(200.0, 150.0)), "undo: {:?}", ends(&app, id));
    app.drag_doc((200.0, 150.0), (210.0, 180.0));

    app.click("Anchor direction");
    app.click("Up");
    let anchors = object(&app, a).anchor_list();
    assert_eq!(anchors[1].direction, AnchorDirection::Up);
    assert!(matches!(connector(&app, id).start, ConnectorEnd::Anchored { anchor, .. } if anchor == anchors[1]), "the connector keeps it");

    // Double-click the outline: a new anchor there, picked; Delete removes it.
    app.double_click_doc(130.0, 200.0);
    assert_eq!(object(&app, a).anchor_list().len(), 5);
    assert!(app.is_enabled("Delete anchor (property bar)"));
    app.key(Key::Delete);
    assert_eq!(object(&app, a).anchor_list().len(), 4);
    assert_eq!(app.objects().len(), 3, "the object stays");

    // Double-click the connector's anchor: gone, and the connector comes free there.
    app.double_click_doc(200.0, 180.0);
    assert_eq!(object(&app, a).anchor_list().len(), 3);
    assert!(matches!(connector(&app, id).start, ConnectorEnd::Free { .. }));
    assert!(near(ends(&app, id).0, Point::new(200.0, 180.0)), "{:?}", ends(&app, id));
}

/// The first and last points of `id`, inside groups too.
fn ends_anywhere(app: &E2e, id: ObjectId) -> (Point, Point) {
    let (o, parent) = app.doc().active_page().find(id).expect("on the page");
    let mut path = o.world_path();
    path.apply_affine(parent);
    let points: Vec<Point> = path.elements().iter().filter_map(PathEl::end_point).collect();
    (points[0], *points.last().unwrap())
}

#[test]
fn delete_with_edit_anchor_removes_the_anchor_not_a_guideline_selected_before() {
    let mut app = E2e::new();
    app.click("Rulers");
    let ruler = egui::pos2(app.at(300.0, 0.0).x, app.state().canvas_rect.min.y - 10.0);
    app.drag_screen(ruler, app.at(300.0, 500.0));
    let a = app.draw_rect(100.0, 100.0, 200.0, 200.0);
    app.menu(&["Edit", "Select All", "Guidelines"]);
    assert_eq!(app.state().selected_guides(), vec![0]);

    app.flyout_tool("Connector", "Edit Anchor");
    app.click_doc(100.0, 120.0);
    assert_eq!(app.selection(), vec![a]);
    assert!(app.state().selected_guides().is_empty(), "picking an object drops the guideline selection");
    app.click_doc(200.0, 150.0);
    app.key(Key::Delete);
    assert_eq!(object(&app, a).anchor_list().len(), 3, "the anchor goes");
    assert_eq!(app.doc().active_page().guides.len(), 1, "the guideline stays");
}

#[test]
fn a_grouped_connector_follows_and_combine_keeps_the_combined_curve() {
    let mut app = E2e::new();
    let a = app.draw_rect(100.0, 100.0, 200.0, 200.0);
    app.draw_rect(400.0, 300.0, 500.0, 400.0);
    app.click("Connector");
    app.drag_doc((200.0, 150.0), (400.0, 350.0));
    let id = *app.ids().last().unwrap();

    // Group the connector with one box, then move the other box: the connector follows.
    app.pick_tool();
    app.click_doc(300.0, 250.0);
    app.hold(Modifiers::SHIFT);
    app.click_doc(100.0, 150.0);
    app.release_mods();
    assert_eq!(app.selection().len(), 2);
    app.shortcut(Modifiers::COMMAND, Key::G);
    assert_eq!(app.objects().len(), 2, "one group and the other box");
    app.click_doc(700.0, 700.0);
    app.drag_doc((450.0, 400.0), (450.0, 500.0));
    assert!(near(ends_anywhere(&app, id).1, Point::new(400.0, 450.0)), "{:?}", ends_anywhere(&app, id));
    assert!(near(ends_anywhere(&app, id).0, Point::new(200.0, 150.0)), "{:?}", ends_anywhere(&app, id));

    // Combine a box into a connector (picked last, so it is the target): the result
    // keeps both outlines.
    app.shortcut(Modifiers::COMMAND, Key::Z);
    app.shortcut(Modifiers::COMMAND, Key::Z);
    assert_eq!(app.objects().len(), 3, "ungrouped again");
    app.click_doc(450.0, 400.0);
    app.hold(Modifiers::SHIFT);
    app.click_doc(300.0, 250.0);
    app.release_mods();
    assert_eq!(app.state().shaping_target(), Some(id), "the connector is the target");
    app.shortcut(Modifiers::COMMAND, Key::L);
    assert_eq!(app.objects().len(), 2);
    assert!(app.ids().contains(&id), "combined into the connector");
    assert!(app.objects().iter().all(|o| o.connector.is_none()), "no connector left to route over it");
    app.wait(0.1);
    let combined = app.objects().iter().find(|o| o.id != a).unwrap();
    let r = combined.world_bounds();
    assert!(r.x0 < 201.0 && r.x1 > 499.0 && r.y1 > 399.0, "both outlines stay: {r:?}");
}

#[test]
fn a_duplicated_group_keeps_its_connector_on_the_copied_boxes() {
    let mut app = E2e::new();
    app.draw_rect(100.0, 100.0, 200.0, 200.0);
    app.draw_rect(400.0, 300.0, 500.0, 400.0);
    app.click("Connector");
    app.drag_doc((200.0, 150.0), (400.0, 350.0));
    let original = *app.ids().last().unwrap();
    app.pick_tool();
    app.shortcut(Modifiers::COMMAND, Key::A);
    app.shortcut(Modifiers::COMMAND, Key::G);
    assert_eq!(app.objects().len(), 1, "one group");

    app.shortcut(Modifiers::COMMAND, Key::D);
    assert_eq!(app.objects().len(), 2, "the group and its copy");
    app.click("Ungroup (⌘U)");
    let members = app.selection();
    assert_eq!(members.len(), 3, "the copy's boxes and connector");
    let line = *members.iter().find(|id| object(&app, **id).connector.is_some()).expect("the copied connector");
    let c = connector(&app, line);
    assert!(members.contains(&c.start.object().unwrap()) && members.contains(&c.end.object().unwrap()), "on the copied boxes, not the originals");
    let [dx, dy] = app.state().prefs.duplicate_offset;
    let (s, e) = ends(&app, line);
    assert!(near(s, Point::new(200.0 + dx, 150.0 + dy)) && near(e, Point::new(400.0 + dx, 350.0 + dy)), "{s:?} {e:?}");

    // Moving a copied box moves the copied connector only.
    let before = ends_anywhere(&app, original);
    let box_b = c.end.object().unwrap();
    let b = object(&app, box_b).world_bounds();
    app.click_doc(700.0, 700.0);
    app.drag_doc((b.center().x, b.y1), (b.center().x, b.y1 + 100.0));
    assert!(near(ends(&app, line).1, Point::new(400.0 + dx, 450.0 + dy)), "{:?}", ends(&app, line));
    assert_eq!(ends_anywhere(&app, original), before, "the original connector stays");
}
