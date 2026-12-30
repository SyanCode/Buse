//! The whole application on the simulator. Prints are sliced by the real OrcaSlicer when
//! `BUSE_ORCA` gives its folder (see `crates/slicer/tests/orca.rs`); otherwise those are skipped.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use buse_core::app::{App, Failure, Request};
use buse_core::mesh::Mesh;
use buse_core::relay::{self, Call, Caller};
use buse_core::vault::MemoryVault;
use buse_simulator::{Faults, Options, Simulator};
use buse_slicer::engine;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::OnceCell;
use tokio::time::timeout;

static ENGINE: OnceCell<Option<PathBuf>> = OnceCell::const_new();

async fn engine() -> Option<PathBuf> {
    let engine = ENGINE.get_or_init(|| async {
        let folder = PathBuf::from(std::env::var_os("BUSE_ORCA")?);
        match engine::installed(&folder) {
            Some(engine) => Some(engine),
            None => Some(engine::install(&folder, |_| ()).await.unwrap()),
        }
    });
    let engine = engine.await.clone();
    if engine.is_none() {
        eprintln!("skipped: BUSE_ORCA is not set");
    }
    engine
}

fn request(value: Value) -> Request {
    serde_json::from_value(value).unwrap()
}

async fn ask(app: &App, value: Value) -> Option<String> {
    app.handle(request(value)).await.unwrap()
}

async fn wait(app: &App, what: &str, done: impl Fn(&Value) -> bool) -> Value {
    let mut revisions = app.revisions();
    let waiting = async {
        loop {
            let view = app.view().unwrap();
            if done(&view) {
                return view;
            }
            revisions.changed().await.unwrap();
        }
    };
    match timeout(Duration::from_secs(90), waiting).await {
        Ok(view) => view,
        Err(_) => panic!("{what} never came: {:#}", app.view().unwrap()),
    }
}

fn open(folder: &Path) -> App {
    App::open(folder, Box::new(MemoryVault::default())).unwrap()
}

/// A box of this size, in millimetres.
fn write_box(path: &Path, size: [f32; 3]) {
    let [x, y, z] = size;
    let corner = |n: usize| {
        let on = |bit: usize, length: f32| if n >> bit & 1 == 1 { length } else { 0.0 };
        [on(0, x), on(1, y), on(2, z)]
    };
    let faces = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ];
    let triangles = faces.map(|face| face.map(corner)).to_vec();
    fs::write(path, Mesh { triangles }.to_stl()).unwrap();
}

fn spool(material: &str, color: &str) -> Value {
    json!({ "do": "saveSpool", "spool": {
        "id": 0, "material": material, "brand": "Marque", "colorName": "Orange", "color": color,
        "transparent": false, "remaining": 500.0, "nozzle": null,
    } })
}

async fn simulator(layer: u64) -> Simulator {
    let options = Options {
        layer: Duration::from_millis(layer),
        ..Options::default()
    };
    Simulator::start(options).await.unwrap()
}

/// Connected to the simulator, with a sliced box and the mounted spool declared.
async fn ready(folder: &TempDir, engine: &Path, layer: u64) -> App {
    let app = open(folder.path());
    app.connect_simulator(simulator(layer).await).unwrap();
    ask(&app, json!({ "do": "chooseEngine", "path": engine })).await;
    ask(&app, spool("petg", "F07522")).await;
    let part = folder.path().join("Crochet.stl");
    write_box(&part, [20.0, 20.0, 3.0]);
    ask(
        &app,
        json!({ "do": "import", "path": part, "replace": true }),
    )
    .await;
    wait(&app, "the printer", |view| {
        view["printer"]["link"] == "online"
    })
    .await;
    ask(&app, json!({ "do": "slice" })).await;
    wait(&app, "the slice", |view| {
        !view["slicing"]["result"].is_null()
    })
    .await;
    ask(&app, json!({ "do": "declare" })).await;
    wait(&app, "the declared spool", |view| {
        level(view, "declared") == "ok"
    })
    .await;
    app
}

fn level(view: &Value, subject: &str) -> String {
    let checks = view["checks"].as_array().unwrap();
    let check = checks.iter().find(|check| check["id"] == subject);
    check
        .map_or("absent", |check| check["level"].as_str().unwrap())
        .to_owned()
}

fn print(ticket: &str) -> Request {
    request(json!({ "do": "print", "ticket": ticket, "answers": {
        "emptyPlate": true, "rightSpool": true, "flowing": true,
    } }))
}

