//! Walk a page's content the way a viewer does, to find where every glyph and
//! image lands, and to remove the ones under a redaction rectangle.
//!
//! The walk tracks the transformation matrix, text state and font widths, and
//! descends into Form XObjects. Redaction is per glyph: the removed characters
//! are replaced by an equal horizontal advance, so the rest of the line stays
//! where it was.
//!
//! Anything this module cannot read well enough to redact is an error, not a
//! silent pass-through.

use crate::pdf::geometry::{
    direct_categories, multiply, number, page_content, page_resources, resolve, transform_rect,
    Matrix, IDENTITY,
};
use crate::pdf::overlay::{base_font, helvetica_glyph_width};
use crate::pdf::PdfError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Encoding, Object, ObjectId, Stream};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Form XObjects may nest; stop well before a cycle overflows the stack.
const MAX_FORM_DEPTH: u32 = 12;

/// One drawn character.
#[derive(Debug, Clone)]
pub struct Glyph {
    pub text: String,
    /// `[left, bottom, right, top]` in page user space.
    pub bbox: [f32; 4],
    /// Start of the glyph on its baseline.
    pub origin: (f32, f32),
    /// Unit vector along the baseline.
    pub direction: (f32, f32),
    /// Font height and glyph advance in user-space units.
    pub height: f32,
    pub advance: f32,
}

/// What was taken off a page.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Excision {
    /// Text-showing operators that lost at least one glyph.
    pub text_runs: u32,
    /// Images blanked in part or removed.
    pub images: u32,
}

struct Font<'a> {
    two_byte: bool,
    widths: HashMap<u32, f32>,
    default_width: f32,
    /// Set for a Helvetica-family font without its own width table.
    helvetica_bold: Option<bool>,
    encoding: Option<Encoding<'a>>,
}

impl<'a> Font<'a> {
    fn load(doc: &'a Document, dict: &'a Dictionary) -> Result<Self, PdfError> {
        let subtype = dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .unwrap_or(b"");
        let encoding = dict.get_font_encoding(doc).ok();
        let mut font = Font {
            two_byte: subtype == b"Type0",
            widths: HashMap::new(),
            default_width: 600.0,
            helvetica_bold: None,
            encoding,
        };
        if font.two_byte {
            let cmap = dict
                .get(b"Encoding")
                .and_then(Object::as_name)
                .unwrap_or(b"");
            if cmap.ends_with(b"-V") {
                return Err(PdfError::Other(
                    "vertical text is not supported by redaction".into(),
                ));
            }
            font.load_cid_widths(doc, dict);
            return Ok(font);
        }

        // Type 3 widths are in the font's own glyph space.
        let scale = dict
            .get(b"FontMatrix")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_array().ok())
            .and_then(|a| a.first())
            .and_then(number)
            .map(|a| a * 1000.0)
            .unwrap_or(1.0);
        let first = dict
            .get(b"FirstChar")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(number)
            .unwrap_or(0.0) as u32;
        let widths = dict
            .get(b"Widths")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_array().ok());
        if let Some(widths) = widths {
            for (i, w) in widths.iter().enumerate() {
                if let Some(w) = number(resolve(doc, w)) {
                    font.widths.insert(first + i as u32, w * scale);
                }
            }
            font.default_width = dict
                .get(b"FontDescriptor")
                .ok()
                .map(|o| resolve(doc, o))
                .and_then(|o| o.as_dict().ok())
                .and_then(|d| d.get(b"MissingWidth").ok())
                .and_then(number)
                .unwrap_or(0.0);
        } else {
            let name = base_font(doc, dict);
            if name.contains("Courier") {
                font.default_width = 600.0;
            } else {
                // The standard 14 fonts may omit widths.
                font.helvetica_bold = Some(name.contains("Bold"));
            }
        }
        Ok(font)
    }

    fn load_cid_widths(&mut self, doc: &'a Document, dict: &'a Dictionary) {
        self.default_width = 1000.0;
        let Some(cid) = dict
            .get(b"DescendantFonts")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_array().ok())
            .and_then(|a| a.first())
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_dict().ok())
        else {
            return;
        };
        if let Some(dw) = cid.get(b"DW").ok().and_then(number) {
            self.default_width = dw;
        }
        let Some(w) = cid
            .get(b"W")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_array().ok())
        else {
            return;
        };
        // Either `c [w1 w2 ...]` or `first last w`.
        let mut i = 0;
        while i + 1 < w.len() {
            let Some(first) = number(resolve(doc, &w[i])) else {
                break;
            };
            let first = first as u32;
            match resolve(doc, &w[i + 1]) {
                Object::Array(list) => {
                    for (k, width) in list.iter().enumerate() {
                        if let Some(width) = number(resolve(doc, width)) {
                            self.widths.insert(first + k as u32, width);
                        }
                    }
                    i += 2;
                }
                last => {
                    let (Some(last), Some(width)) = (number(last), w.get(i + 2).and_then(number))
                    else {
                        break;
                    };
                    for code in first..=(last as u32).min(first + 0xFFFF) {
                        self.widths.insert(code, width);
                    }
                    i += 3;
                }
            }
        }
    }

    fn width(&self, code: u32) -> f32 {
        if let Some(w) = self.widths.get(&code) {
            return *w;
        }
        match self.helvetica_bold {
            Some(bold) if code < 256 => helvetica_glyph_width(code as u8, bold),
            _ => self.default_width,
        }
    }

    fn decode(&self, bytes: &[u8]) -> String {
        self.encoding
            .as_ref()
            .and_then(|e| Document::decode_text(e, bytes).ok())
            .unwrap_or_else(|| bytes.iter().map(|&b| b as char).collect())
    }
}

