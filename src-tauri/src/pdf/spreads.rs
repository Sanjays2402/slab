// Split double-page spreads into single pages.
//
// Scanning an open book gives one wide page per spread. Each wide page becomes
// two pages that show its left and right half. Both draw the same content
// through a different page box, so nothing is re-encoded and text stays text.
// Links, notes and form fields go to the half they sit on.

use crate::pdf::geometry::{rect, resolve, transform_rect, PageGeometry};
use crate::pdf::split::flatten_page_tree;
use crate::pdf::PdfError;
use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SpreadOpts {
    /// Leave page 1 whole: a cover is usually scanned on its own.
    pub keep_first: bool,
    /// Put the right half first, for books read right to left.
    pub right_first: bool,
    /// Cut every page, not only those wider than they are tall.
    pub all_pages: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SpreadReport {
    pub pages_in: u32,
    pub pages_out: u32,
    pub split: u32,
}

/// Write `input` to `output` with its spreads cut into single pages.
pub fn split_spreads(
    input: &Path,
    output: &Path,
    opts: SpreadOpts,
) -> Result<SpreadReport, PdfError> {
    if output.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    let mut doc = Document::load(input)?;
    flatten_page_tree(&mut doc)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();

    let mut kids: Vec<Object> = Vec::with_capacity(pages.len() * 2);
    let mut split = 0u32;
    for (index, &page_id) in pages.iter().enumerate() {
        kids.push(Object::Reference(page_id));
        let geometry = PageGeometry::of(&doc, page_id);
        let (w, h) = geometry.size();
        if (index == 0 && opts.keep_first) || !(opts.all_pages || w > h) {
            continue;
        }
        let left = transform_rect(geometry.to_user(), [0.0, 0.0, w / 2.0, h]);
        let right = transform_rect(geometry.to_user(), [w / 2.0, 0.0, w, h]);
        let (on_left, on_right) = share_annotations(&doc, page_id, geometry, w / 2.0);

        // The original page keeps its id as the half that is read first, so
        // bookmarks and links into the document still land on it.
        let mut second = doc.get_dictionary(page_id)?.clone();
        for key in [&b"StructParents"[..], b"B", b"AA", b"Tabs"] {
            second.remove(key);
        }
        let second_id = doc.add_object(Object::Dictionary(second));
        let (first_half, second_half) = if opts.right_first {
            ((right, on_right), (left, on_left))
        } else {
            ((left, on_left), (right, on_right))
        };
        show_half(&mut doc, page_id, first_half.0, first_half.1)?;
        show_half(&mut doc, second_id, second_half.0, second_half.1)?;
        kids.push(Object::Reference(second_id));
        split += 1;
    }
    if split == 0 {
        return Err(PdfError::Other(
            "No double-page spreads found: every page is taller than it is wide.".into(),
        ));
    }

    let pages_out = kids.len() as u32;
    let root = doc.catalog()?.get(b"Pages")?.as_reference()?;
    let tree = doc.get_object_mut(root)?.as_dict_mut()?;
    tree.set("Kids", kids);
    tree.set("Count", pages_out as i64);
    // Labels are stored by page position, which has just changed.
    doc.catalog_mut()?.remove(b"PageLabels");

    doc.compress();
    doc.save(output)?;
    Ok(SpreadReport {
        pages_in: pages.len() as u32,
        pages_out,
        split,
    })
}

/// Sort a page's annotations by which side of `middle` their centre is on.
fn share_annotations(
    doc: &Document,
    page_id: ObjectId,
    geometry: PageGeometry,
    middle: f32,
) -> (Vec<Object>, Vec<Object>) {
    let list = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|page| page.get(b"Annots").ok())
        .and_then(|o| resolve(doc, o).as_array().ok())
        .cloned()
        .unwrap_or_default();
    list.into_iter().partition(|entry| {
        resolve(doc, entry)
            .as_dict()
            .ok()
            .and_then(|annot| annot.get(b"Rect").ok())
            .and_then(|r| rect(doc, r))
            .map(|r| transform_rect(geometry.from_user(), r))
            .is_none_or(|r| (r[0] + r[2]) / 2.0 < middle)
    })
}

