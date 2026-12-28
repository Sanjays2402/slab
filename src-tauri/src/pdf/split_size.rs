// Split a PDF into parts that each stay under a size limit, for email and
// upload forms.
//
// Parts are built in memory and measured exactly as they will be written, so a
// part can only exceed the limit when a single page is already bigger than it.

use crate::pdf::split::flatten_page_tree;
use crate::pdf::PdfError;
use lopdf::{Document, Object, ObjectId};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct SizeSplitReport {
    pub parts: Vec<PathBuf>,
    /// Pages that are over the limit on their own. Each got its own part.
    pub oversize_pages: Vec<u32>,
}

/// Split `input` into consecutive page ranges of at most `max_bytes` each,
/// written to `out_dir` as `<name>-part-01.pdf`, …
pub fn split_by_size(
    input: &Path,
    max_bytes: u64,
    out_dir: &Path,
) -> Result<SizeSplitReport, PdfError> {
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    if out_dir.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if max_bytes < 10_000 {
        return Err(PdfError::Other(
            "the size limit must be at least 10 KB".into(),
        ));
    }

    let mut doc = Document::load(input)?;
    flatten_page_tree(&mut doc)?;
    // Compress once here so every trial part is measured the way it is saved.
    doc.compress();
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    std::fs::create_dir_all(out_dir)?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "split".to_string());

    let mut report = SizeSplitReport {
        parts: Vec::new(),
        oversize_pages: Vec::new(),
    };
    let mut start = 0;
    let mut previous = 1;
    while start < pages.len() {
        let (count, bytes) = longest_part(&doc, &pages, start, previous, max_bytes)?;
        if bytes.len() as u64 > max_bytes {
            report.oversize_pages.push(start as u32 + 1);
        }
        let path = out_dir.join(format!("{stem}-part-{:02}.pdf", report.parts.len() + 1));
        std::fs::write(&path, bytes)?;
        report.parts.push(path);
        start += count;
        previous = count;
    }
    Ok(report)
}

/// The most pages from `start` that fit, with the bytes of that part. Always
/// takes at least one page. `guess` is the size of the previous part.
fn longest_part(
    doc: &Document,
    pages: &[ObjectId],
    start: usize,
    guess: usize,
    max_bytes: u64,
) -> Result<(usize, Vec<u8>), PdfError> {
    let available = pages.len() - start;
    let mut best: Option<(usize, Vec<u8>)> = None;
    // Smallest page count known not to fit.
    let mut too_many = available + 1;
    let mut count = guess.clamp(1, available);
    loop {
        let bytes = part_bytes(doc, pages, start, count)?;
        if bytes.len() as u64 <= max_bytes {
            best = Some((count, bytes));
        } else if count == 1 {
            return Ok((1, bytes));
        } else {
            too_many = count;
        }

        let fits = best.as_ref().map_or(0, |(n, _)| *n);
        if fits + 1 >= too_many {
            break;
        }
        // Grow while everything has fitted, otherwise narrow the gap.
        count = if too_many > available {
            (fits * 2).clamp(fits + 1, available)
        } else {
            fits + (too_many - fits) / 2
        };
    }
    best.ok_or_else(|| PdfError::Other("could not build a part".into()))
}

/// The document holding only `count` pages from `start`, as saved bytes.
fn part_bytes(
    doc: &Document,
    pages: &[ObjectId],
    start: usize,
    count: usize,
) -> Result<Vec<u8>, PdfError> {
    let mut part = doc.clone();
    if count < pages.len() {
        let keep = &pages[start..start + count];
        let root = part.catalog()?.get(b"Pages")?.as_reference()?;
        let kids: Vec<Object> = keep.iter().map(|id| Object::Reference(*id)).collect();
        let tree = part.get_object_mut(root)?.as_dict_mut()?;
        tree.set("Kids", kids);
        tree.set("Count", count as i64);
        // Links and bookmarks may still point at a dropped page. Emptying it
        // lets its content and images be pruned.
        for id in pages {
            if !keep.contains(id) {
                part.objects.insert(*id, Object::Null);
            }
        }
        // The tag tree spans the whole document and would keep dropped content.
        if let Ok(catalog) = part.catalog_mut() {
            catalog.remove(b"StructTreeRoot");
            catalog.remove(b"OpenAction");
        }
    }
    part.prune_objects();
    let mut bytes = Vec::new();
    part.save_to(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::split::page_count;
    use lopdf::{dictionary, Stream};

    /// Pages whose content streams do not compress, so sizes are predictable.
    fn make_heavy_pdf(path: &Path, sizes: &[usize]) {
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let mut kids = Vec::new();
        let mut seed: u32 = 12345;
        for &size in sizes {
            let noise: Vec<u8> = (0..size)
                .map(|_| {
                    seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                    b'!' + ((seed >> 16) % 90) as u8
                })
                .collect();
            let mut body = b"% ".to_vec();
            body.extend(noise);
            let content = doc.add_object(Stream::new(dictionary! {}, body));
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => tree,
                "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
                "Contents" => content,
            });
            kids.push(Object::Reference(page));
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            tree,
            Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", catalog);
        doc.save(path).unwrap();
    }

    #[test]
    fn every_part_is_under_the_limit_and_no_page_is_lost() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("big.pdf");
        make_heavy_pdf(&src, &[20_000; 9]);
        let report = split_by_size(&src, 60_000, &tmp.path().join("parts")).unwrap();
        assert!(report.oversize_pages.is_empty());
        assert!(report.parts.len() > 1);
        let mut total = 0;
        for part in &report.parts {
            assert!(std::fs::metadata(part).unwrap().len() <= 60_000);
            total += page_count(part).unwrap();
        }
        assert_eq!(total, 9);
    }

    #[test]
    fn a_page_over_the_limit_gets_its_own_part_and_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("big.pdf");
        make_heavy_pdf(&src, &[2_000, 80_000, 2_000]);
        let report = split_by_size(&src, 30_000, tmp.path()).unwrap();
        assert_eq!(report.oversize_pages, [2]);
        let counts: Vec<u32> = report
            .parts
            .iter()
            .map(|p| page_count(p).unwrap())
            .collect();
        assert_eq!(counts, [1, 1, 1]);
    }

    #[test]
    fn a_file_already_under_the_limit_stays_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("small.pdf");
        make_heavy_pdf(&src, &[1_000; 4]);
        let report = split_by_size(&src, 1_000_000, &tmp.path().join("parts")).unwrap();
        assert_eq!(report.parts.len(), 1);
        assert_eq!(page_count(&report.parts[0]).unwrap(), 4);
    }
}