/// Graphics and text state saved by `q` and restored by `Q`.
#[derive(Clone)]
struct State<'a> {
    ctm: Matrix,
    font: Option<Rc<Font<'a>>>,
    size: f32,
    char_space: f32,
    word_space: f32,
    scale: f32,
    leading: f32,
    rise: f32,
}

impl State<'_> {
    fn new(ctm: Matrix) -> Self {
        State {
            ctm,
            font: None,
            size: 12.0,
            char_space: 0.0,
            word_space: 0.0,
            scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        }
    }
}

/// A changed content stream plus the XObjects it needs.
struct Rewrite {
    ops: Vec<Operation>,
    replaced: Vec<(Vec<u8>, NewObject)>,
}

enum NewObject {
    Form {
        dict: Dictionary,
        resources: Dictionary,
        rewrite: Box<Rewrite>,
    },
    Image {
        image: Stream,
        soft_mask: Option<Stream>,
    },
}

struct Walker<'a, 'r> {
    doc: &'a Document,
    rects: &'r [[f32; 4]],
    glyphs: Vec<Glyph>,
    excision: Excision,
    next_name: u32,
}

impl<'a> Walker<'a, '_> {
    /// Walk one content stream. Returns a rewrite if anything had to go.
    fn walk(
        &mut self,
        content: &[u8],
        resources: &Dictionary,
        state: State<'a>,
        depth: u32,
    ) -> Result<Option<Rewrite>, PdfError> {
        if depth > MAX_FORM_DEPTH {
            return Err(PdfError::Other(
                "form XObjects are nested too deeply".into(),
            ));
        }
        let content = Content::decode(content)
            .map_err(|e| PdfError::Other(format!("unreadable content stream: {e}")))?;
        let mut fonts: HashMap<Vec<u8>, Rc<Font<'a>>> = HashMap::new();
        let mut gs = state;
        let mut stack: Vec<State<'a>> = Vec::new();
        let mut text_matrix = IDENTITY;
        let mut line_matrix = IDENTITY;
        let mut out: Vec<Operation> = Vec::with_capacity(content.operations.len());
        let mut replaced = Vec::new();
        let mut changed = false;

        for op in content.operations {
            let arg = |i: usize| op.operands.get(i).and_then(number).unwrap_or(0.0);
            match op.operator.as_str() {
                "q" => stack.push(gs.clone()),
                "Q" => {
                    if let Some(saved) = stack.pop() {
                        gs = saved;
                    }
                }
                "cm" => {
                    let m = [arg(0), arg(1), arg(2), arg(3), arg(4), arg(5)];
                    gs.ctm = multiply(m, gs.ctm);
                }
                "BT" => {
                    text_matrix = IDENTITY;
                    line_matrix = IDENTITY;
                }
                "Tf" => {
                    gs.size = arg(1);
                    let name = op.operands.first().and_then(|o| o.as_name().ok());
                    gs.font = match name {
                        Some(name) => self.font(&mut fonts, resources, name)?,
                        None => None,
                    };
                }
                "Tc" => gs.char_space = arg(0),
                "Tw" => gs.word_space = arg(0),
                "Tz" => gs.scale = arg(0) / 100.0,
                "TL" => gs.leading = arg(0),
                "Ts" => gs.rise = arg(0),
                "Td" | "TD" => {
                    if op.operator == "TD" {
                        gs.leading = -arg(1);
                    }
                    line_matrix = multiply([1.0, 0.0, 0.0, 1.0, arg(0), arg(1)], line_matrix);
                    text_matrix = line_matrix;
                }
                "Tm" => {
                    line_matrix = [arg(0), arg(1), arg(2), arg(3), arg(4), arg(5)];
                    text_matrix = line_matrix;
                }
                "T*" => {
                    line_matrix = multiply([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading], line_matrix);
                    text_matrix = line_matrix;
                }
                "Tj" | "TJ" | "'" | "\"" => {
                    if op.operator == "\"" {
                        gs.word_space = arg(0);
                        gs.char_space = arg(1);
                    }
                    if matches!(op.operator.as_str(), "'" | "\"") {
                        line_matrix = multiply([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading], line_matrix);
                        text_matrix = line_matrix;
                    }
                    let elements: Vec<Object> = match op.operator.as_str() {
                        "TJ" => op
                            .operands
                            .first()
                            .and_then(|o| o.as_array().ok())
                            .cloned()
                            .unwrap_or_default(),
                        _ => op.operands.last().cloned().into_iter().collect(),
                    };
                    if let Some(kept) = self.show(&elements, &gs, &mut text_matrix) {
                        changed = true;
                        self.excision.text_runs += 1;
                        // Keep the line movement and spacing the operator had.
                        if op.operator == "\"" {
                            out.push(Operation::new("Tw", vec![Object::Real(gs.word_space)]));
                            out.push(Operation::new("Tc", vec![Object::Real(gs.char_space)]));
                        }
                        if matches!(op.operator.as_str(), "'" | "\"") {
                            out.push(Operation::new("TL", vec![Object::Real(gs.leading)]));
                            out.push(Operation::new("T*", vec![]));
                        }
                        out.push(Operation::new("TJ", vec![Object::Array(kept)]));
                        continue;
                    }
                }
                "BI" => {
                    if self.covers_image(gs.ctm) {
                        changed = true;
                        self.excision.images += 1;
                        continue;
                    }
                }
                "Do" => {
                    let name = op.operands.first().and_then(|o| o.as_name().ok());
                    let Some(name) = name else {
                        out.push(op);
                        continue;
                    };
                    match self.xobject(name, resources, &gs, depth)? {
                        XObjectAction::Keep => {}
                        XObjectAction::Drop => {
                            changed = true;
                            continue;
                        }
                        XObjectAction::Replace(object) => {
                            changed = true;
                            self.next_name += 1;
                            let new_name = format!("SlabRx{}", self.next_name).into_bytes();
                            out.push(Operation::new("Do", vec![Object::Name(new_name.clone())]));
                            replaced.push((new_name, *object));
                            continue;
                        }
                    }
                }
                _ => {}
            }
            out.push(op);
        }

        Ok(changed.then_some(Rewrite { ops: out, replaced }))
    }

    fn font(
        &mut self,
        cache: &mut HashMap<Vec<u8>, Rc<Font<'a>>>,
        resources: &Dictionary,
        name: &[u8],
    ) -> Result<Option<Rc<Font<'a>>>, PdfError> {
        if let Some(font) = cache.get(name) {
            return Ok(Some(font.clone()));
        }
        let doc = self.doc;
        let entry = resources
            .get(b"Font")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .and_then(|fonts| fonts.get(name).ok());
        // Borrow the font from the document rather than the local copy of the
        // resources, so it can outlive this call.
        let dict: Option<&'a Dictionary> = match entry {
            Some(Object::Reference(id)) => doc.get_dictionary(*id).ok(),
            _ => None,
        };
        let font = match (dict, entry) {
            (Some(dict), _) => Font::load(doc, dict)?,
            // A font written inline in the resources.
            (None, Some(Object::Dictionary(dict))) => {
                let name = base_font(doc, dict);
                Font {
                    two_byte: false,
                    widths: HashMap::new(),
                    default_width: 600.0,
                    helvetica_bold: Some(name.contains("Bold")),
                    encoding: None,
                }
            }
            _ => return Ok(None),
        };
        let font = Rc::new(font);
        cache.insert(name.to_vec(), font.clone());
        Ok(Some(font))
    }

    /// Advance over the strings of one show operator. Returns the replacement
    /// `TJ` array if any glyph has to be removed.
    fn show(
        &mut self,
        elements: &[Object],
        gs: &State<'a>,
        text_matrix: &mut Matrix,
    ) -> Option<Vec<Object>> {
        let font = gs.font.clone();
        let code_len = if font.as_ref().is_some_and(|f| f.two_byte) {
            2
        } else {
            1
        };
        let mut kept: Vec<Object> = Vec::new();
        let mut removed = false;
        for element in elements {
            if let Some(adjust) = number(element) {
                let tx = -adjust / 1000.0 * gs.size * gs.scale;
                *text_matrix = multiply([1.0, 0.0, 0.0, 1.0, tx, 0.0], *text_matrix);
                kept.push(element.clone());
                continue;
            }
            let Object::String(bytes, format) = element else {
                continue;
            };
            let mut run: Vec<u8> = Vec::new();
            let mut gap = 0.0f32;
            for chunk in bytes.chunks(code_len) {
                let code = chunk.iter().fold(0u32, |a, &b| (a << 8) | b as u32);
                let width = font.as_ref().map_or(600.0, |f| f.width(code));
                let spacing = gs.char_space
                    + if code_len == 1 && code == 32 {
                        gs.word_space
                    } else {
                        0.0
                    };
                let advance = (width / 1000.0 * gs.size + spacing) * gs.scale;

                let place = multiply(*text_matrix, gs.ctm);
                let box_width = width / 1000.0 * gs.size * gs.scale;
                let bbox = transform_rect(
                    place,
                    [
                        0.0,
                        gs.rise - gs.size * 0.22,
                        box_width,
                        gs.rise + gs.size * 0.8,
                    ],
                );
                let hit = self.rects.iter().any(|r| overlaps(bbox, *r));
                let along = (place[0], place[1]);
                let length = along.0.hypot(along.1).max(f32::EPSILON);
                self.glyphs.push(Glyph {
                    text: font
                        .as_ref()
                        .map_or_else(|| (code as u8 as char).to_string(), |f| f.decode(chunk)),
                    bbox,
                    origin: (place[2] * gs.rise + place[4], place[3] * gs.rise + place[5]),
                    direction: (along.0 / length, along.1 / length),
                    height: place[2].hypot(place[3]) * gs.size.abs(),
                    advance: advance * length,
                });

                if hit {
                    removed = true;
                    if !run.is_empty() {
                        kept.push(Object::String(std::mem::take(&mut run), *format));
                    }
                    // TJ numbers move left, in thousandths of the font size.
                    if gs.size != 0.0 {
                        gap -= width + spacing * 1000.0 / gs.size;
                    }
                } else {
                    if gap != 0.0 {
                        kept.push(Object::Real(gap));
                        gap = 0.0;
                    }
                    run.extend_from_slice(chunk);
                }
                *text_matrix = multiply([1.0, 0.0, 0.0, 1.0, advance, 0.0], *text_matrix);
            }
            if !run.is_empty() {
                kept.push(Object::String(run, *format));
            }
            if gap != 0.0 {
                kept.push(Object::Real(gap));
            }
        }
        removed.then_some(kept)
    }

    /// Does any rectangle touch the unit square mapped by `ctm`?
    fn covers_image(&self, ctm: Matrix) -> bool {
        let bbox = transform_rect(ctm, [0.0, 0.0, 1.0, 1.0]);
        self.rects
            .iter()
            .any(|r| bbox[0] < r[2] && bbox[2] > r[0] && bbox[1] < r[3] && bbox[3] > r[1])
    }

    fn xobject(
        &mut self,
        name: &[u8],
        resources: &Dictionary,
        gs: &State<'a>,
        depth: u32,
    ) -> Result<XObjectAction, PdfError> {
        let doc = self.doc;
        let id = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .and_then(|x| x.get(name).ok())
            .and_then(|o| o.as_reference().ok());
        let Some(Ok(Object::Stream(stream))) = id.map(|id| doc.get_object(id)) else {
            return Ok(XObjectAction::Keep);
        };
        match stream.dict.get(b"Subtype").and_then(Object::as_name) {
            Ok(b"Form") => {
                let matrix = stream
                    .dict
                    .get(b"Matrix")
                    .ok()
                    .map(|o| resolve(doc, o))
                    .and_then(|o| o.as_array().ok())
                    .filter(|a| a.len() == 6)
                    .map(|a| {
                        let mut m = IDENTITY;
                        for (slot, v) in m.iter_mut().zip(a) {
                            *slot = number(v).unwrap_or(*slot);
                        }
                        m
                    })
                    .unwrap_or(IDENTITY);
                let own = stream
                    .dict
                    .get(b"Resources")
                    .ok()
                    .map(|o| resolve(doc, o))
                    .and_then(|o| o.as_dict().ok());
                let own = match own {
                    Some(own) => direct_categories(doc, Some(own)),
                    None => resources.clone(),
                };
                let body = match stream.decompressed_content() {
                    Ok(body) => body,
                    Err(_) if !stream.dict.has(b"Filter") => stream.content.clone(),
                    Err(e) => return Err(PdfError::Other(format!("unreadable form XObject: {e}"))),
                };
                let mut inner = gs.clone();
                inner.ctm = multiply(matrix, gs.ctm);
                Ok(match self.walk(&body, &own, inner, depth + 1)? {
                    Some(rewrite) => XObjectAction::Replace(Box::new(NewObject::Form {
                        dict: stream.dict.clone(),
                        resources: own,
                        rewrite: Box::new(rewrite),
                    })),
                    None => XObjectAction::Keep,
                })
            }
            Ok(b"Image") => {
                if !self.covers_image(gs.ctm) {
                    return Ok(XObjectAction::Keep);
                }
                self.excision.images += 1;
                Ok(match blank_image(doc, stream, gs.ctm, self.rects) {
                    Some((image, soft_mask)) => {
                        XObjectAction::Replace(Box::new(NewObject::Image { image, soft_mask }))
                    }
                    // An encoding we cannot edit: remove the whole image
                    // rather than leave the covered pixels in the file.
                    None => XObjectAction::Drop,
                })
            }
            _ => Ok(XObjectAction::Keep),
        }
    }
}

