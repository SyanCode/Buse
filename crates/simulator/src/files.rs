use std::io;
use std::net::Ipv4Addr;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use crate::{Shared, Stream};

pub async fn serve(stream: Stream, shared: &Shared) -> io::Result<()> {
    let data = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = data.local_addr()?.port();
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220-hello\r\n220 ready\r\n").await?;
    stream.flush().await?;
    let mut logged_in = false;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let line = line.trim_end();
        shared.note(line);
        let (command, argument) = line.split_once(' ').unwrap_or((line, ""));
        let answer = match command {
            "USER" => "331 password".to_owned(),
            "PASS" => {
                logged_in = argument == shared.options.code;
                if logged_in { "230 ok" } else { "530 no" }.to_owned()
            }
            _ if !logged_in => "530 no".to_owned(),
            "PBSZ" | "PROT" | "TYPE" => "200 ok".to_owned(),
            // The address is wrong on purpose: the client must not follow it.
            "PASV" => format!("227 ok (10,9,8,7,{},{})", port >> 8, port & 0xff),
            "LIST" => {
                stream.write_all(b"150 listing\r\n").await?;
                stream.flush().await?;
                let (tcp, _) = data.accept().await?;
                let mut tls = shared.acceptor.accept(tcp).await?;
                let mut names: Vec<_> = shared.machine().files.keys().cloned().collect();
                names.push("cache".into());
                for name in names {
                    let entry = format!("-rw-r--r-- 1 0 0 9 Dec 30 10:00 {name}\r\n");
                    tls.write_all(entry.as_bytes()).await?;
                }
                tls.flush().await?;
                // Hangs up without closing TLS, like many FTP servers.
                drop(tls);
                "226 done".to_owned()
            }
            "STOR" => {
                stream.write_all(b"150 send\r\n").await?;
                stream.flush().await?;
                let (tcp, _) = data.accept().await?;
                let mut tls = shared.acceptor.accept(tcp).await?;
                let mut content = Vec::new();
                tls.read_to_end(&mut content).await?;
                shared.machine().files.insert(argument.to_owned(), content);
                "226 done".to_owned()
            }
            "SIZE" => match shared.machine().files.get(argument) {
                Some(file) => format!("213 {}", file.len()),
                None => "550 no such file".to_owned(),
            },
            "QUIT" => "221 bye".to_owned(),
            _ => "502 no".to_owned(),
        };
        stream.write_all(format!("{answer}\r\n").as_bytes()).await?;
        stream.flush().await?;
    }
}