/// Point a page at one half of its content, with that half's annotations.
fn show_half(
    doc: &mut Document,
    page_id: ObjectId,
    view: [f32; 4],
    annots: Vec<Object>,
) -> Result<(), PdfError> {
    for entry in &annots {
        if let Object::Reference(id) = entry {
            if let Ok(Object::Dictionary(annot)) = doc.get_object_mut(*id) {
                annot.set("P", Object::Reference(page_id));
            }
        }
    }
    let page: &mut Dictionary = doc.get_object_mut(page_id)?.as_dict_mut()?;
    let boxed = Object::Array(view.iter().map(|v| Object::Real(*v)).collect());
    page.set("MediaBox", boxed.clone());
    page.set("CropBox", boxed);
    for key in [&b"BleedBox"[..], b"TrimBox", b"ArtBox", b"Thumb"] {
        page.remove(key);
    }
    if annots.is_empty() {
        page.remove(b"Annots");
    } else {
        page.set("Annots", Object::Array(annots));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    /// One page per (width, height, rotate), each with a link near both edges.
    fn book(pages: &[(i64, i64, i64)]) -> Document {
        let mut doc = Document::with_version("1.7");
        let root = doc.new_object_id();
        let mut kids = Vec::new();
        for &(w, h, rotate) in pages {
            let page = doc.new_object_id();
            let contents = doc.add_object(Stream::new(dictionary! {}, b"q Q".to_vec()));
            let mut link = |x: i64, y: i64| {
                doc.add_object(dictionary! {
                    "Type" => "Annot", "Subtype" => "Link", "P" => page,
                    "Rect" => vec![x.into(), y.into(), (x + 10).into(), (y + 10).into()],
                })
            };
            let annots = vec![link(5, 5).into(), link(w - 15, h - 15).into()];
            doc.objects.insert(
                page,
                Object::Dictionary(dictionary! {
                    "Type" => "Page", "Parent" => root, "Contents" => contents,
                    "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
                    "Rotate" => rotate, "Annots" => annots,
                }),
            );
            kids.push(page.into());
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            root,
            Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        doc.trailer.set("Root", catalog);
        doc
    }

    fn run(
        pages: &[(i64, i64, i64)],
        opts: SpreadOpts,
    ) -> Result<(SpreadReport, Document), PdfError> {
        let dir = tempfile::tempdir().unwrap();
        let (input, output) = (dir.path().join("in.pdf"), dir.path().join("out.pdf"));
        book(pages).save(&input).unwrap();
        let report = split_spreads(&input, &output, opts)?;
        Ok((report, Document::load(&output).unwrap()))
    }

    fn views(doc: &Document) -> Vec<[f32; 4]> {
        doc.get_pages()
            .values()
            .map(|&id| PageGeometry::of(doc, id).view)
            .collect()
    }

    #[test]
    fn wide_pages_become_two_and_tall_pages_stay() {
        let (report, doc) = run(&[(300, 400, 0), (600, 400, 0)], SpreadOpts::default()).unwrap();
        assert_eq!((report.pages_in, report.pages_out, report.split), (2, 3, 1));
        assert_eq!(
            views(&doc),
            [
                [0.0, 0.0, 300.0, 400.0],
                [0.0, 0.0, 300.0, 400.0],
                [300.0, 0.0, 600.0, 400.0]
            ]
        );
    }

    #[test]
    fn right_to_left_books_put_the_right_half_first() {
        let opts = SpreadOpts {
            right_first: true,
            ..Default::default()
        };
        let (_, doc) = run(&[(600, 400, 0)], opts).unwrap();
        assert_eq!(
            views(&doc),
            [[300.0, 0.0, 600.0, 400.0], [0.0, 0.0, 300.0, 400.0]]
        );
    }

    #[test]
    fn a_turned_page_is_cut_as_it_is_seen() {
        // Stored upright, shown on its side: the displayed left half is the
        // bottom of the stored page when it is turned clockwise.
        let (_, doc) = run(&[(400, 600, 90)], SpreadOpts::default()).unwrap();
        assert_eq!(
            views(&doc),
            [[0.0, 0.0, 400.0, 300.0], [0.0, 300.0, 400.0, 600.0]]
        );
        for &id in doc.get_pages().values() {
            assert_eq!(PageGeometry::of(&doc, id).size(), (300.0, 400.0));
        }
    }

    #[test]
    fn the_cover_can_stay_whole() {
        let opts = SpreadOpts {
            keep_first: true,
            ..Default::default()
        };
        let (report, _) = run(&[(600, 400, 0), (600, 400, 0)], opts).unwrap();
        assert_eq!((report.pages_out, report.split), (3, 1));
    }

    #[test]
    fn links_follow_the_half_they_sit_on() {
        let (_, doc) = run(&[(600, 400, 0)], SpreadOpts::default()).unwrap();
        for (&id, expected_x) in doc.get_pages().values().zip([5.0, 585.0]) {
            let annots = doc
                .get_dictionary(id)
                .unwrap()
                .get(b"Annots")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            assert_eq!(annots.len(), 1);
            let annot = resolve(&doc, &annots[0]).as_dict().unwrap();
            assert_eq!(
                rect(&doc, annot.get(b"Rect").unwrap()).unwrap()[0],
                expected_x
            );
            assert_eq!(annot.get(b"P").unwrap().as_reference().unwrap(), id);
        }
    }

    #[test]
    fn a_document_without_spreads_is_refused_unless_all_pages_are_asked_for() {
        assert!(run(&[(300, 400, 0)], SpreadOpts::default()).is_err());
        let opts = SpreadOpts {
            all_pages: true,
            ..Default::default()
        };
        assert_eq!(run(&[(300, 400, 0)], opts).unwrap().0.pages_out, 2);
    }
}