enum XObjectAction {
    Keep,
    Drop,
    Replace(Box<NewObject>),
}

/// A glyph counts as covered when a rectangle reaches past a thin outer rim,
/// so a box that merely grazes the next character leaves it alone.
fn overlaps(glyph: [f32; 4], r: [f32; 4]) -> bool {
    let dx = (glyph[2] - glyph[0]) * 0.1;
    let dy = (glyph[3] - glyph[1]) * 0.1;
    glyph[0] + dx < r[2] && glyph[2] - dx > r[0] && glyph[1] + dy < r[3] && glyph[3] - dy > r[1]
}

fn invert(m: Matrix) -> Option<Matrix> {
    let [a, b, c, d, e, f] = m;
    let det = a * d - b * c;
    if det.abs() < 1e-9 {
        return None;
    }
    Some([
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * f - d * e) / det,
        (b * e - a * f) / det,
    ])
}

/// Decode an 8-bit gray or RGB image into raw samples.
fn image_samples(doc: &Document, stream: &Stream) -> Option<(Vec<u8>, u32, u32, usize)> {
    let get = |key: &[u8]| stream.dict.get(key).ok().map(|o| resolve(doc, o));
    let width = get(b"Width").and_then(number)? as u32;
    let height = get(b"Height").and_then(number)? as u32;
    let filters: Vec<&[u8]> = match get(b"Filter") {
        None => Vec::new(),
        Some(Object::Name(n)) => vec![n],
        Some(Object::Array(a)) => a.iter().filter_map(|o| o.as_name().ok()).collect(),
        _ => return None,
    };
    let (samples, channels) = if filters == [&b"DCTDecode"[..]] {
        let decoded =
            image::load_from_memory_with_format(&stream.content, image::ImageFormat::Jpeg).ok()?;
        match decoded {
            image::DynamicImage::ImageLuma8(gray) => (gray.into_raw(), 1),
            image::DynamicImage::ImageRgb8(rgb) => (rgb.into_raw(), 3),
            _ => return None,
        }
    } else if filters.iter().all(|f| *f == b"FlateDecode") {
        if get(b"BitsPerComponent").and_then(number)? as u32 != 8 {
            return None;
        }
        let channels = match get(b"ColorSpace")? {
            Object::Name(n) if n == b"DeviceGray" => 1,
            Object::Name(n) if n == b"DeviceRGB" => 3,
            Object::Array(a) if a.first().and_then(|o| o.as_name().ok()) == Some(b"ICCBased") => {
                let profile = resolve(doc, a.get(1)?).as_stream().ok()?;
                match profile.dict.get(b"N").ok().and_then(number)? as u32 {
                    1 => 1,
                    3 => 3,
                    _ => return None,
                }
            }
            _ => return None,
        };
        let samples = if filters.is_empty() {
            stream.content.clone()
        } else {
            stream.decompressed_content().ok()?
        };
        (samples, channels)
    } else {
        return None;
    };
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(channels)?;
    (width > 0 && height > 0 && samples.len() >= expected)
        .then_some((samples, width, height, channels))
}

