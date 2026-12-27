// Auto-Redact: find regex matches in a PDF's text and destroy them.
//
// Each page is walked glyph by glyph, glyphs are grouped into lines by their
// baseline, and the patterns run over those lines. Every match becomes a
// redaction region at its real position and goes through the same pipeline as
// hand-drawn true redaction: the characters are removed from the file, not
// just covered.
//
// Built-in regex presets:
//   "email"   — RFC-ish email addresses
//   "ssn"     — US Social Security numbers (XXX-XX-XXXX)
//   "phone"   — North American phone numbers
//   "cc"      — credit-card-shaped digit groups
//
// Custom patterns can be passed in. We compile them with the `regex` crate.

use crate::pdf::geometry::resolve;
use crate::pdf::redact_true::{page_glyphs, redact_regions, Glyph};
use crate::pdf::PdfError;
use lopdf::{Document, Object, ObjectId};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AutoRedactOpts {
    /// Custom regex patterns. May be empty if only presets are used.
    #[serde(default)]
    pub patterns: Vec<String>,
    /// Preset names: "email" | "ssn" | "phone" | "cc".
    #[serde(default)]
    pub presets: Vec<String>,
    /// 0.0 = pure black, 1.0 = white. Defaults to 0.
    #[serde(default)]
    pub gray: f32,
}

// Public so the Beacon PII detector (`ai::pii`) can reuse the same patterns
// for the discover-then-redact two-step flow. Keep these in sync — Slab
// guarantees that "PII found by the Beacon panel" and "what auto-redact's
// preset will black out" cover the same matches.
pub const PRESET_EMAIL: &str = r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}";
pub const PRESET_SSN: &str = r"\b\d{3}-\d{2}-\d{4}\b";
pub const PRESET_PHONE: &str = r"\b(?:\+?1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}\b";
pub const PRESET_CC: &str = r"\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b";

pub fn auto_redact(input: &Path, output: &Path, opts: AutoRedactOpts) -> Result<u32, PdfError> {
    // Compile all patterns up front so we fail fast on bad input.
    let mut regexes: Vec<Regex> = Vec::new();
    for name in &opts.presets {
        let pat = match name.as_str() {
            "email" => PRESET_EMAIL,
            "ssn" => PRESET_SSN,
            "phone" => PRESET_PHONE,
            "cc" => PRESET_CC,
            other => {
                return Err(PdfError::Other(format!("Unknown preset: {other}")));
            }
        };
        let re = Regex::new(pat).map_err(|e| PdfError::Other(format!("Regex error: {e}")))?;
        regexes.push(re);
    }
    for p in &opts.patterns {
        let re = Regex::new(p).map_err(|e| PdfError::Other(format!("Custom regex {p:?}: {e}")))?;
        regexes.push(re);
    }
    if regexes.is_empty() {
        return Err(PdfError::Other(
            "No patterns or presets provided for auto-redact.".into(),
        ));
    }

    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();

    let mut regions: BTreeMap<u32, Vec<[f32; 4]>> = BTreeMap::new();
    let mut match_count = 0u32;
    for (&page_num, &page_id) in &pages {
        let glyphs = page_glyphs(&doc, page_id)?;
        for line in lines(&glyphs) {
            let (text, owners) = line_text(&line);
            for re in &regexes {
                for m in re.find_iter(&text).filter(|m| !m.is_empty()) {
                    match_count += 1;
                    let hit = &owners[m.start()..m.end()];
                    // One box per glyph keeps rotated text tight.
                    let mut last = None;
                    for index in hit.iter().copied().flatten() {
                        if last != Some(index) {
                            regions
                                .entry(page_num)
                                .or_default()
                                .push(line[index].bbox);
                            last = Some(index);
                        }
                    }
                }
            }
        }
    }

    if regions.is_empty() {
        // Nothing matched. Still produce a copy of the input as output so
        // callers can swap files predictably.
        std::fs::copy(input, output)?;
        return Ok(0);
    }

    // Links and notes can repeat a match (mailto:, comment text).
    for &page_id in pages.values() {
        remove_matching_annotations(&mut doc, page_id, &regexes);
    }
    for rects in regions.values_mut() {
        *rects = merge_boxes(rects);
    }
    redact_regions(&mut doc, &regions, opts.gray.clamp(0.0, 1.0))?;

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.compress();
    doc.save(output)?;
    Ok(match_count)
}

