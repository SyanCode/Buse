//! Proves that the device at the other end is the expected printer before anything is sent to it.
//!
//! A printer's certificate is signed by Bambu Lab and carries the serial number as its common name.
//! We connect by IP address, so the usual host name check cannot work. It is replaced here by a
//! check of the serial number. The chain, the dates and the handshake signature are checked as usual.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::verify_server_cert_signed_by_trust_anchor;
use rustls::crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, OtherError, RootCertStore,
    SignatureScheme,
};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use x509_parser::prelude::{FromDer, X509Certificate};

use crate::Target;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const BAMBU_LAB_ROOTS: &[u8] = include_bytes!("../certs/bambu-lab-roots.pem");

/// The root certificates of Bambu Lab, as published in Bambu Studio.
pub fn bambu_lab_roots() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    for certificate in CertificateDer::pem_slice_iter(BAMBU_LAB_ROOTS) {
        roots
            .add(certificate.expect("the embedded certificates are valid PEM"))
            .expect("the embedded certificates are valid roots");
    }
    roots
}

#[derive(Debug)]
struct WrongPrinter;

impl std::fmt::Display for WrongPrinter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the certificate belongs to another serial number")
    }
}

impl std::error::Error for WrongPrinter {}

/// What the device showed, kept to explain a refusal. It holds no serial number.
#[derive(Clone, Debug)]
pub struct CertificateSummary {
    pub issuer: String,
    pub valid_until: String,
    pub version: u32,
}

#[derive(Debug)]
struct PrinterVerifier {
    serial: String,
    roots: RootCertStore,
    provider: Arc<CryptoProvider>,
    seen: Arc<Mutex<Option<CertificateSummary>>>,
}

impl ServerCertVerifier for PrinterVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let (_, certificate) =
            X509Certificate::from_der(end_entity).map_err(|_| CertificateError::BadEncoding)?;
        *self.seen.lock().unwrap() = Some(CertificateSummary {
            issuer: certificate.issuer().to_string(),
            valid_until: certificate.validity().not_after.to_string(),
            version: certificate.version().0 + 1,
        });
        verify_server_cert_signed_by_trust_anchor(
            &ParsedCertificate::try_from(end_entity)?,
            &self.roots,
            intermediates,
            now,
            self.provider.signature_verification_algorithms.all,
        )?;
        let mut names = certificate.subject().iter_common_name();
        let name = names.next().and_then(|name| name.as_str().ok());
        if name != Some(self.serial.as_str()) || names.next().is_some() {
            return Err(CertificateError::Other(OtherError(Arc::new(WrongPrinter))).into());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Opens connections that only succeed with the expected printer.
#[derive(Clone)]
pub struct PrinterTls {
    config: Arc<ClientConfig>,
    seen: Arc<Mutex<Option<CertificateSummary>>>,
}

impl PrinterTls {
    pub fn new(serial: &str, roots: RootCertStore) -> Self {
        // Deprecated only for its lack of post-quantum key exchange. See docs/decisions.md.
        #[expect(deprecated)]
        let provider = Arc::new(ring::default_provider());
        let seen = Arc::default();
        let verifier = PrinterVerifier {
            serial: serial.to_owned(),
            roots,
            provider: provider.clone(),
            seen: Arc::clone(&seen),
        };
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring supports the default protocol versions")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        Self {
            config: Arc::new(config),
            seen,
        }
    }

    pub(crate) fn config(&self) -> Arc<ClientConfig> {
        Arc::clone(&self.config)
    }

    /// The last certificate shown, accepted or not.
    pub fn certificate(&self) -> Option<CertificateSummary> {
        self.seen.lock().unwrap().clone()
    }

    /// Once this returns, the identity of the printer is proven.
    pub(crate) async fn connect(
        &self,
        target: &Target,
        port: u16,
    ) -> io::Result<TlsStream<TcpStream>> {
        let connect = async {
            let tcp = TcpStream::connect((target.host, port)).await?;
            self.wrap(target, tcp).await
        };
        timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "pas de réponse"))?
    }

    pub(crate) async fn wrap(
        &self,
        target: &Target,
        tcp: TcpStream,
    ) -> io::Result<TlsStream<TcpStream>> {
        let name = ServerName::IpAddress(target.host.into());
        TlsConnector::from(self.config()).connect(name, tcp).await
    }

    /// Checks the printer's identity and hangs up. Nothing is sent after the handshake.
    pub async fn verify_identity(&self, target: &Target) -> io::Result<()> {
        self.connect(target, target.ports.mqtt).await.map(drop)
    }

    /// Whether a connection failed because a genuine printer with another serial number answered.
    pub(crate) fn is_wrong_printer(error: &io::Error) -> bool {
        let error = error.get_ref().and_then(|error| error.downcast_ref());
        matches!(
            error,
            Some(rustls::Error::InvalidCertificate(CertificateError::Other(OtherError(reason))))
                if reason.is::<WrongPrinter>()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_roots_load() {
        assert_eq!(bambu_lab_roots().len(), 5);
    }
}
