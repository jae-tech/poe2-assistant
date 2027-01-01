//! Shows what is found on pictures of the game that are not in this repository:
//! `cargo run --release -p map-reader --example look -- a.png b.png`

use map_reader::{Picture, read};
use std::time::Instant;

fn main() {
    for path in std::env::args().skip(1) {
        let Ok(picture) = image::ImageReader::open(&path).map(|r| r.with_guessed_format()) else {
            continue;
        };
        let Ok(picture) = picture.unwrap().decode() else {
            continue;
        };
        let picture = picture.to_rgba8();
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let start = Instant::now();
        let found = read(Picture {
            width,
            height,
            rgba: picture.as_raw(),
        });
        println!("{path} in {:?}", start.elapsed());
        match found {
            None => println!("  no map"),
            Some(openings) => {
                println!("  map");
                for o in openings {
                    let (x, y) = (o.x * width as f64, o.y * height as f64);
                    println!("  {x:.0},{y:.0} length {:.3}", o.length);
                }
            }
        }
    }
}
