// Save the pictures embedded in a PDF as image files.
//
// This takes the images themselves, not screenshots of pages: JPEG and
// JPEG 2000 data is copied byte for byte, fax-encoded scans are wrapped in a
// TIFF header, and everything else is decoded into a lossless PNG.

use crate::pdf::geometry::{inherited, number, resolve};
use crate::pdf::safe_file::{sanitize_file_name, write_new_file};
use crate::pdf::PdfError;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

/// Refuse to decode anything larger than this (about 400 MB as RGBA).
const MAX_PIXELS: u64 = 100_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageReport {
    pub files: Vec<PathBuf>,
    /// One line per image that could not be saved.
    pub skipped: Vec<String>,
}

struct Found {
    id: ObjectId,
    page: u32,
    /// Colour spaces named by the page or form that draws the image.
    spaces: Dictionary,
}

pub fn extract_images(input: &Path, out_dir: &Path) -> Result<ImageReport, PdfError> {
    if out_dir.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    let doc = Document::load(input)?;
    if doc.is_encrypted() {
        return Err(PdfError::Other(
            "this PDF is password-protected — unlock it with Encrypt first".into(),
        ));
    }

    let found = find_images(&doc);
    let mut report = ImageReport {
        files: Vec::new(),
        skipped: Vec::new(),
    };
    if found.is_empty() {
        return Ok(report);
    }
    std::fs::create_dir_all(out_dir)?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".into());

    let mut page = 0;
    let mut n = 0;
    for image in found {
        if image.page != page {
            page = image.page;
            n = 0;
        }
        n += 1;
        let encoded = doc
            .get_object(image.id)
            .and_then(|o| o.as_stream())
            .map_err(|e| e.to_string())
            .and_then(|stream| encode(&doc, stream, &image.spaces));
        match encoded {
            Ok((bytes, extension)) => {
                let name = sanitize_file_name(&format!("{stem}-p{page}-{n}.{extension}"));
                report.files.push(write_new_file(out_dir, &name, &bytes)?);
            }
            Err(why) => report
                .skipped
                .push(format!("page {page}, image {n}: {why}")),
        }
    }
    Ok(report)
}

/// Images in reading order, each listed once, including those inside forms.
fn find_images(doc: &Document) -> Vec<Found> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (page, page_id) in doc.get_pages() {
        let resources = inherited(doc, page_id, b"Resources").and_then(|o| o.as_dict().ok());
        if let Some(resources) = resources {
            walk(doc, resources, page, 0, &mut seen, &mut out);
        }
    }
    out
}

fn sub_dictionary(doc: &Document, dict: &Dictionary, key: &[u8]) -> Dictionary {
    dict.get(key)
        .ok()
        .and_then(|o| resolve(doc, o).as_dict().ok())
        .cloned()
        .unwrap_or_default()
}

fn walk(
    doc: &Document,
    resources: &Dictionary,
    page: u32,
    depth: u8,
    seen: &mut HashSet<ObjectId>,
    out: &mut Vec<Found>,
) {
    let spaces = sub_dictionary(doc, resources, b"ColorSpace");
    for (_, value) in sub_dictionary(doc, resources, b"XObject").iter() {
        let Ok(id) = value.as_reference() else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let Ok(stream) = doc.get_object(id).and_then(|o| o.as_stream()) else {
            continue;
        };
        match stream.dict.get(b"Subtype").and_then(|o| o.as_name()) {
            Ok(b"Image") => out.push(Found {
                id,
                page,
                spaces: spaces.clone(),
            }),
            Ok(b"Form") if depth < 8 => {
                let inner = sub_dictionary(doc, &stream.dict, b"Resources");
                walk(doc, &inner, page, depth + 1, seen, out);
            }
            _ => {}
        }
    }
}

fn integer(doc: &Document, dict: &Dictionary, key: &[u8]) -> Option<i64> {
    dict.get(key)
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(number)
        .map(|v| v as i64)
}

