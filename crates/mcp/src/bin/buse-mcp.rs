//! The program an assistant starts to talk to Buse.

use tokio::io::{BufReader, stdin, stdout};

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let folder = buse_core::relay::data_folder().ok_or(std::io::ErrorKind::NotFound)?;
    buse_mcp::server::run(&folder, BufReader::new(stdin()), stdout()).await
}
