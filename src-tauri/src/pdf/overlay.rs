// Draw on top of existing pages without damaging what is already there.
//
// Shared by every tool that stamps a page (watermark, page numbers, Bates,
// header/footer, legal stamp, ink annotations, redaction bars). It:
//
//   * keeps the page's existing fonts and images, wherever they are declared;
//   * isolates the original content in q ... Q so a leftover transform cannot
//     move, scale or flip the stamp;
//   * positions the stamp in the coordinates the reader sees, so rotated and
//     cropped pages work;
//   * encodes text for the built-in Helvetica (WinAnsi).

use crate::pdf::geometry::{page_content, page_resources, resolve, PageGeometry};
use crate::pdf::PdfError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};

/// Draw `ops` over a page.
///
/// `ops` are written in displayed coordinates: origin at the bottom-left of
/// the page as the reader sees it, `PageGeometry::size` wide and tall. Fonts
/// and graphics states are referred to by the placeholder names given here;
/// they are renamed if the page already uses a name.
pub fn add_overlay(
    doc: &mut Document,
    page_id: ObjectId,
    mut ops: Vec<Operation>,
    fonts: &[(&str, ObjectId)],
    gstates: &[(&str, ObjectId)],
) -> Result<(), PdfError> {
    let geometry = PageGeometry::of(doc, page_id);
    let mut resources = page_resources(doc, page_id);

    for (category, operator, entries) in [("Font", "Tf", fonts), ("ExtGState", "gs", gstates)] {
        if entries.is_empty() {
            continue;
        }
        let mut dict = resources
            .get(category.as_bytes())
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        for (placeholder, id) in entries {
            let name = unused_name(&dict, placeholder, *id);
            for op in ops.iter_mut().filter(|op| op.operator == operator) {
                if let Some(Object::Name(n)) = op.operands.first_mut() {
                    if n.as_slice() == placeholder.as_bytes() {
                        *n = name.clone().into_bytes();
                    }
                }
            }
            dict.set(name.into_bytes(), Object::Reference(*id));
        }
        resources.set(category, Object::Dictionary(dict));
    }

    let mut placed = vec![Operation::new("q", vec![])];
    placed.push(Operation::new(
        "cm",
        geometry
            .to_user()
            .iter()
            .map(|v| Object::Real(*v))
            .collect(),
    ));
    placed.extend(ops);
    placed.push(Operation::new("Q", vec![]));
    let body = Content { operations: placed }
        .encode()
        .map_err(|e| PdfError::Other(format!("Failed to encode overlay: {e}")))?;

    wrap_content(doc, page_id, "", &body)?;

    let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
    page.set("Resources", Object::Dictionary(resources));
    Ok(())
}

/// Put `lead` before a page's existing content and `tail` after it, without
/// rewriting the content itself.
///
/// The original content's own q/Q (and BT/ET) are balanced first, so it
/// cannot undo whatever `lead` set up, and `tail` starts from a clean state.
pub(crate) fn wrap_content(
    doc: &mut Document,
    page_id: ObjectId,
    lead: &str,
    tail: &[u8],
) -> Result<(), PdfError> {
    let balance = Balance::of(&page_content(doc, page_id));
    let mut before = lead.to_string();
    before.push_str(&"q\n".repeat(balance.missing_q + 1));
    let mut after = String::from("\n");
    if balance.open_text {
        after.push_str("ET\n");
    }
    after.push_str(&"Q\n".repeat(balance.open_q + 1));

    let before = doc.add_object(Stream::new(dictionary! {}, before.into_bytes()));
    let mut after = after.into_bytes();
    after.extend_from_slice(tail);
    let mut after = Stream::new(dictionary! {}, after);
    let _ = after.compress();
    let after = doc.add_object(after);

    let existing = crate::pdf::geometry::content_stream_ids(doc, page_id);
    let mut contents = Vec::with_capacity(existing.len() + 2);
    contents.push(Object::Reference(before));
    contents.extend(existing.into_iter().map(Object::Reference));
    contents.push(Object::Reference(after));

    let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
    page.set("Contents", Object::Array(contents));
    Ok(())
}

fn unused_name(dict: &Dictionary, wanted: &str, id: ObjectId) -> String {
    let mut name = wanted.to_string();
    let mut n = 1;
    while let Ok(existing) = dict.get(name.as_bytes()) {
        if existing.as_reference().ok() == Some(id) {
            break;
        }
        n += 1;
        name = format!("{wanted}{n}");
    }
    name
}

struct Balance {
    /// `Q` operators with no matching `q`.
    missing_q: usize,
    /// `q` operators still open at the end (counted after `missing_q`).
    open_q: usize,
    open_text: bool,
}