async fn start(app: &App) {
    let ticket = ask(app, json!({ "do": "check" })).await.unwrap();
    app.handle(print(&ticket)).await.unwrap();
}

#[tokio::test]
async fn a_print_from_the_file_to_the_history() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let app = ready(&folder, &engine, 60).await;

    // Every question needs an answer, and a ticket is only good once.
    let ticket = ask(&app, json!({ "do": "check" })).await.unwrap();
    let unanswered = json!({ "do": "print", "ticket": ticket, "answers": { "rightSpool": true } });
    let refused = app.handle(request(unanswered)).await;
    assert_eq!(refused, Err(Failure::NotAnswered));
    assert_eq!(app.handle(print(&ticket)).await, Err(Failure::Expired));

    start(&app).await;
    let view = wait(&app, "the question", |view| view["job"]["sticks"] == false).await;
    assert_eq!(view["job"]["status"], "running");
    assert_eq!(view["job"]["title"], "Crochet");
    ask(&app, json!({ "do": "sticks" })).await;
    let view = wait(&app, "the end", |view| view["job"]["status"] == "finished").await;
    let id = view["job"]["id"].as_i64().unwrap();
    wait(&app, "the photo", |view| view["job"]["photo"] == true).await;
    assert!(app.photo(id).unwrap().starts_with(&[0xff, 0xd8]));
    // The simulator uses no filament.
    assert_eq!(view["spools"][0]["remaining"], 500.0);

    let judge = json!({ "do": "judge", "id": id, "verdict": "bad", "reason": "Coin décollé" });
    ask(&app, judge).await;
    ask(&app, json!({ "do": "again", "id": id })).await;
    let view = wait(&app, "the new slice", |view| !view["checks"].is_null()).await;
    assert_eq!(view["history"][0]["reason"], "Coin décollé");
    assert!(view["job"].is_null());
    // The spool was already confirmed; the plate never is.
    assert_eq!(level(&view, "rightSpool"), "absent");
    assert_eq!(level(&view, "emptyPlate"), "ask");
}

#[tokio::test]
async fn a_change_after_the_list_cancels_it() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let app = ready(&folder, &engine, 60).await;
    let ticket = ask(&app, json!({ "do": "check" })).await.unwrap();
    ask(&app, spool("pla", "FFFFFF")).await;
    ask(&app, json!({ "do": "mount", "id": 2 })).await;
    assert_eq!(app.handle(print(&ticket)).await, Err(Failure::Expired));

    // Sliced again for the new spool, but the printer still believes in the old one.
    let view = wait(&app, "the new slice", |view| !view["checks"].is_null()).await;
    assert_eq!(level(&view, "filament"), "ok");
    assert_eq!(level(&view, "declared"), "block");
    let ticket = ask(&app, json!({ "do": "check" })).await.unwrap();
    assert_eq!(app.handle(print(&ticket)).await, Err(Failure::Blocked));
    let commands = app.simulator().unwrap().received();
    let started = commands
        .iter()
        .any(|command| format!("{command:?}").contains("project_file"));
    assert!(!started);
}

#[tokio::test]
async fn a_refused_start_leaves_no_print_behind() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let app = ready(&folder, &engine, 60).await;
    let simulator = app.simulator().unwrap();
    simulator.set_faults(Faults {
        commands_refused: true,
        ..Faults::default()
    });
    start(&app).await;
    let view = wait(&app, "the refusal", |view| {
        view["launch"]["kind"] == "refused"
    })
    .await;
    assert_eq!(view["launch"]["code"], "0502-4007");
    assert!(view["job"].is_null());
    assert_eq!(view["history"], json!([]));
}

#[tokio::test]
async fn a_lost_answer_is_settled_by_looking_at_the_printer() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let app = ready(&folder, &engine, 100).await;
    let simulator = app.simulator().unwrap();
    simulator.set_faults(Faults {
        answers_lost: true,
        ..Faults::default()
    });
    start(&app).await;
    let running = |view: &Value| view["printing"] == true && view["job"]["status"] == "running";
    wait(&app, "the print", running).await;
    simulator.set_faults(Faults::default());

    ask(&app, json!({ "do": "stop" })).await;
    let view = wait(&app, "the stop", |view| view["job"]["status"] == "stopped").await;
    assert!(view["launch"].is_null() || view["launch"]["kind"] == "unconfirmed");
}