fn flag(doc: &Document, dict: &Dictionary, key: &[u8]) -> bool {
    dict.get(key)
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_bool().ok())
        .unwrap_or(false)
}

/// The stream's filters, each with its own decode parameters.
fn filters(doc: &Document, dict: &Dictionary) -> Vec<(Vec<u8>, Dictionary)> {
    let list = |key: &[u8]| -> Vec<Object> {
        match dict.get(key).ok().map(|o| resolve(doc, o)) {
            Some(Object::Array(a)) => a.iter().map(|o| resolve(doc, o).clone()).collect(),
            Some(o) => vec![o.clone()],
            None => Vec::new(),
        }
    };
    let params = list(b"DecodeParms");
    list(b"Filter")
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let name = f.as_name().ok()?.to_vec();
            let parms = params
                .get(i)
                .and_then(|p| p.as_dict().ok())
                .cloned()
                .unwrap_or_default();
            Some((name, parms))
        })
        .collect()
}

/// Undo one general-purpose filter. `limit` bounds the output.
fn unfilter(name: &[u8], params: &Dictionary, data: &[u8], limit: u64) -> Result<Vec<u8>, String> {
    let read = |mut reader: &mut dyn Read| {
        let mut out = Vec::new();
        // A short or badly terminated stream still yields what it holds.
        let result = (&mut reader).take(limit).read_to_end(&mut out);
        match result {
            Err(e) if out.is_empty() => Err(format!("damaged data ({e})")),
            _ => Ok(out),
        }
    };
    match name {
        b"FlateDecode" | b"Fl" => {
            let out = read(&mut flate2::read::ZlibDecoder::new(data))?;
            predict(out, params)
        }
        b"LZWDecode" | b"LZW" => with_lopdf("LZWDecode", params, data),
        b"ASCII85Decode" | b"A85" => with_lopdf("ASCII85Decode", params, data),
        b"ASCIIHexDecode" | b"AHx" => Ok(ascii_hex(data)),
        b"RunLengthDecode" | b"RL" => Ok(run_length(data, limit)),
        other => Err(format!(
            "unsupported filter {}",
            String::from_utf8_lossy(other)
        )),
    }
}

fn with_lopdf(filter: &str, params: &Dictionary, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut stream = Stream::new(dictionary! { "Filter" => filter }, data.to_vec());
    // lopdf applies the predictor itself for LZW.
    stream
        .dict
        .set("DecodeParms", Object::Dictionary(params.clone()));
    stream.decompressed_content().map_err(|e| e.to_string())
}

fn ascii_hex(data: &[u8]) -> Vec<u8> {
    let mut digits: Vec<u8> = data
        .iter()
        .take_while(|&&b| b != b'>')
        .filter_map(|&b| (b as char).to_digit(16).map(|d| d as u8))
        .collect();
    if digits.len() % 2 == 1 {
        digits.push(0);
    }
    digits.chunks(2).map(|p| p[0] << 4 | p[1]).collect()
}

fn run_length(data: &[u8], limit: u64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() && (out.len() as u64) < limit {
        let length = data[i] as usize;
        i += 1;
        match length {
            128 => break,
            0..=127 => {
                let end = (i + length + 1).min(data.len());
                out.extend_from_slice(&data[i..end]);
                i = end;
            }
            _ => {
                if let Some(&byte) = data.get(i) {
                    out.extend(std::iter::repeat_n(byte, 257 - length));
                }
                i += 1;
            }
        }
    }
    out
}

