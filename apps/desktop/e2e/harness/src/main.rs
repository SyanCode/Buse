//! Shows the window in a plain browser, on the simulator, for tests and screenshots.
//!
//! It answers the same commands as `src-tauri`, over HTTP on this computer only.
//! Never shipped: anyone who can reach the port can drive the simulator.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use buse_core::app::{App, Request};
use buse_core::vault::MemoryVault;
use buse_simulator::{Faults, Options, Simulator};
use serde::Deserialize;
use serde_json::{Value, json};

struct Harness {
    app: App,
    window: PathBuf,
}

/// What a test does to the simulator.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
enum Trick {
    Connect {
        layer: u64,
    },
    Faults {
        offline: bool,
        refused: bool,
        lost: bool,
    },
    Fail {
        code: u32,
    },
}

type Shared = State<Arc<Harness>>;

async fn command(State(harness): Shared, Path(name): Path<String>, body: Bytes) -> Response {
    let app = &harness.app;
    let arguments: Value = serde_json::from_slice(&body).unwrap_or_default();
    let failed = |failure| (StatusCode::CONFLICT, Json(json!(failure))).into_response();
    match name.as_str() {
        "request" => match serde_json::from_value::<Request>(arguments["request"].clone()) {
            Ok(request) => match app.handle(request).await {
                Ok(answer) => Json(answer).into_response(),
                Err(failure) => failed(failure),
            },
            Err(error) => (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
        },
        "view" => Json(app.view().unwrap()).into_response(),
        "catalogue" => Json(app.catalogue()).into_response(),
        "model" => {
            let hash = arguments["hash"].as_str().unwrap_or_default();
            app.model(hash).unwrap_or_default().into_response()
        }
        "picture" => {
            let picture = app.picture().map(|(_, jpeg)| jpeg.to_vec());
            picture.unwrap_or_default().into_response()
        }
        "photo" => {
            let id = arguments["id"].as_i64().unwrap_or_default();
            app.photo(id).unwrap_or_default().into_response()
        }
        "links" => {
            let folder = "C:\\Users\\toi\\AppData\\Local\\Buse";
            Json(json!({
                "browser": true,
                "extension": format!("{folder}\\extension"),
                "assistant": format!("{folder}\\buse-mcp.exe"),
            }))
            .into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Waits for a change, at most a few seconds.
async fn changes(State(harness): Shared, Path(seen): Path<u64>) -> Json<Value> {
    let mut revisions = harness.app.revisions();
    let changed = revisions.wait_for(|revision| *revision != seen);
    // Nothing changed in time: the same number goes back.
    let _ = tokio::time::timeout(Duration::from_secs(5), changed).await;
    let revision = *harness.app.revisions().borrow();
    let picture = harness.app.picture().map(|(at, _)| at);
    Json(json!({
        "revision": revision, "picture": picture, "view": harness.app.view().unwrap(),
    }))
}

async fn trick(State(harness): Shared, Json(trick): Json<Trick>) {
    let simulator = harness.app.simulator();
    match trick {
        Trick::Connect { layer } => {
            let options = Options {
                layer: Duration::from_millis(layer),
                ..Options::default()
            };
            let simulator = Simulator::start(options).await.unwrap();
            harness.app.connect_simulator(simulator).unwrap();
        }
        Trick::Faults {
            offline,
            refused,
            lost,
        } => simulator.unwrap().set_faults(Faults {
            offline,
            commands_refused: refused,
            answers_lost: lost,
            ..Faults::default()
        }),
        Trick::Fail { code } => simulator.unwrap().machine().fail(code),
    }
}

async fn file(State(harness): Shared, uri: axum::http::Uri) -> Response {
    let name = uri.path().trim_start_matches('/');
    let name = if name.is_empty() { "index.html" } else { name };
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    match tokio::fs::read(harness.window.join(name)).await {
        Ok(content) => {
            let kind = HeaderValue::from_static(kind);
            ([(header::CONTENT_TYPE, kind)], content).into_response()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Usage: `buse-harness <port> <folder of the built window> [folder where Buse installed OrcaSlicer]`
#[tokio::main]
async fn main() {
    let mut arguments = std::env::args().skip(1);
    let port: u16 = arguments.next().expect("a port").parse().unwrap();
    let window = PathBuf::from(arguments.next().expect("the built window"));
    let folder = tempfile::tempdir().unwrap();
    let app = App::open(folder.path(), Box::new(MemoryVault::default())).unwrap();
    if let Some(folder) = arguments.next() {
        let path = buse_slicer::engine::installed(&PathBuf::from(folder));
        assert!(path.is_some(), "no OrcaSlicer in this folder");
        app.handle(Request::ChooseEngine { path }).await.unwrap();
    }
    // For the test of the browser extension, which comes in by this door.
    if let Some(folder) = std::env::var_os("BUSE_RELAY") {
        let app = app.clone();
        tokio::spawn(async move { buse_core::relay::serve(app, &PathBuf::from(folder)).await });
    }
    let router = Router::new()
        .route("/invoke/{name}", post(command))
        .route("/changes/{seen}", get(changes))
        .route("/trick", post(trick))
        .fallback(file)
        .with_state(Arc::new(Harness { app, window }));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap();
    println!("ready");
    axum::serve(listener, router).await.unwrap();
}