/// Overwrite the samples under each rectangle with `value`.
fn fill_covered(
    samples: &mut [u8],
    (width, height, channels): (u32, u32, usize),
    to_unit: Matrix,
    rects: &[[f32; 4]],
    value: u8,
) {
    for &r in rects {
        let [u0, v0, u1, v1] = transform_rect(to_unit, r);
        let x0 = (u0.clamp(0.0, 1.0) * width as f32).floor() as usize;
        let x1 = (u1.clamp(0.0, 1.0) * width as f32).ceil() as usize;
        // Image rows run top to bottom.
        let y0 = ((1.0 - v1.clamp(0.0, 1.0)) * height as f32).floor() as usize;
        let y1 = ((1.0 - v0.clamp(0.0, 1.0)) * height as f32).ceil() as usize;
        for y in y0..y1.min(height as usize) {
            let row = y * width as usize * channels;
            samples[row + x0 * channels..row + x1.min(width as usize) * channels].fill(value);
        }
    }
}

fn raw_image(mut dict: Dictionary, samples: Vec<u8>, channels: usize) -> Stream {
    for key in [
        &b"Filter"[..],
        b"DecodeParms",
        b"Alternates",
        b"Metadata",
        b"SMask",
        b"Length",
    ] {
        dict.remove(key);
    }
    let space = if channels == 1 {
        "DeviceGray"
    } else {
        "DeviceRGB"
    };
    dict.set("ColorSpace", space);
    dict.set("BitsPerComponent", 8);
    let mut stream = Stream::new(dict, samples);
    let _ = stream.compress();
    stream
}

