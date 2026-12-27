// Text watermark across all (or selected) pages.
//
// Implementation: draw the text centred on each target page, with low
// opacity, rotated 45°, as a layer on top of the existing content.

use crate::pdf::geometry::PageGeometry;
use crate::pdf::overlay;
use crate::pdf::PdfError;
use lopdf::content::Operation;
use lopdf::{Document, Object};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct WatermarkOpts<'a> {
    pub text: &'a str,
    pub opacity: f32, // 0.0..=1.0
    pub font_size: f32,
    /// Rotation in degrees, CCW. -45.0 is a common diagonal watermark.
    pub rotation_deg: f32,
    /// Gray level 0.0 (black) ..= 1.0 (white).
    pub gray: f32,
}

impl<'a> Default for WatermarkOpts<'a> {
    fn default() -> Self {
        WatermarkOpts {
            text: "DRAFT",
            opacity: 0.25,
            font_size: 72.0,
            rotation_deg: 45.0,
            gray: 0.6,
        }
    }
}

pub fn watermark(
    input: &Path,
    output: &Path,
    opts: WatermarkOpts<'_>,
    pages: &[u32],
) -> Result<u32, PdfError> {
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    if opts.text.is_empty() {
        return Err(PdfError::Other("watermark text is empty".into()));
    }
    if !(0.0..=1.0).contains(&opts.opacity) {
        return Err(PdfError::Other("opacity must be in 0.0..=1.0".into()));
    }

    let mut doc = Document::load(input)?;
    let page_map = doc.get_pages();
    let total = page_map.len() as u32;
    let targets: BTreeSet<u32> = if pages.is_empty() {
        (1..=total).collect()
    } else {
        for &p in pages {
            if p == 0 || p > total {
                return Err(PdfError::Other(format!(
                    "page {} out of range (1..={})",
                    p, total
                )));
            }
        }
        pages.iter().copied().collect()
    };

    let text = overlay::encode_text(opts.text)?;
    let font_id = overlay::add_helvetica(&mut doc, false);
    let gs_id = overlay::add_opacity(&mut doc, opts.opacity);
    let half_width = overlay::text_width(&text, opts.font_size, false) / 2.0;
    let theta = opts.rotation_deg.to_radians();
    let (sin_t, cos_t) = theta.sin_cos();

    let mut applied = 0u32;
    for (page_num, page_id) in &page_map {
        if !targets.contains(page_num) {
            continue;
        }
        let (w, h) = PageGeometry::of(&doc, *page_id).size();
        let ops = vec![
            Operation::new("gs", vec!["SlabGS".into()]),
            Operation::new("g", vec![Object::Real(opts.gray)]),
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["SlabF".into(), opts.font_size.into()]),
            // Rotate about the page centre, then step back half the text.
            Operation::new(
                "Tm",
                [cos_t, sin_t, -sin_t, cos_t, w / 2.0, h / 2.0]
                    .into_iter()
                    .map(Object::Real)
                    .collect(),
            ),
            Operation::new(
                "Td",
                vec![
                    Object::Real(-half_width),
                    Object::Real(-opts.font_size * 0.35),
                ],
            ),
            Operation::new("Tj", vec![overlay::text_operand(text.clone())]),
            Operation::new("ET", vec![]),
        ];
        overlay::add_overlay(
            &mut doc,
            *page_id,
            ops,
            &[("SlabF", font_id)],
            &[("SlabGS", gs_id)],
        )?;
        applied += 1;
    }

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.compress();
    doc.save(output)?;
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;

    #[test]
    fn watermark_all_pages() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 3);
        let opts = WatermarkOpts {
            text: "CONFIDENTIAL",
            ..Default::default()
        };
        let n = watermark(&src, &dst, opts, &[]).unwrap();
        assert_eq!(n, 3);
        // Output must still be a valid 3-page PDF.
        assert_eq!(crate::pdf::split::page_count(&dst).unwrap(), 3);
    }

    #[test]
    fn watermark_rejects_empty_text() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 1);
        let opts = WatermarkOpts {
            text: "",
            ..Default::default()
        };
        assert!(watermark(&src, &dst, opts, &[]).is_err());
    }

    #[test]
    fn watermark_rejects_bad_opacity() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 1);
        let opts = WatermarkOpts {
            opacity: 2.0,
            ..Default::default()
        };
        assert!(watermark(&src, &dst, opts, &[]).is_err());
    }
}
