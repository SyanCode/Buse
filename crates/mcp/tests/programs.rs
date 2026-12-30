//! The two programs, talking to an application on the simulator.

use std::io;
use std::path::Path;
use std::time::Duration;

use buse_core::app::App;
use buse_core::relay;
use buse_core::vault::MemoryVault;
use buse_mcp::{browser, server};
use buse_simulator::{Options, Simulator};
use serde_json::{Value, json};

async fn application(folder: &Path) -> App {
    let app = App::open(folder, Box::new(MemoryVault::default())).unwrap();
    app.connect_simulator(Simulator::start(Options::default()).await.unwrap())
        .unwrap();
    let (server, home) = (app.clone(), folder.to_owned());
    tokio::spawn(async move { relay::serve(server, &home).await });
    while !folder.join("relay.json").exists() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    app
}

async fn talk(folder: &Path, messages: &[Value]) -> Vec<Value> {
    let input: String = messages
        .iter()
        .map(|message| format!("{message}\n"))
        .collect();
    let mut output = Vec::new();
    server::run(folder, input.as_bytes(), &mut output)
        .await
        .unwrap();
    let output = String::from_utf8(output).unwrap();
    output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn call(id: u32, tool: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool } })
}

#[tokio::test]
async fn a_conversation_with_an_assistant() {
    let folder = tempfile::tempdir().unwrap();
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {} } });
    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let answers = talk(folder.path(), &[hello, ready, call(2, "printer_status")]).await;
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(answers[1]["result"]["isError"], true);

    let app = application(folder.path()).await;
    let calls = [
        call(3, "printer_status"),
        call(4, "camera_snapshot"),
        call(5, "request_print"),
        call(6, "open_download"),
    ];
    let answers = talk(folder.path(), &calls).await;
    let content = |index: usize| &answers[index]["result"]["content"][0];
    assert!(
        content(0)["text"]
            .as_str()
            .unwrap()
            .contains("\"simulated\":true")
    );
    assert_eq!(content(1)["type"], "image");
    assert_eq!(answers[2]["result"]["isError"], true);
    assert_eq!(answers[3]["error"]["code"], -32602);
    assert_eq!(app.view().unwrap()["calls"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_download_opens_the_application_first() {
    let folder = tempfile::tempdir().unwrap();
    let part = folder.path().join("pièce.obj");
    std::fs::write(
        &part,
        "v 0 0 0\nv 9 0 0\nv 0 9 0\nv 0 0 9\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n",
    )
    .unwrap();
    let message = json!({ "path": part, "source": { "site": "exemple.fr" } });
    let nobody = || Err(io::ErrorKind::NotFound.into());
    let answer = browser::open(folder.path(), message.clone(), nobody).await;
    assert_eq!(answer, json!({ "error": "closed" }));

    let home = folder.path().to_owned();
    let start = move || {
        tokio::spawn(async move { std::mem::forget(application(&home).await) });
        Ok(())
    };
    let answer = browser::open(folder.path(), message, start).await;
    assert_eq!(answer, json!({ "opened": true }));
}
