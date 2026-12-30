//! The window of Buse. Every rule lives in `buse-core`; this only passes messages.

// A console would open next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;

use std::path::PathBuf;
use std::time::Duration;

use buse_core::app::{App, Failure, Request};
use buse_core::relay;
use buse_core::vault::SystemVault;
use serde_json::{Value, json};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter as _, Manager as _, State, WindowEvent};

/// The shortest time between two refreshes of the window.
const REFRESH: Duration = Duration::from_millis(100);

struct Folder(PathBuf);

#[tauri::command]
async fn request(app: State<'_, App>, request: Request) -> Result<Option<String>, Failure> {
    app.handle(request).await
}

#[tauri::command]
fn view(app: State<App>) -> Result<Value, Failure> {
    app.view()
}

#[tauri::command]
fn catalogue(app: State<App>) -> Value {
    app.catalogue()
}

/// An empty answer means there is nothing to show.
#[tauri::command(async)]
fn model(app: State<App>, hash: String) -> Response {
    Response::new(app.model(&hash).unwrap_or_default())
}

#[tauri::command]
fn picture(app: State<App>) -> Response {
    let picture = app.picture().map(|(_, jpeg)| jpeg.to_vec());
    Response::new(picture.unwrap_or_default())
}

#[tauri::command]
fn photo(app: State<App>, id: i64) -> Response {
    Response::new(app.photo(id).unwrap_or_default())
}

/// How the browser and an assistant reach Buse on this computer.
#[tauri::command]
fn links(handle: AppHandle, folder: State<Folder>) -> Value {
    let extension = handle.path().resource_dir().ok();
    let extension = extension.map(|resources| resources.join("extension"));
    json!({
        "extension": extension.filter(|folder| folder.is_dir()),
        "browser": browser::is_linked(&folder.0),
        "assistant": browser::helper("buse-mcp"),
    })
}

#[tauri::command]
fn link_browser(folder: State<Folder>, on: bool) -> Result<(), Failure> {
    browser::link(&folder.0, on).map_err(Failure::from)
}

fn come_forward(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        // At worst, the window stays behind.
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

async fn refresh(handle: AppHandle, app: App) {
    let mut revisions = app.revisions();
    let mut asked = Value::Null;
    while revisions.changed().await.is_ok() {
        if let Ok(view) = app.view() {
            if view["asked"] != asked && !view["asked"].is_null() {
                come_forward(&handle);
            }
            asked = view["asked"].clone();
            let _ = handle.emit("view", view);
        }
        tokio::time::sleep(REFRESH).await;
    }
}

async fn send_pictures(handle: AppHandle, app: App) {
    while app.pictures().await {
        let _ = handle.emit("picture", ());
    }
}

fn main() {
    tauri::Builder::default()
        // Two copies would fight over the same printer and the same data.
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            come_forward(handle);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|tauri| {
            let folder = relay::data_folder().ok_or("no folder for the application's data")?;
            std::fs::create_dir_all(&folder)?;
            let app =
                tauri::async_runtime::block_on(async { App::open(&folder, Box::new(SystemVault)) })
                    .map_err(|failure| format!("{failure:?}"))?;
            tauri.manage(app.clone());
            tauri.manage(Folder(folder.clone()));
            let handle = tauri.handle().clone();
            tauri::async_runtime::spawn(refresh(handle.clone(), app.clone()));
            tauri::async_runtime::spawn(send_pictures(handle, app.clone()));
            tauri::async_runtime::spawn(async move {
                // Without it, Buse still prints: only the browser and assistants are cut off.
                let _ = relay::serve(app, &folder).await;
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Resized(_)) {
                let _ = window.emit("minimized", window.is_minimized().unwrap_or(false));
            }
        })
        .invoke_handler(tauri::generate_handler![
            request,
            view,
            catalogue,
            model,
            picture,
            photo,
            links,
            link_browser
        ])
        .run(tauri::generate_context!())
        .expect("the window can open");
}
