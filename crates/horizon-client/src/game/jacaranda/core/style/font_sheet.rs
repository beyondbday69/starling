//! Glyph masks assembled from a resource stack's bitmap and unihex fonts.

use std::collections::{HashMap, HashSet};
use std::io::{self, Cursor, Read};

use serde_json::Value;
use zip::ZipArchive;

const MAX_REFERENCE_DEPTH: usize = 64;
const MAX_DEFINITION_BYTES: usize = 8 * 1024 * 1024;
const MAX_ZIP_BYTES: usize = 32 * 1024 * 1024;
const MAX_HEX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PIXELS: usize = 16 * 1024 * 1024;

/// Font resources addressed as `namespace:path`.
pub trait Source {
    /// Read the highest-priority copy of a resource, if present.
    fn bytes(&self, id: &str) -> io::Result<Option<Vec<u8>>>;

    /// Decode the highest-priority copy of a texture, if present.
    fn picture(&self, id: &str) -> io::Result<Option<Picture>>;

    /// Read all copies, ordered from lowest to highest pack priority.
    fn all(&self, id: &str) -> io::Result<Vec<Vec<u8>>> {
        Ok(self.bytes(id)?.into_iter().collect())
    }
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Row-major pixels packed as `0xAARRGGBB`.
    pub argb: Vec<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sheet {
    pub cell: usize,
    pub count: usize,
    /// Row-major pixels; visible pixels are white with the original glyph alpha.
    pub argb: Vec<u32>,
}

impl Sheet {
    pub fn width(&self) -> usize {
        self.cell * self.count
    }
}

pub struct FontSheet;

impl FontSheet {
    pub fn build(source: &dyn Source, code_points: &[u32]) -> io::Result<Option<Sheet>> {
        Self::build_font(source, "minecraft:default", code_points)
    }

