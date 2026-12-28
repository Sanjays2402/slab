// Invert page colors: a "dark mode" or negative copy of a PDF.
//
// The page is painted on white and then covered with a white rectangle in the
// Difference blend mode, which turns every color into its opposite. Because it
// works on the finished page, it covers text left in the default black,
// photos, scans and gradients alike, and text stays selectable.
//
// Annotations (links, highlights, form fields) are drawn by the viewer on top
// of the page, so they keep their own colors.

use crate::pdf::geometry::{page_resources, PageGeometry};
use crate::pdf::overlay::wrap_content;
use crate::pdf::PdfError;
use lopdf::{dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct InvertOpts {
    /// 1-based page numbers to invert. Empty = all pages.
    pub pages: Vec<u32>,
}

/// Write an inverted copy of `input`. Returns the number of pages inverted.
pub fn invert_colors(input: &Path, output: &Path, opts: InvertOpts) -> Result<u32, PdfError> {
    if output.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    let mut doc = Document::load(input)?;
    if doc.is_encrypted() {
        return Err(PdfError::Other(
            "this PDF is password-protected — unlock it with Encrypt first".into(),
        ));
    }
    let pages = doc.get_pages();
    let wanted: BTreeSet<u32> = opts.pages.iter().copied().collect();
    if let Some(n) = wanted.iter().find(|n| !pages.contains_key(n)) {
        return Err(PdfError::Other(format!(
            "there is no page {n}; the document has {}",
            pages.len()
        )));
    }

    let blend = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "BM" => "Difference",
        "ca" => 1,
        "CA" => 1,
        "SMask" => "None",
    });
    let mut touched = 0;
    for (number, page_id) in pages {
        if wanted.is_empty() || wanted.contains(&number) {
            invert_page(&mut doc, page_id, blend)?;
            touched += 1;
        }
    }

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.compress();
    doc.save(output)?;
    Ok(touched)
}

fn invert_page(doc: &mut Document, page_id: ObjectId, blend: ObjectId) -> Result<(), PdfError> {
    let [x0, y0, x1, y1] = PageGeometry::of(doc, page_id).media;
    let white = format!("1 g {x0} {y0} {} {} re f", x1 - x0, y1 - y0);

    let mut resources = page_resources(doc, page_id);
    let mut states = resources
        .get(b"ExtGState")
        .ok()
        .and_then(|o| o.as_dict().ok())
        .cloned()
        .unwrap_or_default();
    let mut name = String::from("SlabInvert");
    while states.has(name.as_bytes()) {
        name.push('_');
    }
    states.set(name.clone(), Object::Reference(blend));
    resources.set("ExtGState", Object::Dictionary(states));

    // A blank page has no background of its own, so paint one to invert.
    let lead = format!("q {white} Q\n");
    let tail = format!("q /{name} gs {white} Q\n");
    wrap_content(doc, page_id, &lead, tail.as_bytes())?;

    let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
    page.set("Resources", Object::Dictionary(resources));
    // Blend in RGB so CMYK documents invert the way they look.
    page.set(
        "Group",
        dictionary! { "Type" => "Group", "S" => "Transparency", "CS" => "DeviceRGB" },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;

    #[test]
    fn invert_round_trip_preserves_page_count() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("inv.pdf");
        make_n_page_pdf(&src, 4);
        let _ = invert_colors(&src, &dst, InvertOpts { pages: vec![] }).unwrap();
        assert_eq!(crate::pdf::split::page_count(&dst).unwrap(), 4);
    }

    #[test]
    fn invert_specific_pages_only() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("inv.pdf");
        make_n_page_pdf(&src, 3);
        // Specifying pages [2] should not error and should keep page count.
        let _ = invert_colors(&src, &dst, InvertOpts { pages: vec![2] }).unwrap();
        assert_eq!(crate::pdf::split::page_count(&dst).unwrap(), 3);
    }

    #[test]
    fn missing_input() {
        let tmp = tempfile::tempdir().unwrap();
        let bogus = tmp.path().join("nope.pdf");
        let dst = tmp.path().join("out.pdf");
        let err = invert_colors(&bogus, &dst, InvertOpts::default()).unwrap_err();
        assert!(matches!(err, PdfError::InputMissing(_)));
    }

    #[test]
    fn covers_text_that_never_sets_a_color() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let dst = tmp.path().join("inv.pdf");
        make_n_page_pdf(&src, 2);
        assert_eq!(
            invert_colors(&src, &dst, InvertOpts { pages: vec![2] }).unwrap(),
            1
        );
        let doc = Document::load(&dst).unwrap();
        let pages = doc.get_pages();
        let content = |n: u32| {
            String::from_utf8_lossy(&crate::pdf::geometry::page_content(&doc, pages[&n]))
                .into_owned()
        };
        assert!(!content(1).contains("SlabInvert"));
        assert!(content(2).contains("/SlabInvert gs"));
    }

    #[test]
    fn unknown_page_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        make_n_page_pdf(&src, 2);
        let dst = tmp.path().join("inv.pdf");
        assert!(invert_colors(&src, &dst, InvertOpts { pages: vec![3] }).is_err());
        assert!(!dst.exists());
    }
}
