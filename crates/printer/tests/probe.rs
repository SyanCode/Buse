//! Runs the whole probe against a fake printer that speaks the real protocols over real sockets.

use std::fs;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use buse_printer::access_code::AccessCode;
use buse_printer::probe::{self, MESSAGES_FILE, PICTURE_FILE, REPORT_FILE, Report};
use buse_printer::tls::{PrinterTls, bambu_lab_roots};
use buse_printer::{Ports, Target};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{RootCertStore, ServerConfig};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

const SERIAL: &str = "0300TESTSERIAL1";
const CODE: &str = "87654321";
const PICTURE: &[u8] = &[0xff, 0xd8, 1, 2, 3, 0xff, 0xd9];

/// How the fake printer answers an MQTT login.
#[derive(Clone, Copy)]
enum Login {
    ChecksCode,
    HangsUp,
}

/// Everything clients sent after a successful handshake.
type Received = Arc<Mutex<Vec<String>>>;

struct FakePrinter {
    target: Target,
    roots: RootCertStore,
    received: Received,
}

impl FakePrinter {
    /// `name` is the serial number in the certificate.
    async fn start(name: &str, login: Login) -> Self {
        let ca_key = KeyPair::generate().unwrap();
        let mut ca = CertificateParams::default();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca.distinguished_name.push(DnType::CommonName, "Test CA");
        let mut roots = RootCertStore::empty();
        roots
            .add(ca.self_signed(&ca_key).unwrap().der().clone())
            .unwrap();

        let key = KeyPair::generate().unwrap();
        let mut leaf = CertificateParams::default();
        leaf.distinguished_name.push(DnType::CommonName, name);
        let leaf: CertificateDer = leaf
            .signed_by(&key, &Issuer::new(ca, ca_key))
            .unwrap()
            .der()
            .clone();
        #[expect(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            // The printer was observed to use TLS 1.2.
            .with_protocol_versions(&[&rustls::version::TLS12])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![leaf],
                PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            )
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));

        let received = Received::default();
        let mut ports = [0; 3];
        for (service, port) in ports.iter_mut().enumerate() {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            *port = listener.local_addr().unwrap().port();
            let (acceptor, received) = (acceptor.clone(), received.clone());
            tokio::spawn(async move {
                while let Ok((tcp, _)) = listener.accept().await {
                    let (acceptor, received) = (acceptor.clone(), received.clone());
                    tokio::spawn(async move {
                        let Ok(stream) = acceptor.accept(tcp).await else {
                            return;
                        };
                        // A client that hangs up ends the service with an error, as expected.
                        let _ = match service {
                            0 => mqtt(stream, received, login).await,
                            1 => camera(stream, received).await,
                            _ => ftps(stream, acceptor, received).await,
                        };
                    });
                }
            });
        }
        let [mqtt, camera, files] = ports;
        Self {
            target: Target {
                host: Ipv4Addr::LOCALHOST,
                serial: SERIAL.into(),
                ports: Ports {
                    mqtt,
                    camera,
                    files,
                },
            },
            roots,
            received,
        }
    }

    fn received(&self) -> Vec<String> {
        self.received.lock().unwrap().clone()
    }
}

async fn read_packet(stream: &mut TlsStream<TcpStream>) -> std::io::Result<(u8, Vec<u8>)> {
    let kind = stream.read_u8().await?;
    let (mut size, mut shift) = (0_usize, 0);
    loop {
        let byte = stream.read_u8().await?;
        size |= usize::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
    }
    let mut body = vec![0; size];
    stream.read_exact(&mut body).await?;
    Ok((kind >> 4, body))
}