/// Reverse the TIFF (2) or PNG (10–15) predictor.
fn predict(data: Vec<u8>, params: &Dictionary) -> Result<Vec<u8>, String> {
    let get = |key: &[u8], default: i64| {
        params
            .get(key)
            .ok()
            .and_then(number)
            .map(|v| v as i64)
            .unwrap_or(default)
    };
    let predictor = get(b"Predictor", 1);
    if predictor <= 1 {
        return Ok(data);
    }
    let colors = get(b"Colors", 1).clamp(1, 32) as usize;
    let bits = get(b"BitsPerComponent", 8).clamp(1, 16) as usize;
    let columns = get(b"Columns", 1).clamp(1, 1_000_000) as usize;
    let row = (columns * colors * bits).div_ceil(8);
    let step = (colors * bits).div_ceil(8);

    if predictor == 2 {
        if bits != 8 {
            return Err("unsupported TIFF predictor".into());
        }
        let mut out = data;
        for line in out.chunks_mut(row) {
            for i in step..line.len() {
                line[i] = line[i].wrapping_add(line[i - step]);
            }
        }
        return Ok(out);
    }

    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut previous = vec![0u8; row];
    for chunk in data.chunks(row + 1) {
        let kind = chunk[0];
        let mut line = chunk[1..].to_vec();
        for i in 0..line.len() {
            let left = if i >= step { line[i - step] } else { 0 };
            let up = previous[i];
            let corner = if i >= step { previous[i - step] } else { 0 };
            let add = match kind {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => paeth(left, up, corner),
                _ => return Err("damaged PNG predictor".into()),
            };
            line[i] = line[i].wrapping_add(add);
        }
        previous[..line.len()].copy_from_slice(&line);
        out.extend(line);
    }
    Ok(out)
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let p = left as i16 + up as i16 - corner as i16;
    let (a, b, c) = (
        (p - left as i16).abs(),
        (p - up as i16).abs(),
        (p - corner as i16).abs(),
    );
    if a <= b && a <= c {
        left
    } else if b <= c {
        up
    } else {
        corner
    }
}

struct Size {
    width: u32,
    height: u32,
}

fn size_of(doc: &Document, dict: &Dictionary) -> Result<Size, String> {
    let width = integer(doc, dict, b"Width").unwrap_or(0);
    let height = integer(doc, dict, b"Height").unwrap_or(0);
    if width <= 0 || height <= 0 || width > 1_000_000 || height > 1_000_000 {
        return Err("invalid image size".into());
    }
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err(format!("too large to decode ({width}×{height})"));
    }
    Ok(Size {
        width: width as u32,
        height: height as u32,
    })
}

/// Turn one image stream into file bytes and an extension.
fn encode(
    doc: &Document,
    stream: &Stream,
    spaces: &Dictionary,
) -> Result<(Vec<u8>, &'static str), String> {
    let dict = &stream.dict;
    let size = size_of(doc, dict)?;
    // Enough for any image of this size, plus predictor bytes.
    let limit = size.width as u64 * size.height as u64 * 8 + size.height as u64 + 1024;

    let chain = filters(doc, dict);
    let mut data = stream.content.clone();
    for (index, (name, params)) in chain.iter().enumerate() {
        let last = index + 1 == chain.len();
        match name.as_slice() {
            b"DCTDecode" | b"DCT" if last => return jpeg(doc, dict, &size, data),
            b"JPXDecode" if last => return Ok((data, "jp2")),
            b"CCITTFaxDecode" | b"CCF" if last => {
                return fax_tiff(doc, dict, params, &size, &data).map(|b| (b, "tif"))
            }
            b"JBIG2Decode" => return Err("JBIG2 images are not supported".into()),
            _ => data = unfilter(name, params, &data, limit)?,
        }
    }

    let mut pixels = decode_pixels(doc, dict, spaces, &size, &data)?;
    if let Some(alpha) = soft_mask(doc, dict, &size) {
        pixels = pixels.with_alpha(&alpha);
    }
    pixels.png(&size).map(|b| (b, "png"))
}

/// A JPEG is saved as it is, unless it needs its transparency merged back in.
fn jpeg(
    doc: &Document,
    dict: &Dictionary,
    size: &Size,
    data: Vec<u8>,
) -> Result<(Vec<u8>, &'static str), String> {
    if let Some(alpha) = soft_mask(doc, dict, size) {
        if let Ok(picture) = image::load_from_memory(&data) {
            if picture.width() == size.width && picture.height() == size.height {
                let pixels = Pixels {
                    channels: 3,
                    data: picture.to_rgb8().into_raw(),
                };
                return pixels.with_alpha(&alpha).png(size).map(|b| (b, "png"));
            }
        }
    }
    Ok((data, "jpg"))
}

