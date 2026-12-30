//! Draws what a camera would see: a plate, and a block that grows.

use std::io;
use std::time::Duration;

use jpeg_encoder::{ColorType, Encoder};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Shared, Stream};

const WIDTH: usize = 960;
const HEIGHT: usize = 540;
const HORIZON: usize = 400;

pub async fn serve(mut stream: Stream, shared: &Shared) -> io::Result<()> {
    let mut login = [0; 80];
    stream.read_exact(&mut login).await?;
    shared.note("camera");
    let code = shared.options.code.as_bytes();
    if &login[48..48 + code.len()] != code {
        return Ok(());
    }
    loop {
        let (progress, color, active) = {
            let machine = shared.machine();
            let active = machine.state() == "RUNNING";
            (machine.progress(), machine.color(), active)
        };
        let picture = draw(progress, color, active);
        let mut header = [0; 16];
        header[..4].copy_from_slice(&(picture.len() as u32).to_le_bytes());
        stream.write_all(&header).await?;
        stream.write_all(&picture).await?;
        stream.flush().await?;
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}

fn draw(progress: f32, color: [u8; 3], active: bool) -> Vec<u8> {
    let mut pixels = vec![0; WIDTH * HEIGHT * 3];
    let mut fill = |x: std::ops::Range<usize>, y: std::ops::Range<usize>, color: [u8; 3]| {
        for y in y {
            for x in x.clone() {
                let at = (y.min(HEIGHT - 1) * WIDTH + x.min(WIDTH - 1)) * 3;
                pixels[at..at + 3].copy_from_slice(&color);
            }
        }
    };
    fill(0..WIDTH, 0..HEIGHT, [46, 47, 46]);
    for y in HORIZON..HEIGHT {
        let spread = (y - HORIZON) * 2 / 3;
        let shade = 92 + ((y - HORIZON) / 8) as u8;
        fill(
            200 - spread..760 + spread,
            y..y + 1,
            [shade, shade, shade - 6],
        );
    }
    let top = HORIZON + 40 - (progress.clamp(0.0, 1.0) * 230.0) as usize;
    let dark = color.map(|part| (f32::from(part) * 0.72) as u8);
    fill(400..500, top..HORIZON + 40, color);
    fill(500..545, top..HORIZON + 28, dark);
    fill(0..WIDTH, 60..84, [128, 129, 127]);
    if active {
        fill(
            420..500,
            84..top.saturating_sub(18).max(90),
            [176, 177, 174],
        );
        fill(450..470, top.saturating_sub(18)..top, [190, 160, 96]);
    }
    let mut picture = Vec::new();
    Encoder::new(&mut picture, 80)
        .encode(&pixels, WIDTH as u16, HEIGHT as u16, ColorType::Rgb)
        .expect("the size matches the pixels");
    picture
}