fn publish(message: &Value) -> Vec<u8> {
    let topic = format!("device/{SERIAL}/report");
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

async fn mqtt(
    mut stream: TlsStream<TcpStream>,
    received: Received,
    login: Login,
) -> std::io::Result<()> {
    loop {
        let (kind, body) = read_packet(&mut stream).await?;
        match kind {
            1 if matches!(login, Login::HangsUp) => return Ok(()),
            1 => {
                let accepted = body.ends_with(CODE.as_bytes());
                let answer = if accepted { 0 } else { 5 };
                stream.write_all(&[0x20, 2, 0, answer]).await?;
            }
            8 => stream.write_all(&[0x90, 3, body[0], body[1], 0]).await?,
            3 => {
                let topic_end = 2 + usize::from(u16::from_be_bytes([body[0], body[1]]));
                let topic = String::from_utf8_lossy(&body[2..topic_end]).into_owned();
                let payload = String::from_utf8_lossy(&body[topic_end..]).into_owned();
                received.lock().unwrap().push(format!("{topic} {payload}"));
                if payload.contains("get_version") {
                    let version = json!({ "info": { "command": "get_version", "module": [
                        { "name": "ota", "sw_ver": "01.05.00.00", "sn": SERIAL }
                    ] } });
                    stream.write_all(&publish(&version)).await?;
                } else {
                    let full = json!({ "print": {
                        "gcode_state": "IDLE", "gcode_file": "cadeau.3mf",
                        "nozzle_temper": 25.5, "nozzle_target_temper": 0, "bed_temper": 24.0,
                        "vt_tray": { "tray_type": "PETG" }, "fun": "3EC1AFFF9CFF",
                        // Above the 10 KB the MQTT client accepts by default.
                        "padding": vec![0; 10_000]
                    } });
                    stream.write_all(&publish(&full)).await?;
                    let partial = json!({ "print": { "nozzle_temper": 25.4 } });
                    stream.write_all(&publish(&partial)).await?;
                }
            }
            12 => stream.write_all(&[0xd0, 0]).await?,
            _ => return Ok(()),
        }
        stream.flush().await?;
    }
}

async fn camera(mut stream: TlsStream<TcpStream>, received: Received) -> std::io::Result<()> {
    let mut login = [0; 80];
    stream.read_exact(&mut login).await?;
    received.lock().unwrap().push("camera".into());
    if &login[48..56] != CODE.as_bytes() {
        return Ok(());
    }
    let mut header = [0; 16];
    header[0] = PICTURE.len() as u8;
    stream.write_all(&header).await?;
    stream.write_all(PICTURE).await?;
    stream.flush().await
}

async fn ftps(
    stream: TlsStream<TcpStream>,
    acceptor: TlsAcceptor,
    received: Received,
) -> std::io::Result<()> {
    let data = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = data.local_addr()?.port();
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220-hello\r\n220 ready\r\n").await?;
    stream.flush().await?;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let line = line.trim_end();
        received.lock().unwrap().push(line.to_owned());
        let answer = match line.split(' ').next().unwrap() {
            "USER" => "331 password".to_owned(),
            "PASS" => "230 ok".to_owned(),
            "PBSZ" | "PROT" => "200 ok".to_owned(),
            // The address is wrong on purpose: the client must not follow it.
            "PASV" => format!("227 ok (10,9,8,7,{},{})", port >> 8, port & 0xff),
            "LIST" => {
                stream.write_all(b"150 listing\r\n").await?;
                stream.flush().await?;
                let (tcp, _) = data.accept().await?;
                let mut tls = acceptor.accept(tcp).await?;
                tls.write_all(b"drwxr-xr-x 1 0 0 0 Dec 30 10:00 cache\r\n-rw-r--r-- 1 0 0 9 Dec 30 10:00 cadeau.3mf\r\n").await?;
                tls.flush().await?;
                // Hangs up without closing TLS, like many FTP servers.
                drop(tls);
                "226 done".to_owned()
            }
            "QUIT" => "221 bye".to_owned(),
            _ => "502 no".to_owned(),
        };
        stream.write_all(format!("{answer}\r\n").as_bytes()).await?;
        stream.flush().await?;
    }
}

fn output_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