/// A copy of an image with the covered pixels destroyed, or `None` if this
/// kind of image cannot be edited.
fn blank_image(
    doc: &Document,
    stream: &Stream,
    ctm: Matrix,
    rects: &[[f32; 4]],
) -> Option<(Stream, Option<Stream>)> {
    let to_unit = invert(ctm)?;
    let (mut samples, width, height, channels) = image_samples(doc, stream)?;
    fill_covered(&mut samples, (width, height, channels), to_unit, rects, 0);

    // A soft mask can spell out the content on its own, so blank it too.
    let mut soft_mask = None;
    if let Ok(mask) = stream.dict.get(b"SMask") {
        let mask = resolve(doc, mask).as_stream().ok()?;
        let (mut alpha, w, h, c) = image_samples(doc, mask)?;
        fill_covered(&mut alpha, (w, h, c), to_unit, rects, 255);
        soft_mask = Some(raw_image(mask.dict.clone(), alpha, c));
    }
    Some((raw_image(stream.dict.clone(), samples, channels), soft_mask))
}

/// Serialise operators, including inline images, which `Content::encode`
/// writes as stream objects that no reader accepts.
fn encode(ops: Vec<Operation>) -> Result<Vec<u8>, PdfError> {
    let one = |op: Operation| {
        Content {
            operations: vec![op],
        }
        .encode()
        .map_err(|e| PdfError::Other(format!("Failed to encode content: {e}")))
    };
    let mut out = Vec::new();
    for op in ops {
        if op.operator != "BI" {
            out.extend(one(op)?);
        } else {
            let Some(Object::Stream(image)) = op.operands.into_iter().next() else {
                return Err(PdfError::Other(
                    "page has an inline image that cannot be rewritten safely".into(),
                ));
            };
            out.extend_from_slice(b"BI\n");
            for (key, value) in image.dict.iter() {
                if key.as_slice() != b"Length" {
                    out.extend(one(Operation::new("", vec![Object::Name(key.clone())]))?);
                    out.extend(one(Operation::new("", vec![value.clone()]))?);
                }
            }
            out.extend_from_slice(b"\nID\n");
            out.extend_from_slice(&image.content);
            out.extend_from_slice(b"\nEI");
        }
        out.push(b'\n');
    }
    Ok(out)
}

