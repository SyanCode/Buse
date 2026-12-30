//! The program the browser starts when the extension sends a file to Buse.

use std::io::{stdin, stdout};

use buse_mcp::browser;

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let folder = buse_core::relay::data_folder().ok_or(std::io::ErrorKind::NotFound)?;
    let message = browser::read(&mut stdin().lock())?;
    let answer = browser::open(&folder, message, browser::start_application).await;
    browser::write(&mut stdout().lock(), &answer)
}
