// Headers & Footers — adds a text band to the top and/or bottom of every
// (or chosen) page. Supports placeholders: {n}, {total}, {date}, {filename}.
//
// Implementation note: this is essentially page_numbers.rs with two text
// fields (header + footer) and a slightly richer placeholder set. One font
// object is shared by every stamped page.

use crate::pdf::geometry::PageGeometry;
use crate::pdf::overlay;
use crate::pdf::PdfError;
use lopdf::content::Operation;
use lopdf::{Document, Object};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HFAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HFOpts {
    /// Optional header text. None = no header.
    pub header: Option<String>,
    pub header_align: HFAlign,
    /// Optional footer text. None = no footer.
    pub footer: Option<String>,
    pub footer_align: HFAlign,
    pub font_size: f32,
    pub margin: f32,
    /// 0..=1 gray. 0 = black.
    pub gray: f32,
    /// Filename for the {filename} placeholder.
    pub filename: String,
    /// ISO date (YYYY-MM-DD) for the {date} placeholder. Empty disables.
    pub date: String,
    /// Page selection (1-based). Empty = every page.
    pub pages: Vec<u32>,
}

pub fn apply(input: &Path, output: &Path, opts: HFOpts) -> Result<u32, PdfError> {
    if opts.header.is_none() && opts.footer.is_none() {
        return Err(PdfError::Other("Provide a header or a footer.".into()));
    }
    let mut doc = Document::load(input)?;
    let page_pairs: Vec<(u32, lopdf::ObjectId)> = doc.get_pages().into_iter().collect();
    let total = page_pairs.len() as u32;

    // Check the typed text before touching anything.
    for template in [&opts.header, &opts.footer].into_iter().flatten() {
        overlay::encode_text(
            &template
                .replace("{n}", "")
                .replace("{total}", "")
                .replace("{filename}", "")
                .replace("{date}", ""),
        )?;
    }

    // Shared Helvetica font object — one for all pages.
    let font_id = overlay::add_helvetica(&mut doc, false);
    let mut applied = 0u32;

    for (n, page_id) in &page_pairs {
        if !opts.pages.is_empty() && !opts.pages.contains(n) {
            continue;
        }
        let (w, h) = PageGeometry::of(&doc, *page_id).size();
        let mut ops = vec![Operation::new(
            "g",
            vec![Object::Real(opts.gray.clamp(0.0, 1.0))],
        )];
        let lines = [
            (&opts.header, h - opts.margin, opts.header_align),
            (&opts.footer, opts.margin, opts.footer_align),
        ];
        for (template, y, align) in lines {
            if let Some(template) = template {
                let text = render(template, *n, total, &opts.filename, &opts.date);
                push_text(&mut ops, &text, opts.font_size, w, y, align);
            }
        }
        overlay::add_overlay(&mut doc, *page_id, ops, &[("SlabHFF", font_id)], &[])?;
        applied += 1;
    }

    doc.compress();
    doc.save(output)?;
    Ok(applied)
}

fn push_text(ops: &mut Vec<Operation>, txt: &str, size: f32, width: f32, y: f32, align: HFAlign) {
    // The template was validated above; a file name may still hold characters
    // Helvetica cannot draw.
    let text = overlay::encode_text_lossy(txt);
    let advance = overlay::text_width(&text, size, false);
    let x = match align {
        HFAlign::Left => 36.0_f32,
        HFAlign::Center => (width / 2.0) - (advance / 2.0),
        HFAlign::Right => width - 36.0 - advance,
    };
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new("Tf", vec!["SlabHFF".into(), size.into()]));
    ops.push(Operation::new("Td", vec![Object::Real(x), Object::Real(y)]));
    ops.push(Operation::new("Tj", vec![overlay::text_operand(text)]));
    ops.push(Operation::new("ET", vec![]));
}

fn render(template: &str, n: u32, total: u32, filename: &str, date: &str) -> String {
    template
        .replace("{n}", &n.to_string())
        .replace("{total}", &total.to_string())
        .replace("{filename}", filename)
        .replace("{date}", date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    fn sample_pdf(n: u32) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let mut kids = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let contents = doc.add_object(Stream::new(dictionary! {}, b"".to_vec()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Contents" => contents,
            });
            kids.push(Object::Reference(page_id));
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => n as i64,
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
    fn header_only_applied() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf(2)).unwrap();
        let n = apply(
            &input,
            &output,
            HFOpts {
                header: Some("Slab — {filename}".to_string()),
                header_align: HFAlign::Center,
                footer: None,
                footer_align: HFAlign::Center,
                font_size: 10.0,
                margin: 24.0,
                gray: 0.2,
                filename: "report.pdf".into(),
                date: "2026-05-15".into(),
                pages: vec![],
            },
        )
        .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn empty_inputs_errors() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf(1)).unwrap();
        let r = apply(
            &input,
            &output,
            HFOpts {
                header: None,
                header_align: HFAlign::Center,
                footer: None,
                footer_align: HFAlign::Center,
                font_size: 10.0,
                margin: 24.0,
                gray: 0.0,
                filename: "x".into(),
                date: "".into(),
                pages: vec![],
            },
        );
        assert!(r.is_err());
    }
}