/// Store the objects a rewrite needs and register them in `resources`.
fn apply(
    doc: &mut Document,
    rewrite: Rewrite,
    resources: &mut Dictionary,
) -> Result<Vec<u8>, PdfError> {
    let mut xobjects = resources
        .get(b"XObject")
        .ok()
        .and_then(|o| o.as_dict().ok())
        .cloned()
        .unwrap_or_default();
    for (name, object) in rewrite.replaced {
        let id = match object {
            NewObject::Image {
                mut image,
                soft_mask,
            } => {
                if let Some(mask) = soft_mask {
                    let mask = doc.add_object(mask);
                    image.dict.set("SMask", Object::Reference(mask));
                }
                doc.add_object(image)
            }
            NewObject::Form {
                mut dict,
                mut resources,
                rewrite,
            } => {
                let body = apply(doc, *rewrite, &mut resources)?;
                for key in [&b"Filter"[..], b"DecodeParms", b"Metadata", b"PieceInfo"] {
                    dict.remove(key);
                }
                dict.set("Resources", Object::Dictionary(resources));
                let mut stream = Stream::new(dict, body);
                let _ = stream.compress();
                doc.add_object(stream)
            }
        };
        xobjects.set(name, Object::Reference(id));
    }
    if !xobjects.is_empty() {
        resources.set("XObject", Object::Dictionary(xobjects));
    }
    encode(rewrite.ops)
}

