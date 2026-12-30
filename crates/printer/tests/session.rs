//! Follows and drives the simulator the way the application does.

use std::net::Ipv4Addr;
use std::time::Duration;

use buse_printer::access_code::AccessCode;
use buse_printer::camera::Camera;
use buse_printer::command::{Command, Outcome};
use buse_printer::session::{Link, Session, Update};
use buse_printer::tls::PrinterTls;
use buse_printer::{Ports, Target, files};
use buse_simulator::{Faults, Options, Simulator};

async fn simulator() -> (Simulator, Target, PrinterTls, AccessCode) {
    let options = Options {
        layer: Duration::from_millis(40),
        ..Options::default()
    };
    let simulator = Simulator::start(options).await.unwrap();
    let serial = simulator.options().serial.clone();
    let target = Target {
        host: Ipv4Addr::LOCALHOST,
        serial: serial.clone(),
        ports: Ports {
            mqtt: simulator.mqtt_port,
            camera: simulator.camera_port,
            files: simulator.files_port,
        },
    };
    let tls = PrinterTls::new(&serial, simulator.roots());
    let code = AccessCode::parse(&simulator.options().code).unwrap();
    (simulator, target, tls, code)
}

async fn wait(session: &Session, wanted: impl Fn(&Update) -> bool) -> Update {
    let mut updates = session.updates();
    let found = tokio::time::timeout(Duration::from_secs(10), updates.wait_for(|u| wanted(u)));
    found.await.expect("in time").unwrap().clone()
}

#[tokio::test]
async fn a_lost_connection_comes_back_with_a_full_state() {
    let (simulator, target, tls, code) = simulator().await;
    let session = Session::start(target, tls, code);
    let online = wait(&session, |update| update.link == Link::Online).await;
    assert_eq!(online.state.unwrap().spool.unwrap().material, "PETG");

    simulator.set_faults(Faults {
        offline: true,
        ..Faults::default()
    });
    let lost = wait(&session, |update| update.link == Link::Lost).await;
    assert!(lost.state.is_some(), "the last state stays, with its age");
    assert_eq!(session.send(Command::Pause).await, Outcome::NotConnected);

    simulator.machine().spool = None;
    simulator.set_faults(Faults::default());
    let back = wait(&session, |update| update.link == Link::Online).await;
    assert_eq!(back.state.unwrap().spool, None);
}

#[tokio::test]
async fn a_refused_code_is_final() {
    let (simulator, target, tls, _) = simulator().await;
    let session = Session::start(target, tls, AccessCode::parse("00000000").unwrap());
    wait(&session, |update| update.link == Link::CodeRefused).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(session.updates().borrow().link, Link::CodeRefused);
    assert_eq!(simulator.received(), Vec::<String>::new());
}

#[tokio::test]
async fn commands_say_what_became_of_them() {
    let (simulator, target, tls, code) = simulator().await;
    let session = Session::start(target, tls, code);
    wait(&session, |update| update.link == Link::Online).await;

    assert_eq!(session.send(Command::Light(false)).await, Outcome::Accepted);
    wait(&session, |update| {
        update.state.as_ref().unwrap().light == Some(false)
    })
    .await;
    // Nothing is printing.
    let refused = Outcome::Refused { code: None };
    assert_eq!(session.send(Command::Pause).await, refused);

    simulator.set_faults(Faults {
        commands_refused: true,
        ..Faults::default()
    });
    let refused = Outcome::Refused {
        code: Some("0502-4007".into()),
    };
    assert_eq!(session.send(Command::Light(true)).await, refused);
}

#[tokio::test]
async fn a_lost_answer_does_not_send_the_command_again() {
    let (simulator, target, tls, code) = simulator().await;
    let session = Session::start(target, tls, code);
    wait(&session, |update| update.link == Link::Online).await;
    simulator.set_faults(Faults {
        answers_lost: true,
        ..Faults::default()
    });
    assert_eq!(
        session.send(Command::Light(false)).await,
        Outcome::Unconfirmed
    );
    let sent = simulator.received();
    let commands = sent.iter().filter(|line| line.contains("ledctrl"));
    assert_eq!(commands.count(), 1);
}

#[tokio::test]
async fn a_command_without_an_answer_does_not_hold_back_the_next_one() {
    let (simulator, target, tls, code) = simulator().await;
    let session = Session::start(target, tls, code);
    wait(&session, |update| update.link == Link::Online).await;
    simulator.set_faults(Faults {
        answers_lost: true,
        ..Faults::default()
    });
    let began = std::time::Instant::now();
    tokio::join!(session.send(Command::Light(false)), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        simulator.set_faults(Faults::default());
        // Nothing is printing, so the simulator refuses. What matters is how fast.
        session.send(Command::Stop).await;
        assert!(began.elapsed() < Duration::from_secs(2));
    });
}

#[tokio::test]
async fn a_file_arrives_whole() {
    let (simulator, target, tls, code) = simulator().await;
    let content: Vec<u8> = (0..300_000_u32).map(|n| (n % 251) as u8).collect();
    let mut last = 0;
    let name = "buse-test.gcode.3mf";
    files::upload(&target, &tls, &code, name, &content, |sent| last = sent)
        .await
        .unwrap();
    assert_eq!(last, content.len());
    assert!(simulator.machine().files[name] == content);

    let sent = simulator.received().len();
    let refused = files::upload(&target, &tls, &code, "../x", &content, |_| {}).await;
    assert!(refused.is_err());
    assert_eq!(simulator.received().len(), sent);
}

#[tokio::test]
async fn the_camera_keeps_sending() {
    let (_simulator, target, tls, code) = simulator().await;
    let mut camera = Camera::open(&target, &tls, &code).await.unwrap();
    for _ in 0..2 {
        assert!(camera.next().await.unwrap().starts_with(&[0xff, 0xd8]));
    }
}
