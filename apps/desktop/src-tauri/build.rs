fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "request",
        "view",
        "catalogue",
        "model",
        "picture",
        "photo",
        "links",
        "link_browser",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("the Tauri configuration is valid");
}
