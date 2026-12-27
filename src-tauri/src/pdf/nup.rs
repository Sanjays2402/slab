// N-up — composite N source pages onto each output sheet, scaled to fit.
// Supports 2-up, 4-up, 6-up, 9-up. Great for printing condensed handouts.
//
// Approach: convert each source page into a Form XObject (a reusable
// graphics container — essentially a tiny PDF inside a PDF), then build
// a new page that places those XObjects via "cm" transformation matrices
// at scaled, gridded positions.
//
// We only support 2/4/6/9 to keep the grid math sane. The output sheet takes
// the displayed size of the first source page.

use crate::pdf::geometry::{page_content, page_resources, PageGeometry};
use crate::pdf::PdfError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct NupOpts {
    /// 2, 4, 6, or 9.
    pub n: u32,
    /// Gap between slots, in points. Defaults to 6.
    pub gap: f32,
    /// Outer margin around the sheet, in points. Defaults to 18.
    pub margin: f32,
}

/// Build an N-up output PDF. Returns the number of output pages produced.
pub fn nup(input: &Path, output: &Path, opts: NupOpts) -> Result<u32, PdfError> {
    if !matches!(opts.n, 2 | 4 | 6 | 9) {
        return Err(PdfError::Other("N must be 2, 4, 6, or 9.".into()));
    }
    let (cols, rows) = match opts.n {
        2 => (2u32, 1u32),
        4 => (2, 2),
        6 => (3, 2),
        9 => (3, 3),
        _ => unreachable!(),
    };

    let mut src = Document::load(input)?;
    let src_pages: Vec<lopdf::ObjectId> = src.get_pages().into_values().collect();
    if src_pages.is_empty() {
        return Err(PdfError::Other("Source PDF has no pages.".into()));
    }

    // The sheet takes the first page's displayed size.
    let (sheet_w, sheet_h) = PageGeometry::of(&src, src_pages[0]).size();

    // Convert each source page into an XObject form.
    let xobjects: Vec<(lopdf::ObjectId, (f32, f32))> = src_pages
        .iter()
        .map(|&pid| {
            let size = PageGeometry::of(&src, pid).size();
            (page_to_xobject(&mut src, pid), size)
        })
        .collect();

    // Compose new output document, replacing the page tree with new sheets.
    let inner_w = sheet_w - 2.0 * opts.margin;
    let inner_h = sheet_h - 2.0 * opts.margin;
    let slot_w = (inner_w - opts.gap * (cols as f32 - 1.0)) / cols as f32;
    let slot_h = (inner_h - opts.gap * (rows as f32 - 1.0)) / rows as f32;

    // Collect old catalog so we can replace the Pages tree.
    let catalog_id = src.trailer.get(b"Root")?.as_reference()?;
    let pages_root_id = src
        .get_object(catalog_id)?
        .as_dict()?
        .get(b"Pages")?
        .as_reference()?;

    // Build new sheets.
    let mut new_pages: Vec<lopdf::ObjectId> = Vec::new();
    let chunks: Vec<&[(lopdf::ObjectId, (f32, f32))]> = xobjects.chunks(opts.n as usize).collect();
    for chunk in chunks {
        let mut ops: Vec<Operation> = Vec::new();
        // Resources dict tracks every XObject placed.
        let mut xres = lopdf::Dictionary::new();
        for (i, (xid, (xw, xh))) in chunk.iter().enumerate() {
            let col = (i as u32) % cols;
            let row = (i as u32) / cols;
            // Row 0 at top, like print order.
            let x = opts.margin + (col as f32) * (slot_w + opts.gap);
            let y = sheet_h - opts.margin - ((row + 1) as f32) * slot_h - (row as f32) * opts.gap;

            let scale = (slot_w / xw).min(slot_h / xh);
            let dw = xw * scale;
            let dh = xh * scale;
            let dx = x + (slot_w - dw) / 2.0;
            let dy = y + (slot_h - dh) / 2.0;

            let name = format!("X{i}");
            xres.set(name.clone(), Object::Reference(*xid));

            ops.push(Operation::new("q", vec![]));
            ops.push(Operation::new(
                "cm",
                vec![
                    Object::Real(scale),
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(scale),
                    Object::Real(dx),
                    Object::Real(dy),
                ],
            ));
            ops.push(Operation::new("Do", vec![name.into()]));
            ops.push(Operation::new("Q", vec![]));
        }
        let content = Content { operations: ops };
        let body = content
            .encode()
            .map_err(|e| PdfError::Other(format!("Failed to encode n-up stream: {e}")))?;
        let stream_id = src.add_object(Stream::new(dictionary! {}, body));

        let new_page = src.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_root_id,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(sheet_w), Object::Real(sheet_h)],
            "Contents" => Object::Reference(stream_id),
            "Resources" => dictionary! {
                "XObject" => Object::Dictionary(xres),
            },
        });
        new_pages.push(new_page);
    }

    // Replace the old page list with the new one.
    let new_count = new_pages.len() as i64;
    if let Object::Dictionary(d) = src.get_object_mut(pages_root_id)? {
        let kids: Vec<Object> = new_pages.iter().map(|id| Object::Reference(*id)).collect();
        d.set("Kids", Object::Array(kids));
        d.set("Count", new_count);
    }

    // The original page objects are no longer drawn or listed.
    src.prune_objects();
    src.compress();
    src.save(output)?;
    Ok(new_count as u32)
}