/// The image's transparency as one byte per pixel, if it has a usable one.
fn soft_mask(doc: &Document, dict: &Dictionary, size: &Size) -> Option<Vec<u8>> {
    let mask = resolve(doc, dict.get(b"SMask").ok()?).as_stream().ok()?;
    let mask_size = size_of(doc, &mask.dict).ok()?;
    if mask_size.width != size.width || mask_size.height != size.height {
        return None;
    }
    let limit = size.width as u64 * size.height as u64 * 2 + size.height as u64 + 1024;
    let mut data = mask.content.clone();
    for (name, params) in filters(doc, &mask.dict) {
        data = unfilter(&name, &params, &data, limit).ok()?;
    }
    let pixels = decode_pixels(doc, &mask.dict, &Dictionary::new(), &mask_size, &data).ok()?;
    (pixels.channels == 1).then_some(pixels.data)
}

enum Space {
    Gray,
    Rgb,
    Cmyk,
    Indexed { base: Box<Space>, table: Vec<u8> },
}

impl Space {
    fn components(&self) -> usize {
        match self {
            Space::Gray | Space::Indexed { .. } => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
        }
    }
}

fn color_space(
    doc: &Document,
    object: &Object,
    spaces: &Dictionary,
    depth: u8,
) -> Result<Space, String> {
    if depth > 4 {
        return Err("colour space is nested too deeply".into());
    }
    let unsupported =
        |name: &[u8]| format!("unsupported colour space {}", String::from_utf8_lossy(name));
    match resolve(doc, object) {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => Ok(Space::Gray),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Ok(Space::Rgb),
            b"DeviceCMYK" | b"CMYK" => Ok(Space::Cmyk),
            other => match spaces.get(other) {
                Ok(named) => color_space(doc, named, spaces, depth + 1),
                Err(_) => Err(unsupported(other)),
            },
        },
        Object::Array(parts) => {
            let family = parts
                .first()
                .and_then(|o| resolve(doc, o).as_name().ok())
                .ok_or("invalid colour space")?;
            match family {
                b"CalGray" => Ok(Space::Gray),
                b"CalRGB" => Ok(Space::Rgb),
                b"ICCBased" => {
                    let profile = parts
                        .get(1)
                        .and_then(|o| resolve(doc, o).as_stream().ok())
                        .ok_or("invalid ICC colour space")?;
                    match integer(doc, &profile.dict, b"N") {
                        Some(1) => Ok(Space::Gray),
                        Some(3) => Ok(Space::Rgb),
                        Some(4) => Ok(Space::Cmyk),
                        _ => Err("invalid ICC colour space".into()),
                    }
                }
                b"Indexed" | b"I" => {
                    let base = parts.get(1).ok_or("invalid palette")?;
                    let base = color_space(doc, base, spaces, depth + 1)?;
                    if matches!(base, Space::Indexed { .. }) {
                        return Err("invalid palette".into());
                    }
                    let table = match parts.get(3).map(|o| resolve(doc, o)) {
                        Some(Object::String(bytes, _)) => bytes.clone(),
                        Some(Object::Stream(s)) => {
                            let mut data = s.content.clone();
                            for (name, params) in filters(doc, &s.dict) {
                                data = unfilter(&name, &params, &data, 1 << 16)?;
                            }
                            data
                        }
                        _ => return Err("invalid palette".into()),
                    };
                    Ok(Space::Indexed {
                        base: Box::new(base),
                        table,
                    })
                }
                other => Err(unsupported(other)),
            }
        }
        _ => Err("invalid colour space".into()),
    }
}

/// 8-bit pixels: 1 (gray), 2 (gray + alpha), 3 (RGB) or 4 (RGBA) channels.
struct Pixels {
    channels: u8,
    data: Vec<u8>,
}

