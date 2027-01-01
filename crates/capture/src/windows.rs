use crate::{Area, CaptureError, Screen};
use domain::ScreenLine;
use image::imageops::{self, FilterType};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use std::ops::Range;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::h;
use xcap::Monitor;

pub fn read_screen(
    point: (i32, i32),
    hidden: Option<Area>,
) -> Result<Vec<ScreenLine>, CaptureError> {
    let engine = engine()?;
    let (picture, _) = monitor_at(point, hidden)?;
    read(&engine, picture).map_err(|e| CaptureError::Text(e.message()))
}

pub fn screen(point: (i32, i32), hidden: Option<Area>) -> Result<Screen, CaptureError> {
    let (picture, area) = monitor_at(point, hidden)?;
    Ok(Screen {
        width: picture.width() as usize,
        height: picture.height() as usize,
        rgba: picture.into_raw(),
        area,
    })
}

fn monitor_at(point: (i32, i32), hidden: Option<Area>) -> Result<(RgbaImage, Area), CaptureError> {
    let screen = |e: xcap::XCapError| CaptureError::Screen(e.to_string());
    let monitor = Monitor::from_point(point.0, point.1).map_err(screen)?;
    let mut picture = monitor.capture_image().map_err(screen)?;
    let area = Area {
        x: monitor.x().map_err(screen)?,
        y: monitor.y().map_err(screen)?,
        width: picture.width(),
        height: picture.height(),
    };
    if let Some(hidden) = hidden {
        cover(&mut picture, hidden, area.x, area.y);
    }
    Ok((picture, area))
}

pub fn picture(area: Area) -> Result<Vec<u8>, CaptureError> {
    let screen = |e: xcap::XCapError| CaptureError::Screen(e.to_string());
    let middle = (
        area.x + area.width as i32 / 2,
        area.y + area.height as i32 / 2,
    );
    let monitor = Monitor::from_point(middle.0, middle.1).map_err(screen)?;
    let whole = monitor.capture_image().map_err(screen)?;
    let (left, top) = (monitor.x().map_err(screen)?, monitor.y().map_err(screen)?);
    let (columns, rows) = within(area, left, top, whole.dimensions());
    let part = imageops::crop_imm(
        &whole,
        columns.start,
        rows.start,
        columns.end - columns.start,
        rows.end - rows.start,
    )
    .to_image();
    let mut png = Cursor::new(Vec::new());
    part.write_to(&mut png, ImageFormat::Png)
        .map_err(|e| CaptureError::Screen(e.to_string()))?;
    Ok(png.into_inner())
}

/// The columns and rows of a monitor's picture that `area` covers.
fn within(area: Area, left: i32, top: i32, size: (u32, u32)) -> (Range<u32>, Range<u32>) {
    let part = |from: i32, length: u32, limit: u32| {
        let clamp = |v: i64| v.clamp(0, i64::from(limit)) as u32;
        clamp(i64::from(from))..clamp(i64::from(from) + i64::from(length))
    };
    (
        part(area.x - left, area.width, size.0),
        part(area.y - top, area.height, size.1),
    )
}

fn engine() -> Result<OcrEngine, CaptureError> {
    let korean = Language::CreateLanguage(h!("ko")).map_err(|_| CaptureError::NoKorean)?;
    OcrEngine::TryCreateFromLanguage(&korean).map_err(|_| CaptureError::NoKorean)
}

fn cover(picture: &mut RgbaImage, area: Area, left: i32, top: i32) {
    let (columns, rows) = within(area, left, top, picture.dimensions());
    for row in rows {
        for column in columns.clone() {
            picture.put_pixel(column, row, Rgba([0, 0, 0, 255]));
        }
    }
}

