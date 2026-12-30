//! Just enough of an MQTT broker for one client at a time.

use std::io;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use crate::{Shared, Stream};

const REFUSED: u32 = 0x0502_4007;
/// Longer than the application's refresh: what happens before the answer must look right too.
const REFLECTION: Duration = Duration::from_millis(250);

async fn read_packet(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<(u8, Vec<u8>)> {
    let kind = stream.read_u8().await?;
    let (mut size, mut shift) = (0_usize, 0);
    loop {
        let byte = stream.read_u8().await?;
        size |= usize::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
        if shift > 21 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    if size > 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; size];
    stream.read_exact(&mut body).await?;
    Ok((kind >> 4, body))
}

fn publish(serial: &str, message: &Value) -> Vec<u8> {
    let topic = format!("device/{serial}/report");
    let mut body = (topic.len() as u16).to_be_bytes().to_vec();
    body.extend(topic.as_bytes());
    body.extend(message.to_string().as_bytes());
    let mut packet = vec![0x30];
    let mut size = body.len();
    while size > 0x7f {
        packet.push((size & 0x7f) as u8 | 0x80);
        size >>= 7;
    }
    packet.push(size as u8);
    packet.extend(body);
    packet
}

/// The fields of `now` that differ from `before`.
fn changes(before: &Value, now: &Value) -> Value {
    let changed = now.as_object().into_iter().flatten();
    changed
        .filter(|(key, value)| before[key.as_str()] != **value)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

pub async fn serve(stream: Stream, shared: &Shared) -> io::Result<()> {
    let (mut reader, mut writer) = tokio::io::split(stream);
    let (packets, mut inbox) = mpsc::channel(16);
    let reading = async move {
        while let Ok(packet) = read_packet(&mut reader).await {
            if packets.send(packet).await.is_err() {
                break;
            }
        }
    };
    let answering = async {
        let serial = &shared.options.serial;
        let mut known: Option<Value> = None;
        let mut clock = tokio::time::interval(shared.options.layer / 4);
        let mut news = shared.news.subscribe();
        loop {
            tokio::select! {
                packet = inbox.recv() => {
                    let Some((kind, body)) = packet else { return Ok(()) };
                    match kind {
                        1 if shared.faults.borrow().state_unreachable => return Ok(()),
                        1 => {
                            let accepted = body.ends_with(shared.options.code.as_bytes());
                            let answer = if accepted { 0 } else { 5 };
                            writer.write_all(&[0x20, 2, 0, answer]).await?;
                        }
                        8 if body.len() >= 2 => {
                            writer.write_all(&[0x90, 3, body[0], body[1], 0]).await?;
                        }
                        3 if body.len() >= 2 => {
                            let topic = 2 + usize::from(u16::from_be_bytes([body[0], body[1]]));
                            let payload = body.get(topic..).unwrap_or_default();
                            let text = String::from_utf8_lossy(payload).into_owned();
                            let name = String::from_utf8_lossy(body.get(2..topic).unwrap_or_default());
                            shared.note(format!("{name} {text}"));
                            let request: Value = serde_json::from_slice(payload).unwrap_or_default();
                            if request["print"].is_object() {
                                tokio::time::sleep(REFLECTION).await;
                            }
                            for message in answers(&request, shared, &mut known) {
                                writer.write_all(&publish(serial, &message)).await?;
                            }
                        }
                        12 => writer.write_all(&[0xd0, 0]).await?,
                        _ => return Ok(()),
                    }
                    writer.flush().await?;
                }
                Ok(()) = news.changed() => clock.reset_immediately(),
                _ = clock.tick(), if known.is_some() => {
                    let now = shared.machine().report();
                    let mut update = changes(known.as_ref().unwrap_or(&Value::Null), &now);
                    if update.as_object().is_some_and(|update| !update.is_empty()) {
                        update["command"] = "push_status".into();
                        writer.write_all(&publish(serial, &json!({ "print": update }))).await?;
                        writer.flush().await?;
                    }
                    known = Some(now);
                }
            }
        }
    };
    tokio::select! {
        result = answering => result,
        () = reading => Ok(()),
    }
}

fn answers(request: &Value, shared: &Shared, known: &mut Option<Value>) -> Vec<Value> {
    if request["info"]["command"] == "get_version" {
        return vec![json!({ "info": { "command": "get_version", "module": [
            { "name": "ota", "sw_ver": "01.05.00.00", "sn": shared.options.serial }
        ] } })];
    }
    if request["pushing"]["command"] == "pushall" {
        let report = shared.machine().report();
        *known = Some(report.clone());
        let mut full = report;
        full["command"] = "push_status".into();
        // A real report is above the 10 KB an MQTT client accepts by default.
        full["padding"] = vec![0; 10_000].into();
        return vec![json!({ "print": full })];
    }
    let Some(section) = ["print", "system"]
        .into_iter()
        .find(|key| request[key].is_object())
    else {
        return Vec::new();
    };
    let body = &request[section];
    let faults = shared.faults.borrow().clone();
    let mut answer = json!({ "command": body["command"], "sequence_id": body["sequence_id"] });
    if faults.commands_refused {
        answer["err_code"] = REFUSED.into();
    } else {
        let done = shared.machine().obey(body);
        answer["result"] = if done { "success" } else { "fail" }.into();
    }
    if faults.answers_lost {
        return Vec::new();
    }
    vec![json!({ section: answer })]
}
