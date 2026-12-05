//! The app icon, built from `assets/icon/` by `examples/make_icons.rs`: the window (and Dock)
//! icon and the picture in the About box.

/// Edge to edge, as Windows and Linux draw icons.
const PNG: &[u8] = include_bytes!("../assets/icon/png/vector-studio-256.png");
/// Inside the margin macOS icons keep, so the Dock shows it at the size of other apps' icons.
#[cfg(target_os = "macos")]
const PNG_MACOS: &[u8] = include_bytes!("../assets/icon/png/vector-studio-macos-512.png");

/// The icon for the window: the taskbar on Windows and Linux, the Dock on macOS.
pub fn window_icon() -> egui::IconData {
    #[cfg(target_os = "macos")]
    let png = PNG_MACOS;
    #[cfg(not(target_os = "macos"))]
    let png = PNG;
    decode(png)
}

/// The icon edge to edge, for drawing inside the window.
pub fn image() -> egui::ColorImage {
    let icon = decode(PNG);
    egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba)
}

fn decode(png: &[u8]) -> egui::IconData {
    eframe::icon_data::from_png_bytes(png).expect("the bundled icon is a valid PNG")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_decode_square() {
        let icon = window_icon();
        assert_eq!(icon.width, icon.height);
        assert!(icon.width >= 256);
        assert_eq!(image().size, [256, 256]);
    }

    #[test]
    fn edge_to_edge_icon_fills_its_corner_area_but_the_macos_one_keeps_a_margin() {
        let opaque = |icon: &egui::IconData, x: u32, y: u32| icon.rgba[((y * icon.width + x) * 4 + 3) as usize] > 0;
        let full = decode(PNG);
        // 10% in from the corner is inside the rounded body edge to edge...
        assert!(opaque(&full, full.width / 10, full.height / 2));
        // ...and outside it on macOS, where the body is 824/1024 of the canvas.
        #[cfg(target_os = "macos")]
        {
            let mac = decode(PNG_MACOS);
            assert!(!opaque(&mac, mac.width / 20, mac.height / 2));
            assert!(opaque(&mac, mac.width / 2, mac.height / 2));
        }
    }
}