fn read(engine: &OcrEngine, picture: RgbaImage) -> windows::core::Result<Vec<ScreenLine>> {
    let (width, height) = picture.dimensions();
    // The recognition wants letters larger than the game's.
    let scale = if height <= 1600 { 2 } else { 1 };
    let mut large = match scale {
        1 => picture,
        _ => imageops::resize(
            &picture,
            width * scale,
            height * scale,
            FilterType::Triangle,
        ),
    };
    for pixel in large.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(large.as_raw())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        large.width() as i32,
        large.height() as i32,
    )?;
    let mut lines = Vec::new();
    for line in engine.RecognizeAsync(&bitmap)?.join()?.Lines()? {
        let mut area: Option<(f32, f32, f32, f32)> = None;
        for word in line.Words()? {
            let r = word.BoundingRect()?;
            let (right, bottom) = (r.X + r.Width, r.Y + r.Height);
            area = Some(area.map_or((r.X, r.Y, right, bottom), |a| {
                (a.0.min(r.X), a.1.min(r.Y), a.2.max(right), a.3.max(bottom))
            }));
        }
        let Some((left, top, right, bottom)) = area else {
            continue;
        };
        let size = |v: f32| f64::from(v) / f64::from(scale);
        lines.push(ScreenLine {
            text: line.Text()?.to_string(),
            x: size(left),
            y: size(top),
            width: size(right - left),
            height: size(bottom - top),
        });
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_window_past_the_edge_is_cut_there() {
        let area = |x, y| Area {
            x,
            y,
            width: 100,
            height: 50,
        };
        let size = (1920, 1080);
        // On a second monitor to the left of the first.
        assert_eq!(within(area(-1900, 10), -1920, 0, size), (20..120, 10..60));
        assert_eq!(within(area(1870, -20), 0, 0, size), (1870..1920, 0..30));
    }

    /// The pictures are drawn, not taken from the game; docs/adr/0011 says
    /// how. Each file's name lists the choices on it, such as
    /// `1440-drought.2-blood_mist.1.png`. Needs Korean text recognition.
    #[test]
    #[ignore = "needs Windows with Korean text recognition"]
    fn choices_on_drawn_screens_are_read() {
        let engine = engine().unwrap();
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/screens");
        let (mut right, mut doubtful, mut wrong) = (0, 0, Vec::new());
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            let picture = image::open(&path).unwrap().to_rgba8();
            let start = Instant::now();
            let lines = read(&engine, picture).unwrap();
            let took = start.elapsed();
            let got = trial::read(&lines);
            println!("{name}: {took:?} {got:?}");
            let mut expected: Vec<(String, usize)> = name
                .split('-')
                .skip(1)
                .filter_map(|c| c.split_once('.'))
                .map(|(id, step)| (id.to_owned(), step.parse().unwrap()))
                .collect();
            let doubted = got.iter().any(|r| !r.sure);
            for r in got {
                let known = expected.iter().position(|(id, _)| *id == r.id);
                match known.map(|i| expected.remove(i)) {
                    Some((_, step)) if step == r.step && r.sure => right += 1,
                    Some(_) if !r.sure => doubtful += 1,
                    _ => wrong.push(format!("{name}: {r:?}")),
                }
            }
            let all_sure = expected.is_empty() && !doubted;
            if !expected.is_empty() {
                wrong.push(format!("{name}: missed {expected:?}"));
            }
            if !all_sure {
                for l in &lines {
                    println!("    {:.0},{:.0} {}", l.x, l.y, l.text);
                }
            }
        }
        println!("right {right}, doubtful {doubtful}, wrong {wrong:#?}");
        assert!(wrong.is_empty());
        assert!(doubtful * 10 <= right);
    }

    /// Drawn too: a tooltip of the Trial of the Sekhemas' map each, as
    /// docs/adr/0021 guesses it. The file's name says what is on it, such as
    /// `03-ritual.key_gold.blunt_sword.png`.
    #[test]
    #[ignore = "needs Windows with Korean text recognition"]
    fn rooms_on_drawn_screens_are_read() {
        let engine = engine().unwrap();
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rooms");
        let (mut right, mut doubtful, mut wrong) = (0, 0, Vec::new());
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            let picture = image::open(&path).unwrap().to_rgba8();
            let lines = read(&engine, picture).unwrap();
            let got = trial::sekhema::read(&lines).rooms;
            let found: Vec<String> = got
                .iter()
                .map(|r| {
                    let part = |p: &Option<String>| p.clone().unwrap_or_default();
                    [part(&r.kind), part(&r.reward), part(&r.affliction)].join(".")
                })
                .collect();
            let expected = name.split_once('-').unwrap().1;
            let is_right = found == [expected];
            let is_sure = got.iter().all(|r| r.sure);
            match (is_right, is_sure) {
                (true, true) => right += 1,
                (_, false) => doubtful += 1,
                (false, true) => wrong.push(format!("{name}: {found:?}")),
            }
            if !(is_right && is_sure) {
                println!("{name}: {got:?}");
                for l in &lines {
                    println!("    {:.0},{:.0} {}", l.x, l.y, l.text);
                }
            }
        }
        println!("right {right}, doubtful {doubtful}, wrong {wrong:#?}");
        assert!(wrong.is_empty());
        assert!(doubtful * 10 <= right);
    }
}