/// Group glyphs that share a baseline, each line ordered along its direction.
fn lines(glyphs: &[Glyph]) -> Vec<Vec<&Glyph>> {
    // (direction in whole degrees, distance of the baseline from the origin)
    let place = |g: &Glyph| {
        let angle = g.direction.1.atan2(g.direction.0).to_degrees().round() as i32;
        let offset = g.direction.0 * g.origin.1 - g.direction.1 * g.origin.0;
        (angle, offset)
    };
    let along = |g: &Glyph| g.direction.0 * g.origin.0 + g.direction.1 * g.origin.1;

    let mut sorted: Vec<&Glyph> = glyphs.iter().collect();
    sorted.sort_by(|a, b| {
        let (a, b) = (place(a), place(b));
        a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))
    });

    let mut out: Vec<Vec<&Glyph>> = Vec::new();
    let mut current = (i32::MIN, 0.0f32);
    for glyph in sorted {
        let (angle, offset) = place(glyph);
        let same = angle == current.0 && (offset - current.1).abs() <= glyph.height.max(1.0) * 0.3;
        match out.last_mut() {
            Some(line) if same => line.push(glyph),
            _ => {
                current = (angle, offset);
                out.push(vec![glyph]);
            }
        }
    }
    for line in &mut out {
        line.sort_by(|a, b| along(a).total_cmp(&along(b)));
    }
    out
}

/// A line as text, plus which glyph produced each byte (`None` for the spaces
/// inferred from gaps).
fn line_text(line: &[&Glyph]) -> (String, Vec<Option<usize>>) {
    let mut text = String::new();
    let mut owners = Vec::new();
    let mut end: Option<(f32, f32)> = None;
    for (index, g) in line.iter().enumerate() {
        if let Some((x, y)) = end {
            let gap = (g.origin.0 - x) * g.direction.0 + (g.origin.1 - y) * g.direction.1;
            if gap > g.height * 0.18 && !text.ends_with(' ') && g.text != " " {
                text.push(' ');
                owners.push(None);
            }
        }
        text.push_str(&g.text);
        owners.resize(text.len(), Some(index));
        end = Some((
            g.origin.0 + g.direction.0 * g.advance,
            g.origin.1 + g.direction.1 * g.advance,
        ));
    }
    (text, owners)
}

/// Join boxes that touch on the same line into one bar.
fn merge_boxes(boxes: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    for &b in boxes {
        match out.last_mut() {
            Some(last)
                if (last[1] - b[1]).abs() < 0.5
                    && (last[3] - b[3]).abs() < 0.5
                    && b[0] <= last[2] + 1.0
                    && b[0] >= last[0] =>
            {
                last[2] = last[2].max(b[2]);
            }
            _ => out.push(b),
        }
    }
    out
}

fn remove_matching_annotations(doc: &mut Document, page_id: ObjectId, regexes: &[Regex]) {
    let Some(annots) = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
    else {
        return;
    };
    let matches = |object: Option<&Object>| {
        object
            .and_then(crate::pdf::metadata::decode_text)
            .is_some_and(|t| regexes.iter().any(|re| re.is_match(&t)))
    };
    let doomed: Vec<ObjectId> = annots
        .iter()
        .filter_map(|a| a.as_reference().ok())
        .filter(|&id| {
            let Ok(annot) = doc.get_dictionary(id) else {
                return false;
            };
            let uri = annot
                .get(b"A")
                .ok()
                .map(|o| resolve(doc, o))
                .and_then(|o| o.as_dict().ok())
                .and_then(|a| a.get(b"URI").ok());
            matches(annot.get(b"Contents").ok()) || matches(annot.get(b"V").ok()) || matches(uri)
        })
        .collect();
    for id in doomed {
        doc.delete_object(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    fn pdf_with_text(text: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font },
        });
        // Build a simple content stream: BT /F1 12 Tf 50 700 Td (text) Tj ET
        let safe_text: String = text
            .chars()
            .map(|c| match c {
                '(' => '['.to_string(),
                ')' => ']'.to_string(),
                '\\' => "/".to_string(),
                c => c.to_string(),
            })
            .collect::<Vec<_>>()
            .join("");
        let content = format!(
            "BT /F1 12 Tf 50 700 Td ({safe_text}) Tj ET\n",
            safe_text = safe_text
        );
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => stream_id,
            "Resources" => resources,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page_id)],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog);
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    }

    #[test]
    fn requires_some_pattern() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, pdf_with_text("hello")).unwrap();
        let r = auto_redact(
            &input,
            &output,
            AutoRedactOpts {
                patterns: vec![],
                presets: vec![],
                gray: 0.0,
            },
        );
        assert!(r.is_err());
    }

    #[test]
    fn unknown_preset_errors() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, pdf_with_text("hello")).unwrap();
        let r = auto_redact(
            &input,
            &output,
            AutoRedactOpts {
                patterns: vec![],
                presets: vec!["bogus".into()],
                gray: 0.0,
            },
        );
        assert!(r.is_err());
    }

    #[test]
    fn no_matches_copies_file() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, pdf_with_text("hello world")).unwrap();
        let n = auto_redact(
            &input,
            &output,
            AutoRedactOpts {
                patterns: vec![],
                presets: vec!["email".into()],
                gray: 0.0,
            },
        )
        .unwrap();
        assert_eq!(n, 0);
        assert!(output.exists());
    }

    #[test]
    fn invalid_custom_regex_errors() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, pdf_with_text("hello")).unwrap();
        let r = auto_redact(
            &input,
            &output,
            AutoRedactOpts {
                patterns: vec!["[invalid(".into()],
                presets: vec![],
                gray: 0.0,
            },
        );
        assert!(r.is_err());
    }
}
