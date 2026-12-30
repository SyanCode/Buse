//! Runs the whole probe against the simulator, over real sockets.

use std::fs;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;

use buse_printer::access_code::AccessCode;
use buse_printer::probe::{self, MESSAGES_FILE, PICTURE_FILE, REPORT_FILE, Report};
use buse_printer::tls::{PrinterTls, bambu_lab_roots};
use buse_printer::{Ports, Target};
use buse_simulator::{Faults, Options, Simulator};
use serde_json::json;

const SERIAL: &str = "0300TESTSERIAL1";
const CODE: &str = "87654321";

struct FakePrinter {
    target: Target,
    simulator: Simulator,
}

impl FakePrinter {
    /// `name` is the serial number in the certificate.
    async fn start(name: &str) -> Self {
        let options = Options {
            serial: SERIAL.into(),
            certificate_name: name.into(),
            code: CODE.into(),
            ..Options::default()
        };
        let simulator = Simulator::start(options).await.unwrap();
        simulator
            .machine()
            .files
            .insert("cadeau.3mf".into(), Vec::new());
        Self {
            target: Target {
                host: Ipv4Addr::LOCALHOST,
                serial: SERIAL.into(),
                ports: Ports {
                    mqtt: simulator.mqtt_port,
                    camera: simulator.camera_port,
                    files: simulator.files_port,
                },
            },
            simulator,
        }
    }

    fn received(&self) -> Vec<String> {
        self.simulator.received()
    }
}

fn output_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

async fn run_probe(printer: &FakePrinter, code: &str, folder: &std::path::Path) -> Report {
    let tls = PrinterTls::new(SERIAL, printer.simulator.roots());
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
    let printer = FakePrinter::start(SERIAL).await;
    let folder = output_folder("complete");
    let report = run_probe(&printer, CODE, &folder).await;

    assert!(report.is_conclusive(), "{report:?}");
    assert!(
        report.checks.iter().all(|check| check.result.is_ok()),
        "{report:?}"
    );
    assert_eq!(report.firmware.as_deref(), Some("01.05.00.00"));
    let picture = fs::read(folder.join(PICTURE_FILE)).unwrap();
    assert!(picture.starts_with(&[0xff, 0xd8]));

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
        "TYPE I".into(),
        "PASV".into(),
        "LIST".into(),
        "QUIT".into(),
    ];
    received.sort();
    expected.sort();
    assert_eq!(received, expected);

    let messages = fs::read_to_string(folder.join(MESSAGES_FILE)).unwrap();
    assert!(messages.lines().count() >= 2);
    let report = fs::read_to_string(folder.join(REPORT_FILE)).unwrap();
    for secret in [SERIAL, CODE, "cadeau", "127.0.0.1"] {
        assert!(!messages.contains(secret), "{secret} in the messages");
        assert!(!report.contains(secret), "{secret} in the report");
    }
}

#[tokio::test]
async fn a_refused_code_is_tried_only_once() {
    let printer = FakePrinter::start(SERIAL).await;
    let report = run_probe(&printer, "00000000", &output_folder("refused")).await;

    assert!(!report.is_conclusive());
    let last = report.checks.last().unwrap();
    let detail = last.result.as_ref().unwrap_err();
    assert!(detail.contains("refusé le code"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn another_printer_gets_nothing() {
    let printer = FakePrinter::start("0300OTHERPRINTER").await;
    let tls = PrinterTls::new(SERIAL, printer.simulator.roots());
    let check = probe::check_identity(&printer.target, &tls).await;
    let detail = check.result.unwrap_err();
    assert!(detail.contains("autre numéro de série"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn a_certificate_from_elsewhere_is_refused() {
    let printer = FakePrinter::start(SERIAL).await;
    let tls = PrinterTls::new(SERIAL, bambu_lab_roots());
    let check = probe::check_identity(&printer.target, &tls).await;
    let detail = check.result.unwrap_err();
    assert!(detail.contains("CN=Buse simulator"), "{detail}");
    assert_eq!(printer.received(), Vec::<String>::new());
}

#[tokio::test]
async fn the_camera_is_still_tried_when_the_state_is_out_of_reach() {
    let printer = FakePrinter::start(SERIAL).await;
    printer.simulator.set_faults(Faults {
        state_unreachable: true,
        ..Faults::default()
    });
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
