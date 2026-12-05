//! Renders the SVG icon masters in `app/assets/icon/` into the files each platform uses:
//! `AppIcon.icns` (macOS), `vector-studio.ico` (Windows), `png/vector-studio-<size>.png`
//! (Linux, the window icon, the About box) and `png/vector-studio-macos-512.png` (the Dock
//! icon set at run time). The outputs are committed; run this after changing a master:
//!
//!     cargo run -p vector-studio --example make_icons
//!
//! `icon.svg` draws the sizes above 32 px, `icon-small.svg` (simpler, heavier) 32 px and below.

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::ExtendedColorType;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use resvg::{tiny_skia, usvg};

/// Sizes at or below this use the small master.
const SMALL_MAX: u32 = 32;
/// macOS icons sit inside a margin: Apple's grid puts an 824 px body on a 1024 px canvas.
const MAC_BODY: f32 = 824.0 / 1024.0;

const PNG_SIZES: [u32; 9] = [16, 24, 32, 48, 64, 128, 256, 512, 1024];
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

struct Masters {
    large: usvg::Tree,
    small: usvg::Tree,
}

impl Masters {
    /// RGBA pixels (not premultiplied) of the icon at `size`, its body scaled to `body` of the canvas.
    fn render(&self, size: u32, body: f32) -> Vec<u8> {
        let tree = if size <= SMALL_MAX { &self.small } else { &self.large };
        let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("icon size is not zero");
        let side = size as f32 * body;
        let scale = side / tree.size().width();
        let offset = (size as f32 - side) / 2.0;
        let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(offset, offset);
        resvg::render(tree, transform, &mut pixmap.as_mut());
        pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect()
    }
}

fn load(path: &Path) -> Result<usvg::Tree, Box<dyn std::error::Error>> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(usvg::Tree::from_data(&data, &usvg::Options::default())?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon");
    let masters = Masters { large: load(&dir.join("icon.svg"))?, small: load(&dir.join("icon-small.svg"))? };

    let png_dir = dir.join("png");
    fs::create_dir_all(&png_dir)?;
    for size in PNG_SIZES {
        let path = png_dir.join(format!("vector-studio-{size}.png"));
        image::save_buffer(&path, &masters.render(size, 1.0), size, size, ExtendedColorType::Rgba8)?;
    }
    // The Dock icon the app sets at run time: with the macOS margin, like the .icns.
    let path = png_dir.join("vector-studio-macos-512.png");
    image::save_buffer(&path, &masters.render(512, MAC_BODY), 512, 512, ExtendedColorType::Rgba8)?;

    let pixels: Vec<(u32, Vec<u8>)> = ICO_SIZES.iter().map(|&s| (s, masters.render(s, 1.0))).collect();
    let frames = pixels
        .iter()
        .map(|(s, px)| IcoFrame::as_png(px, *s, *s, ExtendedColorType::Rgba8))
        .collect::<Result<Vec<_>, _>>()?;
    IcoEncoder::new(BufWriter::new(fs::File::create(dir.join("vector-studio.ico"))?)).encode_images(&frames)?;

    use icns::IconType::*;
    let mut family = icns::IconFamily::new();
    for (pixels, kind) in [
        (16, RGBA32_16x16),
        (32, RGBA32_16x16_2x),
        (32, RGBA32_32x32),
        (64, RGBA32_32x32_2x),
        (128, RGBA32_128x128),
        (256, RGBA32_128x128_2x),
        (256, RGBA32_256x256),
        (512, RGBA32_256x256_2x),
        (512, RGBA32_512x512),
        (1024, RGBA32_512x512_2x),
    ] {
        let image = icns::Image::from_data(icns::PixelFormat::RGBA, pixels, pixels, masters.render(pixels, MAC_BODY))?;
        family.add_icon_with_type(&image, kind)?;
    }
    family.write(BufWriter::new(fs::File::create(dir.join("AppIcon.icns"))?))?;

    println!("wrote icons to {}", dir.display());
    Ok(())
}