/// Turn a page into a Form XObject so it can be placed via `Do`.
///
/// The form's matrix maps the page's user space to its displayed orientation
/// with the origin at the bottom-left, so callers can ignore crop and rotation.
pub(crate) fn page_to_xobject(doc: &mut Document, page_id: lopdf::ObjectId) -> lopdf::ObjectId {
    let geometry = PageGeometry::of(doc, page_id);
    let numbers = |v: &[f32]| v.iter().map(|n| Object::Real(*n)).collect::<Vec<_>>();
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "FormType" => 1,
        "BBox" => numbers(&geometry.view),
        "Matrix" => numbers(&geometry.from_user()),
        "Resources" => page_resources(doc, page_id),
    };
    let mut stream = Stream::new(dict, page_content(doc, page_id));
    let _ = stream.compress();
    doc.add_object(stream)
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
    fn two_up_halves_pages() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf(4)).unwrap();
        let n = nup(
            &input,
            &output,
            NupOpts {
                n: 2,
                gap: 6.0,
                margin: 18.0,
            },
        )
        .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn four_up_quarters_pages() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf(8)).unwrap();
        let n = nup(
            &input,
            &output,
            NupOpts {
                n: 4,
                gap: 6.0,
                margin: 18.0,
            },
        )
        .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn handles_inherited_media_box_and_rotation() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("out.pdf");
        std::fs::write(&src, sample_pdf(2)).unwrap();
        // Move the page size up to the tree and turn the first page sideways.
        let mut doc = Document::load(&src).unwrap();
        let pages: Vec<_> = doc.get_pages().into_values().collect();
        let media = doc
            .get_dictionary(pages[0])
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .clone();
        let parent = doc
            .get_dictionary(pages[0])
            .unwrap()
            .get(b"Parent")
            .unwrap()
            .as_reference()
            .unwrap();
        for id in &pages {
            doc.get_object_mut(*id)
                .unwrap()
                .as_dict_mut()
                .unwrap()
                .remove(b"MediaBox");
        }
        doc.get_object_mut(parent)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("MediaBox", media);
        doc.get_object_mut(pages[0])
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Rotate", 90);
        doc.save(&src).unwrap();
        let (w, h) = PageGeometry::of(&doc, pages[0]).size();

        assert_eq!(
            nup(
                &src,
                &dst,
                NupOpts {
                    n: 2,
                    gap: 8.0,
                    margin: 18.0
                }
            )
            .unwrap(),
            1
        );
        let out = Document::load(&dst).unwrap();
        let sheet = out.get_pages()[&1];
        assert_eq!(PageGeometry::of(&out, sheet).size(), (w, h));
    }

    #[test]
    fn invalid_n_errors() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("in.pdf");
        let output = dir.path().join("out.pdf");
        std::fs::write(&input, sample_pdf(2)).unwrap();
        let r = nup(
            &input,
            &output,
            NupOpts {
                n: 3,
                gap: 6.0,
                margin: 18.0,
            },
        );
        assert!(r.is_err());
    }
}