#[tokio::test]
async fn the_plate_and_the_spool_survive_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let part = folder.path().join("Crochet.stl");
    write_box(&part, [20.0, 30.0, 10.0]);
    let app = open(folder.path());
    ask(&app, spool("petg", "F07522")).await;
    ask(
        &app,
        json!({ "do": "import", "path": part, "replace": true }),
    )
    .await;
    ask(&app, json!({ "do": "duplicate", "id": 1 })).await;
    ask(&app, json!({ "do": "setQuality", "quality": "strong" })).await;
    // Opening another file never changes the spool.
    ask(
        &app,
        json!({ "do": "import", "path": part, "replace": false }),
    )
    .await;
    let before = app.view().unwrap();
    drop(app);

    let after = open(folder.path()).view().unwrap();
    assert_eq!(after["plate"]["items"].as_array().unwrap().len(), 3);
    for part in ["items", "quality", "hold", "changes"] {
        assert_eq!(after["plate"][part], before["plate"][part]);
    }
    assert_eq!(after["mounted"], before["mounted"]);
    let items = after["plate"]["items"].as_array().unwrap();
    assert!(items.iter().all(|item| item["fits"] == true));
}

#[tokio::test]
async fn outsiders_can_prepare_but_not_print() {
    let folder = tempfile::tempdir().unwrap();
    let app = open(folder.path());
    app.connect_simulator(simulator(60).await).unwrap();
    wait(&app, "the printer", |view| {
        view["printer"]["link"] == "online"
    })
    .await;
    let (server, home) = (app.clone(), folder.path().to_owned());
    tokio::spawn(async move { relay::serve(server, &home).await.unwrap() });
    while !folder.path().join("relay.json").exists() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let call = async |caller, tool: &str, arguments: Value| {
        let call = json!({ "tool": tool, "arguments": arguments });
        let call: Call = serde_json::from_value(call).unwrap();
        let answer = relay::ask(folder.path(), caller, call).await.unwrap();
        answer.map_err(|refusal| refusal.code)
    };
    let part = folder.path().join("Crochet.stl");
    write_box(&part, [20.0, 20.0, 3.0]);
    let path = json!({ "path": part });

    let status = call(Caller::Claude, "printer_status", json!({}))
        .await
        .unwrap();
    assert_eq!(status["simulated"], true);
    let picture = call(Caller::Claude, "camera_snapshot", json!({}))
        .await
        .unwrap();
    assert!(picture["jpeg"].as_str().unwrap().len() > 100);
    let parts = call(Caller::Claude, "import_model", path.clone())
        .await
        .unwrap();
    assert_eq!(parts["parts"][0]["name"]["untrusted_text"], "Crochet");
    for answer in [status, parts].map(|answer| answer.to_string()) {
        for private in [
            "87654321",
            "SIMULATEUR",
            "127.0.0.1",
            folder.path().to_str().unwrap(),
        ] {
            assert!(!answer.contains(private), "{private} in {answer}");
        }
    }

    let disabled = |code: &str| Err(code.to_owned());
    for tool in [
        "request_print",
        "pause_print",
        "resume_print",
        "request_stop",
    ] {
        assert_eq!(
            call(Caller::Claude, tool, json!({})).await,
            disabled("disabled")
        );
    }
    // A browser only opens files, and an assistant cannot pretend to be a download.
    assert_eq!(
        call(Caller::Browser, "printer_status", json!({})).await,
        disabled("invalid")
    );
    assert_eq!(
        call(Caller::Claude, "open_download", path.clone()).await,
        disabled("invalid")
    );

    let mut download = path;
    download["source"] = json!({ "site": "exemple.fr", "url": "javascript:alert(1)" });
    call(Caller::Browser, "open_download", download)
        .await
        .unwrap();
    let view = app.view().unwrap();
    assert_eq!(
        view["plate"]["source"],
        json!({ "site": "exemple.fr", "url": null })
    );
    assert!(view["slicing"]["since"].is_null() && view["slicing"]["result"].is_null());
    assert_eq!(view["asked"], "prepare");
    let calls = view["calls"].as_array().unwrap();
    assert_eq!(calls.len(), 10);
    assert_eq!(calls[0]["source"], "browser");

    let preferences =
        json!({ "do": "setPreferences", "preferences": { "assistantActions": true } });
    ask(&app, preferences).await;
    assert_eq!(
        call(Caller::Claude, "request_print", json!({})).await,
        disabled("not_sliced")
    );
    call(Caller::Claude, "set_light", json!({ "on": false }))
        .await
        .unwrap();
}