fn walk_page(
    doc: &Document,
    page_id: ObjectId,
    rects: &[[f32; 4]],
) -> Result<(Vec<Glyph>, Excision, Option<Rewrite>, Dictionary), PdfError> {
    let resources = page_resources(doc, page_id);
    let mut walker = Walker {
        doc,
        rects,
        glyphs: Vec::new(),
        excision: Excision::default(),
        next_name: 0,
    };
    let content = page_content(doc, page_id);
    let rewrite = walker.walk(&content, &resources, State::new(IDENTITY), 0)?;
    Ok((walker.glyphs, walker.excision, rewrite, resources))
}

/// Every glyph on the page, in drawing order.
pub fn page_glyphs(doc: &Document, page_id: ObjectId) -> Result<Vec<Glyph>, PdfError> {
    Ok(walk_page(doc, page_id, &[])?.0)
}

/// Remove the text and image data under `rects` (page user space).
///
/// Replaced XObjects stay referenced until [`drop_unused_xobjects`] and
/// `prune_objects` run.
pub fn excise_page(
    doc: &mut Document,
    page_id: ObjectId,
    rects: &[[f32; 4]],
) -> Result<Excision, PdfError> {
    if rects.is_empty() {
        return Ok(Excision::default());
    }
    let (_, excision, rewrite, mut resources) = walk_page(doc, page_id, rects)?;
    if let Some(rewrite) = rewrite {
        let body = apply(doc, rewrite, &mut resources)?;
        let mut stream = Stream::new(dictionary! {}, body);
        let _ = stream.compress();
        let contents = doc.add_object(stream);
        let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
        page.set("Contents", Object::Reference(contents));
        page.set("Resources", Object::Dictionary(resources));
    }
    Ok(excision)
}

/// Give each page a resource list holding only the XObjects it still draws.
///
/// Pages often share one list, so an image or form replaced on one page would
/// otherwise stay in the file, unredacted, through another page's entry.
pub fn drop_unused_xobjects(doc: &mut Document) {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut updates = Vec::new();
    for page_id in pages {
        let mut resources = page_resources(doc, page_id);
        let Some(xobjects) = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
        else {
            continue;
        };
        let mut used = HashSet::new();
        used_names(doc, &page_content(doc, page_id), &xobjects, &mut used, 0);
        let mut keep = Dictionary::new();
        for (name, value) in xobjects.iter() {
            if used.contains(name) {
                keep.set(name.clone(), value.clone());
            }
        }
        resources.set("XObject", Object::Dictionary(keep));
        updates.push((page_id, resources));
    }
    for (page_id, resources) in updates {
        if let Ok(page) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
            page.set("Resources", Object::Dictionary(resources));
        }
    }
}