async fn run_probe(printer: &FakePrinter, code: &str, folder: &std::path::Path) -> Report {
    let tls = PrinterTls::new(SERIAL, printer.roots.clone());
    let identity = probe::check_identity(&printer.target, &tls).await;
    assert!(identity.result.is_ok(), "{identity:?}");
    let report = Report {
        checks: vec![identity],
        ..Report::default()
    };
    let code = AccessCode::parse(code).unwrap();
    let listen_for = Duration::from_secs(2);
    probe::run(
        &printer.target,
        &tls,
        &code,
        folder,
        listen_for,
        report,
        |_| {},
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn reads_everything_and_asks_for_nothing_else() {
    let printer = FakePrinter::start(SERIAL, Login::ChecksCode).await;
    let folder = output_folder("complete");
    let report = run_probe(&printer, CODE, &folder).await;

    assert!(report.is_conclusive(), "{report:?}");
    assert!(
        report.checks.iter().all(|check| check.result.is_ok()),
        "{report:?}"
    );
    assert_eq!(report.firmware.as_deref(), Some("01.05.00.00"));
    assert_eq!(fs::read(folder.join(PICTURE_FILE)).unwrap(), PICTURE);

    let mut received = printer.received();
    let mut expected = vec![
        format!(
            "device/{SERIAL}/request {}",
            json!({ "info": { "sequence_id": "0", "command": "get_version" } })
        ),
        format!(
            "device/{SERIAL}/request {}",
            json!({ "pushing": {
                "sequence_id": "1", "command": "pushall", "version": 1, "push_target": 1
            } })
        ),
        "camera".into(),
        "USER bblp".into(),
        format!("PASS {CODE}"),
        "PBSZ 0".into(),
        "PROT P".into(),
        "PASV".into(),
        "LIST".into(),
        "QUIT".into(),
    ];
    received.sort();
    expected.sort();
    assert_eq!(received, expected);

    let messages = fs::read_to_string(folder.join(MESSAGES_FILE)).unwrap();
    assert_eq!(messages.lines().count(), 3);
    let report = fs::read_to_string(folder.join(REPORT_FILE)).unwrap();
    for secret in [SERIAL, CODE, "cadeau", "127.0.0.1"] {
        assert!(!messages.contains(secret), "{secret} in the messages");
        assert!(!report.contains(secret), "{secret} in the report");
    }
}

#[tokio::test]
async fn a_refused_code_is_tried_only_once() {
    let printer = FakePrinter::start(SERIAL, Login::ChecksCode).await;
    let report = run_probe(&printer, "00000000", &output_folder("refused")).await;

    assert!(!report.is_conclusive());
    let last = report.checks.last().unwrap();
    let detail = last.result.as_ref().unwrap_err();
    assert!(detail.contains("refusé le code"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn another_printer_gets_nothing() {
    let printer = FakePrinter::start("0300OTHERPRINTER", Login::ChecksCode).await;
    let tls = PrinterTls::new(SERIAL, printer.roots.clone());
    let check = probe::check_identity(&printer.target, &tls).await;
    let detail = check.result.unwrap_err();
    assert!(detail.contains("autre numéro de série"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn a_certificate_from_elsewhere_is_refused() {
    let printer = FakePrinter::start(SERIAL, Login::ChecksCode).await;
    let tls = PrinterTls::new(SERIAL, bambu_lab_roots());
    let check = probe::check_identity(&printer.target, &tls).await;
    let detail = check.result.unwrap_err();
    assert!(detail.contains("CN=Test CA"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn the_camera_is_still_tried_when_the_state_is_out_of_reach() {
    let printer = FakePrinter::start(SERIAL, Login::HangsUp).await;
    let report = run_probe(&printer, CODE, &output_folder("no-state")).await;

    assert!(!report.is_conclusive());
    let passed = |name| {
        let mut checks = report.checks.iter();
        checks.any(|check| check.name == name && check.result.is_ok())
    };
    assert!(!passed("État"));
    assert!(passed("Caméra"));
    assert!(passed("Fichiers"));
}