    pub fn build_font(
        source: &dyn Source,
        font: &str,
        code_points: &[u32],
    ) -> io::Result<Option<Sheet>> {
        if code_points.is_empty() {
            return Ok(None);
        }
        if code_points.len() > MAX_PIXELS {
            return Err(invalid_data("too many font sheet cells"));
        }

        let mut providers = Providers::default();
        providers.collect(source, font, 0)?;
        let mut glyphs = Glyphs {
            count: code_points.len(),
            wanted: code_points.iter().copied().collect(),
            found: HashMap::new(),
            cell: 0,
        };
        // Unihex is a fallback even when listed before a bitmap provider.
        for provider in &providers.bitmaps {
            if glyphs.wanted.is_empty() {
                break;
            }
            bitmap(provider, source, &mut glyphs)?;
        }
        let mut hex_budget = MAX_HEX_BYTES;
        for provider in &providers.unihex {
            if glyphs.wanted.is_empty() {
                break;
            }
            unihex(provider, source, &mut glyphs, &mut hex_budget)?;
        }
        Ok(glyphs.into_sheet(code_points))
    }
}

fn invalid_data(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn resource_path(id: &str, prefix: &str, suffix: &str) -> String {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("{namespace}:{prefix}{path}{suffix}")
}

#[derive(Default)]
struct Providers {
    bitmaps: Vec<Value>,
    unihex: Vec<Value>,
    seen: HashSet<String>,
    definition_bytes: usize,
}

impl Providers {
    fn collect(&mut self, source: &dyn Source, font: &str, depth: usize) -> io::Result<()> {
        if !self.seen.insert(font.to_owned()) {
            return Ok(());
        }
        if depth >= MAX_REFERENCE_DEPTH {
            return Err(invalid_data("font reference chain is too deep"));
        }
        for json in source
            .all(&resource_path(font, "font/", ".json"))?
            .into_iter()
            .rev()
        {
            self.definition_bytes = self.definition_bytes.saturating_add(json.len());
            if self.definition_bytes > MAX_DEFINITION_BYTES {
                return Err(invalid_data("font definitions are too large"));
            }
            let json = json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&json);
            let mut definition: Value = serde_json::from_slice(json)?;
            let Some(Value::Array(providers)) = definition
                .as_object_mut()
                .and_then(|root| root.remove("providers"))
            else {
                continue;
            };
            for provider in providers {
                match provider.get("type").and_then(Value::as_str) {
                    Some("reference") => {
                        if let Some(id) = provider.get("id").and_then(Value::as_str) {
                            self.collect(source, id, depth + 1)?;
                        }
                    }
                    Some("bitmap") => self.bitmaps.push(provider),
                    Some("unihex") => self.unihex.push(provider),
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

struct Letter {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

struct Glyphs {
    count: usize,
    wanted: HashSet<u32>,
    found: HashMap<u32, Letter>,
    cell: usize,
}

impl Glyphs {
    fn insert(&mut self, code_point: u32, letter: Letter) -> io::Result<()> {
        let cell = self.cell.max(letter.width).max(letter.height);
        // Bound the atlas before accumulating more glyph masks, not just at rendering time.
        if self.count > MAX_PIXELS / cell / cell {
            return Err(invalid_data("font sheet is too large"));
        }
        self.cell = cell;
        self.wanted.remove(&code_point);
        self.found.insert(code_point, letter);
        Ok(())
    }

    fn into_sheet(self, code_points: &[u32]) -> Option<Sheet> {
        if self.found.is_empty() {
            return None;
        }
        let cell = self.cell;
        let stride = cell * self.count;
        let mut argb = vec![0; stride * cell];
        for (index, code_point) in code_points.iter().enumerate() {
            let Some(letter) = self.found.get(code_point) else {
                continue;
            };
            let scale = cell / letter.width.max(letter.height);
            let width = letter.width * scale;
            let height = letter.height * scale;
            let ox = index * cell + (cell - width) / 2;
            let oy = (cell - height) / 2;
            for y in 0..height {
                for x in 0..width {
                    let alpha = letter.alpha[y / scale * letter.width + x / scale];
                    if alpha != 0 {
                        argb[(oy + y) * stride + ox + x] = (u32::from(alpha) << 24) | 0x00ff_ffff;
                    }
                }
            }
        }
        Some(Sheet {
            cell,
            count: self.count,
            argb,
        })
    }
}

fn bitmap(provider: &Value, source: &dyn Source, glyphs: &mut Glyphs) -> io::Result<()> {
    let Some(file) = provider.get("file").and_then(Value::as_str) else {
        return Ok(());
    };
    let Some(rows) = provider.get("chars").and_then(Value::as_array) else {
        return Ok(());
    };
    let Some(rows) = rows.iter().map(Value::as_str).collect::<Option<Vec<_>>>() else {
        return Ok(());
    };
    let cols = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0);
    if cols == 0
        || !rows
            .iter()
            .flat_map(|row| row.chars())
            .any(|c| glyphs.wanted.contains(&u32::from(c)))
    {
        return Ok(());
    }
    let Some(picture) = source.picture(&resource_path(file, "textures/", ""))? else {
        return Ok(());
    };
    if picture.width.checked_mul(picture.height) != Some(picture.argb.len())
        || picture.argb.len() > MAX_PIXELS
    {
        return Err(invalid_data("invalid font bitmap dimensions"));
    }
    let cw = picture.width / cols;
    let ch = picture.height / rows.len();
    if cw == 0 || ch == 0 {
        return Ok(());
    }

    for (row, chars) in rows.into_iter().enumerate() {
        for (col, c) in chars.chars().enumerate() {
            let code_point = u32::from(c);
            if !glyphs.wanted.contains(&code_point) {
                continue;
            }
            let pixels = (0..ch).map(|y| {
                let start = (row * ch + y) * picture.width + col * cw;
                &picture.argb[start..start + cw]
            });
            let Some(width) = pixels
                .clone()
                .filter_map(|row| row.iter().rposition(|pixel| pixel >> 24 != 0))
                .max()
                .map(|right| right + 1)
            else {
                continue; // Empty cells do not hide a lower-priority glyph.
            };
            let alpha = pixels
                .flat_map(|row| row[..width].iter().map(|pixel| (pixel >> 24) as u8))
                .collect();
            glyphs.insert(
                code_point,
                Letter {
                    width,
                    height: ch,
                    alpha,
                },
            )?;
        }
    }
    Ok(())
}

fn unihex(
    provider: &Value,
    source: &dyn Source,
    glyphs: &mut Glyphs,
    budget: &mut u64,
) -> io::Result<()> {
    let Some(file) = provider.get("hex_file").and_then(Value::as_str) else {
        return Ok(());
    };
    let Some(zip) = source.bytes(&resource_path(file, "", ""))? else {
        return Ok(());
    };
    if zip.len() > MAX_ZIP_BYTES {
        return Err(invalid_data("unihex archive is too large"));
    }
    let mut archive = ZipArchive::new(Cursor::new(zip))?;
    if archive.has_duplicate_names() {
        return Err(invalid_data("duplicate unihex archive entries"));
    }
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_data(index)?;
        if entry.name_raw().ends_with(b".hex") {
            entries.push((entry.header_start(), index));
        }
    }
    // Match streaming ZIP order, even if the central directory was reordered.
    entries.sort_unstable();

    let mut text = Vec::new();
    for (_, index) in entries {
        let entry = archive.by_index(index)?;
        if entry.size() > *budget {
            return Err(invalid_data("unihex data is too large"));
        }
        text.clear();
        entry.take(*budget + 1).read_to_end(&mut text)?;
        *budget = budget
            .checked_sub(text.len() as u64)
            .ok_or_else(|| invalid_data("unihex data is too large"))?;
        for line in text.split(|&byte| byte == b'\n') {
            let Some((point, hex)) = std::str::from_utf8(line)
                .ok()
                .and_then(|line| line.split_once(':'))
            else {
                continue;
            };
            let trim = |c| c <= ' ';
            let Ok(code_point) = u32::from_str_radix(point.trim_matches(trim), 16) else {
                continue;
            };
            if glyphs.wanted.contains(&code_point)
                && let Some(letter) = hex_letter(hex.trim_matches(trim))
            {
                glyphs.insert(code_point, letter)?;
                if glyphs.wanted.is_empty() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

fn hex_letter(hex: &str) -> Option<Letter> {
    const HEIGHT: usize = 16;
    let digits = hex.len() / HEIGHT;
    if !(1..=16).contains(&digits)
        || !hex.len().is_multiple_of(HEIGHT)
        || !hex.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    let mut rows = [0u64; HEIGHT];
    for (row, bits) in rows.iter_mut().enumerate() {
        *bits = u64::from_str_radix(&hex[row * digits..(row + 1) * digits], 16).ok()?;
    }
    // The union of the rows marks both outer ink columns. Keep all 16 rows.
    let ink = rows.into_iter().fold(0, |union, bits| union | bits);
    if ink == 0 {
        return None;
    }
    let left = u64::BITS - ink.leading_zeros();
    let right = ink.trailing_zeros();
    let alpha = rows
        .into_iter()
        .flat_map(|row| {
            (right..left)
                .rev()
                .map(move |bit| ((row >> bit) & 1) as u8 * 255)
        })
        .collect();
    Some(Letter {
        width: (left - right) as usize,
        height: HEIGHT,
        alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    #[derive(Default)]
    struct TestSource {
        files: HashMap<&'static str, Vec<Vec<u8>>>,
        pictures: HashMap<&'static str, Picture>,
    }

    impl Source for TestSource {
        fn bytes(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(self.files.get(id).and_then(|stack| stack.last()).cloned())
        }

        fn picture(&self, id: &str) -> io::Result<Option<Picture>> {
            Ok(self.pictures.get(id).cloned())
        }

        fn all(&self, id: &str) -> io::Result<Vec<Vec<u8>>> {
            Ok(self.files.get(id).cloned().unwrap_or_default())
        }
    }

    impl TestSource {
        fn definition(&mut self, id: &'static str, json: &str) {
            self.files
                .entry(id)
                .or_default()
                .push(json.as_bytes().to_vec());
        }

        fn image(&mut self, id: &'static str, width: usize, height: usize, argb: &[u32]) {
            self.pictures.insert(
                id,
                Picture {
                    width,
                    height,
                    argb: argb.to_vec(),
                },
            );
        }

        fn archive(&mut self, id: &'static str, entries: &[(&str, &str)]) {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            for &(name, data) in entries {
                writer.start_file(name, options).unwrap();
                writer.write_all(data.as_bytes()).unwrap();
            }
            self.files
                .entry(id)
                .or_default()
                .push(writer.finish().unwrap().into_inner());
        }
    }

    #[test]
    fn pack_priority_and_depth_first_references_survive_a_cycle() {
        let mut source = TestSource::default();
        source.definition(
            "minecraft:font/default.json",
            r#"{"providers":[{"type":"bitmap","file":"low.png","chars":["ABC"]}]}"#,
        );
        source.definition(
            "minecraft:font/default.json",
            r#"{"providers":[{"type":"reference","id":"test:branch"},
                 {"type":"bitmap","file":"high.png","chars":["AB"]}]}"#,
        );
        source.definition(
            "test:font/branch.json",
            r#"{"providers":[{"type":"reference","id":"minecraft:default"},
                 {"type":"bitmap","file":"test:branch.png","chars":["AB"]}]}"#,
        );
        source.image("minecraft:textures/low.png", 3, 1, &[0xff00_0000; 3]);
        source.image(
            "minecraft:textures/high.png",
            2,
            1,
            &[0x9900_0000, 0x8800_0000],
        );
        source.image(
            "test:textures/branch.png",
            2,
            1,
            &[0x7700_0000, 0x00ff_ffff],
        );

        let sheet = FontSheet::build(&source, &[0x43, 0x42, 0x41])
            .unwrap()
            .unwrap();
        assert_eq!(sheet.argb, [0xffff_ffff, 0x88ff_ffff, 0x77ff_ffff]);
    }

    #[test]
    fn bitmap_keeps_left_padding_and_height_in_request_order() {
        let mut source = TestSource::default();
        source.definition(
            "test:font/custom.json",
            r#"{"providers":[{"type":"bitmap","file":"test:glyphs.png","chars":["A😀","B"]}]}"#,
        );
        let mut pixels = [0; 7 * 5];
        pixels[1] = 0x8012_3456; // A has one transparent column on each side.
        pixels[7 + 3] = 0x4000_1234; // The supplementary glyph is one column wide.
        pixels[14] = 0xffff_0000; // Unrequested B.
        // A 2×2 grid uses only the first 6 columns and the first 4 rows.
        pixels[6] = 0xffff_0000;
        pixels[13] = 0xffff_0000;
        pixels[28..].fill(0xffff_0000);
        source.image("test:textures/glyphs.png", 7, 5, &pixels);

        let sheet = FontSheet::build_font(&source, "test:custom", &[0x1f600, 0x21, 0x41, 0x1f600])
            .unwrap()
            .unwrap();
        assert_eq!((sheet.cell, sheet.count, sheet.width()), (2, 4, 8));
        assert_eq!(&sheet.argb[..8], &[0, 0, 0, 0, 0, 0x80ff_ffff, 0, 0]);
        assert_eq!(
            &sheet.argb[8..],
            &[0x40ff_ffff, 0, 0, 0, 0, 0, 0x40ff_ffff, 0]
        );
    }

    #[test]
    fn unihex_fills_missing_glyphs_and_trims_both_ink_edges() {
        let mut source = TestSource::default();
        source.definition(
            "minecraft:font/default.json",
            r#"{"providers":[{"type":"unihex","hex_file":"test:letters.zip"},
                 {"type":"bitmap","file":"glyphs.png","chars":["A"]}]}"#,
        );
        source.image(
            "minecraft:textures/glyphs.png",
            3,
            3,
            &[0, 0x5012_3456, 0, 0, 0, 0, 0, 0, 0],
        );
        let wide = "FF".repeat(16);
        let already_covered = format!("0041:{wide}\n");
        let conflicting = format!("{already_covered}0042:{wide}\n");
        let actual = format!(
            "bad line\n0042:{}\n0042:{}\n 0042 : 000C{}08 \r\n",
            "XX".repeat(16),
            "00".repeat(16),
            "00".repeat(13),
        );
        source.archive(
            "test:letters.zip",
            &[
                ("skip.txt", &conflicting),
                ("first.hex", &already_covered),
                ("second.hex", &actual),
                ("last.hex", &conflicting),
            ],
        );

        let sheet = FontSheet::build(&source, &[0x42, 0x41, 0x43])
            .unwrap()
            .unwrap();
        assert_eq!((sheet.cell, sheet.count, sheet.width()), (16, 3, 48));
        let mut expected = [0; 48 * 16];
        expected[48 + 7] = 0xffff_ffff;
        expected[48 + 8] = 0xffff_ffff;
        expected[15 * 48 + 7] = 0xffff_ffff;
        for row in expected.as_chunks_mut::<48>().0.iter_mut().take(5) {
            row[24..29].fill(0x50ff_ffff);
        }
        assert_eq!(sheet.argb, expected);
    }

    #[test]
    fn missing_glyphs_alone_produce_no_sheet() {
        assert_eq!(
            FontSheet::build(&TestSource::default(), &[0x41]).unwrap(),
            None
        );
    }

    #[test]
    fn invalid_picture_dimensions_return_an_io_error() {
        let mut source = TestSource::default();
        source.definition(
            "minecraft:font/default.json",
            r#"{"providers":[{"type":"bitmap","file":"bad.png","chars":["A"]}]}"#,
        );
        source.image("minecraft:textures/bad.png", usize::MAX, 2, &[0xffff_ffff]);
        let error = FontSheet::build(&source, &[0x41]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
