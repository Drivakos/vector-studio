//! On Windows, builds the app icon into `vector-studio.exe`, so Explorer, the Start menu and
//! shortcuts show it. Other platforms get their icon from the package (see `.github/scripts`).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/vector-studio.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon/vector-studio.ico")
            .compile_for("vector-studio")
            .expect("could not build the icon into the .exe");
    }
}