impl Balance {
    fn of(content: &[u8]) -> Self {
        let mut depth: i64 = 0;
        let mut lowest: i64 = 0;
        let mut open_text = false;
        if let Ok(content) = Content::decode(content) {
            for op in content.operations {
                match op.operator.as_str() {
                    "q" => depth += 1,
                    "Q" => {
                        depth -= 1;
                        lowest = lowest.min(depth);
                    }
                    "BT" => open_text = true,
                    "ET" => open_text = false,
                    _ => {}
                }
            }
        }
        Balance {
            missing_q: (-lowest) as usize,
            open_q: (depth - lowest) as usize,
            open_text,
        }
    }
}

/// A standard Helvetica font object with WinAnsi encoding.
pub fn add_helvetica(doc: &mut Document, bold: bool) -> ObjectId {
    let base = if bold { "Helvetica-Bold" } else { "Helvetica" };
    doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => base,
        "Encoding" => "WinAnsiEncoding",
    })
}

/// An ExtGState that sets fill and stroke opacity.
pub fn add_opacity(doc: &mut Document, opacity: f32) -> ObjectId {
    doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => Object::Real(opacity),
        "CA" => Object::Real(opacity),
    })
}

/// Is `object` (possibly indirect) a Helvetica-family name?
pub fn base_font(doc: &Document, font: &Dictionary) -> String {
    font.get(b"BaseFont")
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_name().ok())
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .unwrap_or_default()
}

/// The WinAnsi (Windows-1252) byte for a character, if it has one.
fn win_ansi_byte(c: char) -> Option<u8> {
    const HIGH: [(char, u8); 27] = [
        ('€', 0x80),
        ('‚', 0x82),
        ('ƒ', 0x83),
        ('„', 0x84),
        ('…', 0x85),
        ('†', 0x86),
        ('‡', 0x87),
        ('ˆ', 0x88),
        ('‰', 0x89),
        ('Š', 0x8A),
        ('‹', 0x8B),
        ('Œ', 0x8C),
        ('Ž', 0x8E),
        ('‘', 0x91),
        ('’', 0x92),
        ('“', 0x93),
        ('”', 0x94),
        ('•', 0x95),
        ('–', 0x96),
        ('—', 0x97),
        ('˜', 0x98),
        ('™', 0x99),
        ('š', 0x9A),
        ('›', 0x9B),
        ('œ', 0x9C),
        ('ž', 0x9E),
        ('Ÿ', 0x9F),
    ];
    match c {
        ' '..='~' => Some(c as u8),
        '\u{a0}'..='\u{ff}' => Some(c as u32 as u8),
        '\t' => Some(b' '),
        _ => HIGH.iter().find(|(h, _)| *h == c).map(|(_, b)| *b),
    }
}

/// Encode stamp text for Helvetica, rejecting characters it cannot draw.
pub fn encode_text(text: &str) -> Result<Vec<u8>, PdfError> {
    text.chars()
        .map(|c| {
            win_ansi_byte(c).ok_or_else(|| {
                PdfError::Other(format!(
                    "the built-in font cannot draw {c:?}; use Latin characters"
                ))
            })
        })
        .collect()
}

/// Like [`encode_text`] for text the user did not type (such as a file name):
/// characters the font cannot draw become `?`.
pub fn encode_text_lossy(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| win_ansi_byte(c).unwrap_or(b'?'))
        .collect()
}

/// A PDF string operand holding already-encoded text.
pub fn text_operand(bytes: Vec<u8>) -> Object {
    Object::String(bytes, StringFormat::Literal)
}

/// Advance widths for ASCII 32..=126 in 1/1000 em (standard 14 font metrics).
#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

#[rustfmt::skip]
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Width of one WinAnsi byte in 1/1000 em.
pub fn helvetica_glyph_width(byte: u8, bold: bool) -> f32 {
    let table = if bold { &HELVETICA_BOLD } else { &HELVETICA };
    match byte {
        32..=126 => table[(byte - 32) as usize] as f32,
        _ => 556.0,
    }
}

/// Width of encoded text at `size` points.
pub fn text_width(bytes: &[u8], size: f32, bold: bool) -> f32 {
    bytes
        .iter()
        .map(|&b| helvetica_glyph_width(b, bold))
        .sum::<f32>()
        * size
        / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_latin_and_rejects_others() {
        assert_eq!(encode_text("é€—").unwrap(), vec![0xE9, 0x80, 0x97]);
        assert!(encode_text("機密").is_err());
        assert_eq!(encode_text_lossy("a機"), b"a?".to_vec());
    }

    #[test]
    fn balance_counts_unmatched_operators() {
        let b = Balance::of(b"Q q q Q BT");
        assert_eq!((b.missing_q, b.open_q, b.open_text), (1, 1, true));
    }
}
