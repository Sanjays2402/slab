// Redact regions on chosen pages.
//
// True redaction in PDF is hard: you have to find content stream tokens that
// fall inside the rectangle and delete them, then black-bar the visible area.
// For v1 we ship the visible-black-bar half — opaque filled rectangles that
// fully cover the rectangle so the rendered output looks redacted in every
// viewer. (Future work: pair this with a text-extraction pass that strips
// matching glyphs from the underlying content stream.)
//
// We append a graphics-state stream that:
//   1. Sets fill color to black (or user-chosen)
//   2. Draws filled rectangles on top of existing content
//
// Each rectangle is given in 0..100 percentages of MediaBox so the UI doesn't
// have to think in points.

use crate::pdf::geometry::{transform_rect, PageGeometry};
use crate::pdf::overlay;
use crate::pdf::PdfError;
use lopdf::content::Operation;
use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct RedactRect {
    pub page: u32, // 1-based
    pub left_pct: f32,
    pub bottom_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RedactOpts {
    pub rects: Vec<RedactRect>,
    /// 0.0 = black, 1.0 = white. Defaults to 0.
    pub gray: f32,
}

/// Returns the number of rectangles actually painted.
pub fn redact(input: &Path, output: &Path, opts: RedactOpts) -> Result<u32, PdfError> {
    if opts.rects.is_empty() {
        return Err(PdfError::Other("No redaction rectangles supplied.".into()));
    }
    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();

    let mut by_page: BTreeMap<u32, Vec<[f32; 4]>> = BTreeMap::new();
    for rect in &opts.rects {
        let Some(&page_id) = pages.get(&rect.page) else {
            continue;
        };
        let geometry = PageGeometry::of(&doc, page_id);
        by_page
            .entry(rect.page)
            .or_default()
            .push(geometry.percent_rect(
                rect.left_pct,
                rect.bottom_pct,
                rect.right_pct,
                rect.top_pct,
            ));
    }

    let mut applied = 0u32;
    for (page, rects) in by_page {
        applied += paint_bars(&mut doc, pages[&page], &rects, opts.gray)?;
    }

    doc.compress();
    doc.save(output)?;
    Ok(applied)
}

/// Paint opaque bars over rectangles given in the page's user space. Returns
/// how many were painted (slivers under one point are skipped).
pub fn paint_bars(
    doc: &mut Document,
    page_id: ObjectId,
    rects: &[[f32; 4]],
    gray: f32,
) -> Result<u32, PdfError> {
    let to_display = PageGeometry::of(doc, page_id).from_user();
    let gray = Object::Real(gray.clamp(0.0, 1.0));
    let mut ops = vec![Operation::new("g", vec![gray])];
    let mut painted = 0u32;
    for &rect in rects {
        let [x1, y1, x2, y2] = transform_rect(to_display, rect);
        if (x2 - x1) < 1.0 || (y2 - y1) < 1.0 {
            continue;
        }
        ops.push(Operation::new(
            "re",
            [x1, y1, x2 - x1, y2 - y1]
                .into_iter()
                .map(Object::Real)
                .collect(),
        ));
        ops.push(Operation::new("f", vec![]));
        painted += 1;
    }
    if painted > 0 {
        overlay::add_overlay(doc, page_id, ops, &[], &[])?;
    }
    Ok(painted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    fn sample_pdf() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let contents = doc.add_object(Stream::new(dictionary! {}, b"".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => contents,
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
    fn redact_paints_rectangle() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf()).unwrap();

        let n = redact(
            &input,
            &output,
            RedactOpts {
                rects: vec![RedactRect {
                    page: 1,
                    left_pct: 10.0,
                    bottom_pct: 10.0,
                    right_pct: 50.0,
                    top_pct: 30.0,
                }],
                gray: 0.0,
            },
        )
        .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn empty_rects_errors() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf()).unwrap();
        let r = redact(
            &input,
            &output,
            RedactOpts {
                rects: vec![],
                gray: 0.0,
            },
        );
        assert!(r.is_err());
    }
}