/// Names invoked by `content`, including through forms that borrow the page's
/// resources.
fn used_names(
    doc: &Document,
    content: &[u8],
    xobjects: &Dictionary,
    used: &mut HashSet<Vec<u8>>,
    depth: u32,
) {
    let Ok(content) = Content::decode(content) else {
        // Unreadable: keep everything rather than break the page.
        used.extend(xobjects.iter().map(|(k, _)| k.clone()));
        return;
    };
    for op in content.operations {
        if op.operator != "Do" {
            continue;
        }
        let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) else {
            continue;
        };
        if !used.insert(name.to_vec()) || depth > MAX_FORM_DEPTH {
            continue;
        }
        let form = xobjects
            .get(name)
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_stream().ok());
        if let Some(form) = form {
            let is_form = form.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Form");
            if is_form && !form.dict.has(b"Resources") {
                let body = form
                    .decompressed_content()
                    .unwrap_or_else(|_| form.content.clone());
                used_names(doc, &body, xobjects, used, depth + 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::StringFormat;

    fn literal(text: &str) -> Object {
        Object::String(text.as_bytes().to_vec(), StringFormat::Literal)
    }

    /// A one-page document with Helvetica as `F1`.
    fn page(content: &str) -> (Document, ObjectId) {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let contents = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            "Contents" => contents,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![Object::Reference(page_id)], "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        (doc, page_id)
    }

    fn text_of(doc: &Document, page_id: ObjectId) -> String {
        page_glyphs(doc, page_id)
            .unwrap()
            .iter()
            .map(|g| g.text.as_str())
            .collect()
    }

    fn around(doc: &Document, page_id: ObjectId, word: &str) -> [f32; 4] {
        let glyphs = page_glyphs(doc, page_id).unwrap();
        let all: String = glyphs.iter().map(|g| g.text.as_str()).collect();
        let start = all.find(word).unwrap();
        let hit = &glyphs[start..start + word.len()];
        [
            hit[0].bbox[0],
            hit[0].bbox[1],
            hit[hit.len() - 1].bbox[2],
            hit[0].bbox[3],
        ]
    }

    #[test]
    fn removes_only_the_covered_word_and_keeps_positions() {
        let (mut doc, id) = page("BT /F1 12 Tf 50 700 Td (alpha SECRET omega) Tj ET");
        let last = |d: &Document| page_glyphs(d, id).unwrap().last().unwrap().origin;
        let before = last(&doc);
        let rect = around(&doc, id, "SECRET");
        let result = excise_page(&mut doc, id, &[rect]).unwrap();
        assert_eq!(result.text_runs, 1);
        assert_eq!(text_of(&doc, id), "alpha  omega");
        let after = last(&doc);
        assert!((before.0 - after.0).abs() < 0.05, "{before:?} {after:?}");
    }

    #[test]
    fn follows_cm_tm_and_quote_operators() {
        for content in [
            "0.5 0 0 0.5 0 0 cm BT /F1 12 Tf 72 700 Td (SECRET) Tj ET",
            "BT /F1 1 Tf 12 0 0 12 72 700 Tm (SECRET) Tj ET",
            "q 2 0 0 2 10 10 cm Q BT /F1 12 Tf 14 TL 72 700 Td (SECRET) ' ET",
            "BT /F1 12 Tf 72 700 Td [(SEC) -20 (RET)] TJ ET",
        ] {
            let (mut doc, id) = page(content);
            let glyphs = page_glyphs(&doc, id).unwrap();
            let rect = [
                glyphs[0].bbox[0],
                glyphs[0].bbox[1],
                glyphs[5].bbox[2],
                glyphs[0].bbox[3],
            ];
            excise_page(&mut doc, id, &[rect]).unwrap();
            assert_eq!(text_of(&doc, id), "", "{content}");
        }
    }

    #[test]
    fn leaves_text_outside_the_rectangle() {
        let (mut doc, id) = page("BT /F1 12 Tf 400 100 Td (KEEP) Tj ET");
        let result = excise_page(&mut doc, id, &[[0.0, 700.0, 100.0, 800.0]]).unwrap();
        assert_eq!(result, Excision::default());
        assert_eq!(text_of(&doc, id), "KEEP");
    }

    #[test]
    fn descends_into_form_xobjects() {
        let (mut doc, id) = page("q 1 0 0 1 100 100 cm /Fm Do Q");
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let body = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F2".into(), 12.into()]),
                Operation::new("Tj", vec![literal("INSIDEFORM")]),
                Operation::new("ET", vec![]),
            ],
        };
        let form = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 200.into(), 50.into()],
                "Resources" => dictionary! { "Font" => dictionary! { "F2" => font } },
            },
            body.encode().unwrap(),
        ));
        doc.get_object_mut(id)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .get_mut(b"Resources")
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("XObject", dictionary! { "Fm" => form });

        excise_page(&mut doc, id, &[[90.0, 90.0, 300.0, 120.0]]).unwrap();
        drop_unused_xobjects(&mut doc);
        doc.prune_objects();
        assert_eq!(text_of(&doc, id), "");
        assert!(doc.get_object(form).is_err(), "old form must be gone");
    }

    #[test]
    fn blanks_covered_image_pixels() {
        let (mut doc, id) = page("q 100 0 0 100 0 0 cm /Im Do Q");
        let image = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => 10, "Height" => 10,
                "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
            },
            vec![200u8; 100],
        ));
        doc.get_object_mut(id)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .get_mut(b"Resources")
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("XObject", dictionary! { "Im" => image });

        // The top half of the image.
        let result = excise_page(&mut doc, id, &[[0.0, 50.0, 100.0, 100.0]]).unwrap();
        assert_eq!(result.images, 1);
        drop_unused_xobjects(&mut doc);
        doc.prune_objects();
        assert!(
            doc.get_object(image).is_err(),
            "original pixels must be gone"
        );

        let samples = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .find(|s| s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))
            .map(|s| {
                s.decompressed_content()
                    .unwrap_or_else(|_| s.content.clone())
            })
            .unwrap();
        assert!(samples[..50].iter().all(|&v| v == 0));
        assert!(samples[50..].iter().all(|&v| v == 200));
    }
}
