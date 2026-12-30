//! Takes pictures with the printer's camera.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use zeroize::Zeroizing;

use crate::access_code::AccessCode;
use crate::tls::PrinterTls;
use crate::{Target, USER};

const LOGIN_SIZE: usize = 80;
const HEADER_SIZE: usize = 16;
const MAX_PICTURE: usize = 5 * 1024 * 1024;
const PICTURE_TIMEOUT: Duration = Duration::from_secs(20);

fn login(code: &AccessCode) -> Zeroizing<[u8; LOGIN_SIZE]> {
    let mut packet = Zeroizing::new([0; LOGIN_SIZE]);
    packet[0..4].copy_from_slice(&0x40_u32.to_le_bytes());
    packet[4..8].copy_from_slice(&0x3000_u32.to_le_bytes());
    packet[16..16 + USER.len()].copy_from_slice(USER.as_bytes());
    let code = code.expose().as_bytes();
    packet[48..48 + code.len()].copy_from_slice(code);
    packet
}

/// An open camera. The printer sends pictures until it is dropped.
pub struct Camera {
    stream: TlsStream<TcpStream>,
}

impl Camera {
    pub async fn open(target: &Target, tls: &PrinterTls, code: &AccessCode) -> io::Result<Self> {
        let mut stream = tls.connect(target, target.ports.camera).await?;
        stream.write_all(&login(code)[..]).await?;
        stream.flush().await?;
        Ok(Self { stream })
    }

    /// Waits for the next JPEG picture.
    pub async fn next(&mut self) -> io::Result<Vec<u8>> {
        match timeout(PICTURE_TIMEOUT, self.read()).await {
            Ok(Err(error)) if error.kind() == io::ErrorKind::UnexpectedEof => Err(io::Error::new(
                error.kind(),
                "la caméra a fermé la connexion avant d'envoyer une image",
            )),
            Ok(result) => result,
            Err(_) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "la caméra n'a pas envoyé d'image à temps",
            )),
        }
    }

    async fn read(&mut self) -> io::Result<Vec<u8>> {
        let mut header = [0; HEADER_SIZE];
        self.stream.read_exact(&mut header).await?;
        let size = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
        if size == 0 || size > MAX_PICTURE {
            return Err(invalid("taille d'image inattendue"));
        }
        let mut picture = vec![0; size];
        self.stream.read_exact(&mut picture).await?;
        if !picture.starts_with(&[0xff, 0xd8]) || !picture.ends_with(&[0xff, 0xd9]) {
            return Err(invalid("les données reçues ne sont pas une image JPEG"));
        }
        Ok(picture)
    }
}

pub async fn take_picture(
    target: &Target,
    tls: &PrinterTls,
    code: &AccessCode,
) -> io::Result<Vec<u8>> {
    Camera::open(target, tls, code).await?.next().await
}

fn invalid(detail: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_matches_the_documented_layout() {
        let packet = login(&AccessCode::parse("12345678").unwrap());
        assert_eq!(packet[0..8], [0x40, 0, 0, 0, 0, 0x30, 0, 0]);
        assert_eq!(packet[8..16], [0; 8]);
        assert_eq!(&packet[16..20], b"bblp");
        assert_eq!(packet[20..48], [0; 28]);
        assert_eq!(&packet[48..56], b"12345678");
        assert_eq!(packet[56..80], [0; 24]);
    }
}
