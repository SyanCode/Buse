//! A fake A1 mini. It speaks the real protocols over real sockets on this computer, and proves its
//! identity with a certificate authority that only exists while it runs.
//!
//! It follows the documentation Buse was written from. It cannot prove that a real printer behaves
//! the same way.

mod camera;
mod files;
mod machine;
mod mqtt;

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{RootCertStore, ServerConfig};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

pub use machine::{Machine, Spool};

pub(crate) type Stream = TlsStream<TcpStream>;

#[derive(Clone, Debug)]
pub struct Options {
    pub serial: String,
    /// The name in the certificate. A genuine printer uses its serial number.
    pub certificate_name: String,
    pub code: String,
    /// How long a layer takes.
    pub layer: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            serial: "0300SIMULATEUR1".into(),
            certificate_name: "0300SIMULATEUR1".into(),
            code: "87654321".into(),
            layer: Duration::from_millis(400),
        }
    }
}

/// What can go wrong on purpose.
#[derive(Clone, Debug, Default)]
pub struct Faults {
    /// The network is down: connections are cut and new ones are refused.
    pub offline: bool,
    /// Developer mode is off: commands are refused with code 0502-4007.
    pub commands_refused: bool,
    /// Commands are carried out, but the answer never comes.
    pub answers_lost: bool,
    /// The MQTT service hangs up on login.
    pub state_unreachable: bool,
}

pub(crate) struct Shared {
    pub options: Options,
    pub machine: Mutex<Machine>,
    pub faults: watch::Sender<Faults>,
    /// Told when something happened that a printer reports at once.
    pub news: watch::Sender<()>,
    /// Everything clients sent after a successful handshake.
    pub received: Mutex<Vec<String>>,
    pub acceptor: TlsAcceptor,
}

impl Shared {
    pub fn machine(&self) -> MutexGuard<'_, Machine> {
        self.machine.lock().unwrap()
    }

    pub fn note(&self, line: impl Into<String>) {
        self.received.lock().unwrap().push(line.into());
    }
}

/// Stops when dropped.
pub struct Simulator {
    pub mqtt_port: u16,
    pub camera_port: u16,
    pub files_port: u16,
    roots: RootCertStore,
    shared: Arc<Shared>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Simulator {
    fn drop(&mut self) {
        // Connections already open end with the services they came from.
        self.shared
            .faults
            .send_modify(|faults| faults.offline = true);
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Simulator {
    pub async fn start(options: Options) -> std::io::Result<Self> {
        let (roots, acceptor) = identity(&options.certificate_name);
        let shared = Arc::new(Shared {
            options,
            machine: Mutex::default(),
            faults: watch::Sender::new(Faults::default()),
            news: watch::Sender::new(()),
            received: Mutex::default(),
            acceptor,
        });
        let mut tasks = Vec::new();
        let mut ports = [0; 3];
        for (service, port) in ports.iter_mut().enumerate() {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
            *port = listener.local_addr()?.port();
            tasks.push(tokio::spawn(serve(service, listener, Arc::clone(&shared))));
        }
        let ticking = Arc::clone(&shared);
        tasks.push(tokio::spawn(async move {
            let mut clock = tokio::time::interval(ticking.options.layer / 4);
            loop {
                clock.tick().await;
                ticking.machine().tick();
            }
        }));
        let [mqtt_port, camera_port, files_port] = ports;
        Ok(Self {
            mqtt_port,
            camera_port,
            files_port,
            roots,
            shared,
            tasks,
        })
    }

    pub fn options(&self) -> &Options {
        &self.shared.options
    }

    /// The only authority that vouches for this printer.
    pub fn roots(&self) -> RootCertStore {
        self.roots.clone()
    }

    pub fn received(&self) -> Vec<String> {
        self.shared.received.lock().unwrap().clone()
    }

    pub fn set_faults(&self, faults: Faults) {
        self.shared.faults.send_replace(faults);
    }

    pub fn machine(&self) -> MutexGuard<'_, Machine> {
        self.shared.machine()
    }

    /// Stops the print with this error, and reports it without waiting for the next report.
    pub fn fail(&self, error: u32) {
        self.machine().fail(error);
        self.shared.news.send_replace(());
    }
}

fn identity(name: &str) -> (RootCertStore, TlsAcceptor) {
    let ca_key = KeyPair::generate().expect("a key can be generated");
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.distinguished_name
        .push(DnType::CommonName, "Buse simulator");
    let root = ca.self_signed(&ca_key).expect("the parameters are valid");
    let mut roots = RootCertStore::empty();
    roots.add(root.der().clone()).expect("a valid root");

    let key = KeyPair::generate().expect("a key can be generated");
    let mut leaf = CertificateParams::default();
    leaf.distinguished_name.push(DnType::CommonName, name);
    let leaf: CertificateDer = leaf
        .signed_by(&key, &Issuer::new(ca, ca_key))
        .expect("the parameters are valid")
        .der()
        .clone();
    // Same choice as buse-printer. See docs/decisions.md.
    #[expect(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        // The printer was observed by others to use TLS 1.2.
        .with_protocol_versions(&[&rustls::version::TLS12])
        .expect("ring supports TLS 1.2")
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf],
            PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
        )
        .expect("the key matches the certificate");
    (roots, TlsAcceptor::from(Arc::new(config)))
}

async fn serve(service: usize, listener: TcpListener, shared: Arc<Shared>) {
    while let Ok((tcp, _)) = listener.accept().await {
        let mut faults = shared.faults.subscribe();
        if faults.borrow().offline {
            continue;
        }
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let session = async {
                let Ok(stream) = shared.acceptor.accept(tcp).await else {
                    return;
                };
                // A client that hangs up ends the service with an error, as expected.
                let _ = match service {
                    0 => mqtt::serve(stream, &shared).await,
                    1 => camera::serve(stream, &shared).await,
                    _ => files::serve(stream, &shared).await,
                };
            };
            tokio::select! {
                () = session => {}
                _ = faults.wait_for(|faults| faults.offline) => {}
            }
        });
    }
}