impl Pixels {
    fn with_alpha(self, alpha: &[u8]) -> Pixels {
        let channels = self.channels as usize;
        let data = self
            .data
            .chunks(channels)
            .zip(alpha)
            .flat_map(|(pixel, &a)| pixel.iter().copied().chain([a]))
            .collect();
        Pixels {
            channels: self.channels + 1,
            data,
        }
    }

    fn png(&self, size: &Size) -> Result<Vec<u8>, String> {
        let color = match self.channels {
            1 => image::ExtendedColorType::L8,
            2 => image::ExtendedColorType::La8,
            3 => image::ExtendedColorType::Rgb8,
            _ => image::ExtendedColorType::Rgba8,
        };
        let mut out = Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut out,
            &self.data,
            size.width,
            size.height,
            color,
            image::ImageFormat::Png,
        )
        .map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }
}

fn decode_pixels(
    doc: &Document,
    dict: &Dictionary,
    spaces: &Dictionary,
    size: &Size,
    data: &[u8],
) -> Result<Pixels, String> {
    let stencil = flag(doc, dict, b"ImageMask");
    let bits = if stencil {
        1
    } else {
        integer(doc, dict, b"BitsPerComponent").unwrap_or(8)
    };
    if ![1, 2, 4, 8, 16].contains(&bits) {
        return Err(format!("unsupported depth of {bits} bits"));
    }
    let bits = bits as usize;
    let space = if stencil {
        Space::Gray
    } else {
        let object = dict.get(b"ColorSpace").map_err(|_| "no colour space")?;
        color_space(doc, object, spaces, 0)?
    };

    let components = space.components();
    let width = size.width as usize;
    let height = size.height as usize;
    let row = (width * components * bits).div_ceil(8);
    if data.len() < row * height {
        return Err("image data is incomplete".into());
    }

    let max = ((1u32 << bits) - 1) as f32;
    let indexed = matches!(space, Space::Indexed { .. });
    let decode: Vec<f32> = dict
        .get(b"Decode")
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
        .map(|a| a.iter().filter_map(number).collect())
        .filter(|a: &Vec<f32>| a.len() == components * 2)
        .unwrap_or_else(|| {
            let top = if indexed { max } else { 1.0 };
            [0.0, top].repeat(components)
        });

    // Samples after the Decode array: 0–255, or palette numbers.
    let mut samples = Vec::with_capacity(width * height * components);
    for line in data.chunks(row).take(height) {
        for i in 0..width * components {
            let raw = match bits {
                16 => u16::from_be_bytes([line[i * 2], line[i * 2 + 1]]) as u32,
                8 => line[i] as u32,
                _ => {
                    let shift = 8 - bits - (i * bits) % 8;
                    ((line[i * bits / 8] >> shift) as u32) & ((1 << bits) - 1)
                }
            };
            let c = i % components;
            let (low, high) = (decode[c * 2], decode[c * 2 + 1]);
            let value = low + raw as f32 * (high - low) / max;
            let scaled = if indexed { value } else { value * 255.0 };
            samples.push(scaled.round().clamp(0.0, 255.0) as u8);
        }
    }

    Ok(match space {
        Space::Gray => Pixels {
            channels: 1,
            data: samples,
        },
        Space::Rgb => Pixels {
            channels: 3,
            data: samples,
        },
        Space::Cmyk => Pixels {
            channels: 3,
            data: cmyk_to_rgb(&samples),
        },
        Space::Indexed { base, table } => {
            let n = base.components();
            let entries = table.len() / n;
            if entries == 0 {
                return Err("empty palette".into());
            }
            let colors: Vec<u8> = samples
                .iter()
                .flat_map(|&i| {
                    let at = (i as usize).min(entries - 1) * n;
                    table[at..at + n].iter().copied()
                })
                .collect();
            match *base {
                Space::Gray => Pixels {
                    channels: 1,
                    data: colors,
                },
                Space::Cmyk => Pixels {
                    channels: 3,
                    data: cmyk_to_rgb(&colors),
                },
                _ => Pixels {
                    channels: 3,
                    data: colors,
                },
            }
        }
    })
}

