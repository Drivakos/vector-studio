//! Vector Studio: a native vector illustration app.

use vector_studio::{Startup, VectorStudioApp};

fn main() -> eframe::Result {
    // First: when the installer or an update starts the app to run a hook, this does it and
    // exits. In a build that was not installed (`cargo run`) it does nothing.
    velopack::VelopackApp::build().run();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Vector Studio")
            .with_icon(vector_studio::icon::window_icon())
            // The app draws its own title bar and toolbar, as the reference app's unified
            // toolbar does: content runs under a transparent title bar.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([800.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Vector Studio",
        options,
        Box::new(|cc| {
            let startup = Startup {
                native_menu: true,
                // `vector-studio path/to/file.vstudio` opens that file.
                open: std::env::args_os().nth(1).map(std::path::PathBuf::from),
            };
            Ok(Box::new(VectorStudioApp::new(cc, startup)))
        }),
    )
}
