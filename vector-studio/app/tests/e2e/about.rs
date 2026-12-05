//! Help > About: the app icon beside the version.

use egui_kittest::kittest::Queryable;

use crate::support::E2e;

#[test]
fn about_box_shows_the_app_icon_and_version() {
    let mut app = E2e::new();
    app.menu(&["Help", "About Vector Studio"]);
    assert!(app.exists(&format!("Vector Studio {}", env!("CARGO_PKG_VERSION"))), "version line");

    let icon = app.h.get_by_label("Vector Studio icon").rect();
    assert!((icon.width() - 64.0).abs() < 0.5 && (icon.height() - 64.0).abs() < 0.5, "64 pt icon: {icon:?}");

    // Points in the icon's 100-unit drawing (see app/assets/icon/icon.svg), as fractions of its side.
    let ppp = app.h.ctx.pixels_per_point();
    let img = app.h.render().expect("render");
    let at = |fx: f32, fy: f32| {
        let p = icon.min + egui::vec2(fx, fy) * icon.size();
        img.get_pixel((p.x * ppp) as u32, (p.y * ppp) as u32).0
    };
    let [r, g, b, _] = at(0.12, 0.5);
    assert!(r < 40 && g < 40 && b < 40, "black ground: {:?}", [r, g, b]);
    let [r, g, b, _] = at(0.46, 0.43);
    assert!(r > 220 && g > 220 && b > 220, "white nib: {:?}", [r, g, b]);
    let [r, g, b, _] = at(0.394, 0.316);
    assert!(r > 200 && (70..160).contains(&g) && b < 80, "orange collar: {:?}", [r, g, b]);
}
