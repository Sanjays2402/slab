// Interleave two PDFs page by page.
//
// The usual source is a one-sided scanner: the front sides are scanned as one
// file, the stack is flipped, and the back sides are scanned as a second file,
// last sheet first.

use crate::pdf::merge::merge_pdfs;
use crate::pdf::split::{extract_pages_to, page_count};
use crate::pdf::PdfError;
use std::path::Path;

/// Write `front` and `back` to `output` as front 1, back 1, front 2, back 2, …
///
/// `reverse_back` reads the back file from its last page to its first. When one
/// file is longer, its remaining pages follow at the end. Returns the number of
/// pages written.
pub fn interleave(
    front: &Path,
    back: &Path,
    output: &Path,
    reverse_back: bool,
) -> Result<u32, PdfError> {
    if output.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    for input in [front, back] {
        if !input.exists() {
            return Err(PdfError::InputMissing(input.display().to_string()));
        }
    }
    let fronts = page_count(front)?;
    let backs = page_count(back)?;

    // Join the two files, then pick the pages out in alternating order.
    let work = tempfile::tempdir()?;
    let joined = work.path().join("joined.pdf");
    merge_pdfs(&[front, back], joined.as_path())?;
    let order = page_order(fronts, backs, reverse_back);
    extract_pages_to(&joined, &order, output)?;
    Ok(order.len() as u32)
}

/// Page numbers within the joined file (all fronts, then all backs).
fn page_order(fronts: u32, backs: u32, reverse_back: bool) -> Vec<u32> {
    let mut order = Vec::with_capacity((fronts + backs) as usize);
    for i in 0..fronts.max(backs) {
        if i < fronts {
            order.push(i + 1);
        }
        if i < backs {
            let back = if reverse_back { backs - i } else { i + 1 };
            order.push(fronts + back);
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;

    #[test]
    fn alternates_fronts_and_backs() {
        assert_eq!(page_order(3, 3, false), [1, 4, 2, 5, 3, 6]);
        assert_eq!(page_order(3, 3, true), [1, 6, 2, 5, 3, 4]);
    }

    #[test]
    fn leftover_pages_follow() {
        assert_eq!(page_order(3, 1, false), [1, 4, 2, 3]);
        assert_eq!(page_order(1, 3, true), [1, 4, 3, 2]);
    }

    #[test]
    fn writes_every_page_in_order() {
        let tmp = tempfile::tempdir().unwrap();
        let front = tmp.path().join("front.pdf");
        let back = tmp.path().join("back.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&front, 3);
        make_n_page_pdf(&back, 2);

        assert_eq!(interleave(&front, &back, &out, true).unwrap(), 5);
        let doc = lopdf::Document::load(&out).unwrap();
        let labels: Vec<String> = doc
            .get_pages()
            .keys()
            .map(|&n| doc.extract_text(&[n]).unwrap().trim().to_string())
            .collect();
        assert_eq!(
            labels,
            [
                "Slab page 1",
                "Slab page 2",
                "Slab page 2",
                "Slab page 1",
                "Slab page 3"
            ]
        );
    }

    #[test]
    fn missing_input_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let front = tmp.path().join("front.pdf");
        make_n_page_pdf(&front, 1);
        let gone = tmp.path().join("gone.pdf");
        let out = tmp.path().join("out.pdf");
        assert!(matches!(
            interleave(&front, &gone, &out, false),
            Err(PdfError::InputMissing(_))
        ));
    }
}
