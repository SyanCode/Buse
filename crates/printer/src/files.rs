//! Lists the root of the printer's storage over implicit FTPS. Nothing here can write or delete.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use zeroize::Zeroizing;

use crate::access_code::AccessCode;
use crate::tls::PrinterTls;
use crate::{Target, USER};

const LISTING_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_LISTING: u64 = 1024 * 1024;
const MAX_LINE: u64 = 4096;
const MAX_REPLY_LINES: usize = 100;

/// Returns the number of entries. The names are private and are not kept.
pub async fn count_root_entries(
    target: &Target,
    tls: &PrinterTls,
    code: &AccessCode,
) -> io::Result<usize> {
    timeout(LISTING_TIMEOUT, list(target, tls, code))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "pas de réponse à temps"))?
}

async fn list(target: &Target, tls: &PrinterTls, code: &AccessCode) -> io::Result<usize> {
    let mut control = Control {
        stream: BufReader::new(tls.connect(target, target.ports.files).await?),
    };
    control.expect(&[220]).await?;
    control.send(&format!("USER {USER}"), &[331]).await?;
    let password = Zeroizing::new(format!("PASS {}", code.expose()));
    control.send(&password, &[230]).await?;
    control.send("PBSZ 0", &[200]).await?;
    control.send("PROT P", &[200]).await?;
    let port = passive_port(&control.send("PASV", &[227]).await?)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "réponse PASV illisible"))?;

    // The address in the reply is ignored: only the printer we verified is contacted.
    let data = TcpStream::connect(SocketAddr::from((target.host, port))).await?;
    control.send("LIST", &[125, 150]).await?;
    let data = tls.wrap(target, data).await?;
    let mut listing = Vec::new();
    match data.take(MAX_LISTING).read_to_end(&mut listing).await {
        // Many FTP servers hang up without closing TLS properly. The reply below tells if the
        // listing is complete.
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
        result => {
            result?;
        }
    }
    control.expect(&[226, 250]).await?;
    let _ = control.send("QUIT", &[221]).await;
    Ok(count_entries(&String::from_utf8_lossy(&listing)))
}

fn count_entries(listing: &str) -> usize {
    listing
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with("total "))
        .count()
}

struct Control {
    stream: BufReader<TlsStream<TcpStream>>,
}

impl Control {
    async fn send(&mut self, command: &str, expected: &[u16]) -> io::Result<String> {
        let line = Zeroizing::new(format!("{command}\r\n"));
        self.stream.write_all(line.as_bytes()).await?;
        self.stream.flush().await?;
        self.expect(expected).await
    }

    /// Reads one reply, which may span several lines, and returns its last line.
    async fn expect(&mut self, expected: &[u16]) -> io::Result<String> {
        for _ in 0..MAX_REPLY_LINES {
            let mut line = String::new();
            let size = (&mut self.stream)
                .take(MAX_LINE)
                .read_line(&mut line)
                .await?;
            if size == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let is_last = line.as_bytes().get(3) == Some(&b' ');
            let Some(code) = line.get(..3).and_then(|code| code.parse::<u16>().ok()) else {
                continue;
            };
            if !is_last {
                continue;
            }
            let line = line.trim_end();
            return if expected.contains(&code) {
                Ok(line.to_owned())
            } else {
                Err(io::Error::other(format!("réponse inattendue : {line}")))
            };
        }
        Err(io::Error::other("réponse trop longue"))
    }
}

/// `227 Entering Passive Mode (192,168,1,20,7,232)`
fn passive_port(reply: &str) -> Option<u16> {
    let numbers = reply.split_once('(')?.1.split_once(')')?.0;
    let numbers: Vec<u8> = numbers
        .split(',')
        .map(|number| number.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [_, _, _, _, high, low] = numbers[..] else {
        return None;
    };
    Some(u16::from_be_bytes([high, low]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_passive_port() {
        let port = |reply| passive_port(reply);
        assert_eq!(
            port("227 Entering Passive Mode (192,168,1,20,7,232)"),
            Some(2024)
        );
        assert_eq!(port("227 (1,2,3,4,999,1)"), None);
        assert_eq!(port("227 ok"), None);
    }
}