fn cmyk_to_rgb(cmyk: &[u8]) -> Vec<u8> {
    cmyk.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let black = 255 - p[3] as u16;
            [0, 1, 2].map(|i| ((255 - p[i] as u16) * black / 255) as u8)
        })
        .collect()
}

/// Wrap CCITT fax data, unchanged, in a single-strip TIFF.
fn fax_tiff(
    doc: &Document,
    dict: &Dictionary,
    params: &Dictionary,
    size: &Size,
    data: &[u8],
) -> Result<Vec<u8>, String> {
    if flag(doc, params, b"EncodedByteAlign") {
        return Err("byte-aligned fax images are not supported".into());
    }
    let k = integer(doc, params, b"K").unwrap_or(0);
    let columns = integer(doc, params, b"Columns").unwrap_or(1728);
    if columns != size.width as i64 {
        return Err("fax width does not match the image".into());
    }
    let inverted = dict
        .get(b"Decode")
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
        .and_then(|a| a.first())
        .and_then(number)
        .is_some_and(|low| low > 0.5);
    // TIFF 0 = "white is zero": the fax code's black runs print black.
    let photometric = u32::from(flag(doc, params, b"BlackIs1") != inverted);
    let compression = if k < 0 { 4 } else { 3 };

    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    let mut tags: Vec<(u16, u16, u32)> = vec![
        (256, LONG, size.width),
        (257, LONG, size.height),
        (258, SHORT, 1),
        (259, SHORT, compression),
        (262, SHORT, photometric),
        (273, LONG, 0), // strip offset, filled in below
        (277, SHORT, 1),
        (278, LONG, size.height),
        (279, LONG, data.len() as u32),
    ];
    if compression == 3 {
        // T4Options bit 0: two-dimensional coding.
        tags.push((292, LONG, u32::from(k > 0)));
    }
    let header = 8 + 2 + tags.len() * 12 + 4;
    tags[5].2 = header as u32;

    let mut out = Vec::with_capacity(header + data.len());
    out.extend_from_slice(b"II*\0");
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(tags.len() as u16).to_le_bytes());
    for (tag, kind, value) in tags {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;

    /// A two-page PDF whose first page draws the given image.
    fn with_image(dir: &Path, dict: Dictionary, data: Vec<u8>) -> PathBuf {
        let path = dir.join("in.pdf");
        make_n_page_pdf(&path, 2);
        let mut doc = Document::load(&path).unwrap();
        let page = doc.get_pages()[&1];
        let mut full = dictionary! { "Type" => "XObject", "Subtype" => "Image" };
        full.extend(&dict);
        let image = doc.add_object(Stream::new(full, data));
        let mut resources = crate::pdf::geometry::page_resources(&doc, page);
        resources.set("XObject", dictionary! { "Im0" => image });
        doc.get_object_mut(page)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Resources", resources);
        doc.save(&path).unwrap();
        path
    }

    fn only_png(dir: &Path, input: &Path) -> image::DynamicImage {
        let report = extract_images(input, &dir.join("out")).unwrap();
        assert_eq!(report.skipped, Vec::<String>::new());
        assert_eq!(report.files.len(), 1);
        assert!(report.files[0].ends_with("in-p1-1.png"));
        image::open(&report.files[0]).unwrap()
    }

    fn deflate(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn rgb_with_png_predictor() {
        let tmp = tempfile::tempdir().unwrap();
        // 2×2: red, green / blue, white, with the "Up" filter on row two.
        let rows = [
            0u8, 255, 0, 0, 0, 255, 0, //
            2, 1, 0, 255, 255, 0, 255,
        ];
        let pdf = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 2, "Height" => 2, "BitsPerComponent" => 8,
                "ColorSpace" => "DeviceRGB", "Filter" => "FlateDecode",
                "DecodeParms" => dictionary! { "Predictor" => 15, "Colors" => 3, "Columns" => 2 },
            },
            deflate(&rows),
        );
        let got = only_png(tmp.path(), &pdf).to_rgb8().into_raw();
        assert_eq!(got, [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    }

    #[test]
    fn one_bit_palette() {
        let tmp = tempfile::tempdir().unwrap();
        let pdf = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 3, "Height" => 1, "BitsPerComponent" => 1,
                "ColorSpace" => vec![
                    "Indexed".into(), "DeviceRGB".into(), 1.into(),
                    Object::String(vec![10, 20, 30, 200, 210, 220], lopdf::StringFormat::Hexadecimal),
                ],
            },
            vec![0b0100_0000],
        );
        let got = only_png(tmp.path(), &pdf).to_rgb8().into_raw();
        assert_eq!(got, [10, 20, 30, 200, 210, 220, 10, 20, 30]);
    }

    #[test]
    fn cmyk_and_decode_array() {
        let tmp = tempfile::tempdir().unwrap();
        let pdf = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 1, "Height" => 1, "BitsPerComponent" => 8,
                "ColorSpace" => "DeviceCMYK",
                "Decode" => vec![1.into(), 0.into(), 1.into(), 0.into(), 1.into(), 0.into(), 1.into(), 0.into()],
            },
            vec![255, 0, 255, 255],
        );
        // Inverted: no cyan, full magenta, no yellow, no black.
        let got = only_png(tmp.path(), &pdf).to_rgb8().into_raw();
        assert_eq!(got, [255, 0, 255]);
    }

    #[test]
    fn jpeg_is_copied_byte_for_byte() {
        let tmp = tempfile::tempdir().unwrap();
        let mut jpeg = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb([200, 40, 40]))
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        let jpeg = jpeg.into_inner();
        let pdf = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 8, "Height" => 8, "BitsPerComponent" => 8,
                "ColorSpace" => "DeviceRGB", "Filter" => "DCTDecode",
            },
            jpeg.clone(),
        );
        let report = extract_images(&pdf, &tmp.path().join("out")).unwrap();
        assert!(report.files[0].ends_with("in-p1-1.jpg"));
        assert_eq!(std::fs::read(&report.files[0]).unwrap(), jpeg);
    }

    #[test]
    fn soft_mask_becomes_alpha() {
        let tmp = tempfile::tempdir().unwrap();
        let path = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 2, "Height" => 1, "BitsPerComponent" => 8,
                "ColorSpace" => "DeviceGray",
            },
            vec![50, 60],
        );
        let mut doc = Document::load(&path).unwrap();
        let mask = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
                "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray",
            },
            vec![0, 255],
        ));
        for object in doc.objects.values_mut() {
            if let Object::Stream(s) = object {
                if s.content == [50, 60] {
                    s.dict.set("SMask", mask);
                }
            }
        }
        doc.save(&path).unwrap();
        let got = only_png(tmp.path(), &path).to_luma_alpha8().into_raw();
        assert_eq!(got, [50, 0, 60, 255]);
    }

    #[test]
    fn unsupported_images_are_reported_not_fatal() {
        let tmp = tempfile::tempdir().unwrap();
        let pdf = with_image(
            tmp.path(),
            dictionary! {
                "Width" => 1, "Height" => 1, "BitsPerComponent" => 1,
                "ColorSpace" => "DeviceGray", "Filter" => "JBIG2Decode",
            },
            vec![0],
        );
        let report = extract_images(&pdf, &tmp.path().join("out")).unwrap();
        assert!(report.files.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].contains("JBIG2"));
    }

    #[test]
    fn a_pdf_without_images_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("plain.pdf");
        make_n_page_pdf(&src, 2);
        let report = extract_images(&src, &tmp.path().join("out")).unwrap();
        assert!(report.files.is_empty() && report.skipped.is_empty());
        assert!(!tmp.path().join("out").exists());
    }
}
