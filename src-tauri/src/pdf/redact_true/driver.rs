//! Public end-to-end driver for true (destructive) redaction.
//!
//! Orchestrates the pipeline:
//!   1. Load PDF and give every page its own inherited attributes.
//!   2. For each page: convert rectangles to user-space points.
//!   3. Excise the glyphs and image pixels underneath (text_stream).
//!   4. Scrub annotations whose /Rect intersects (annotations).
//!   5. Sanitize document-level metadata and purge unlinked objects.
//!   6. Paint visible black bars (visual cover).
//!   7. Save to output path with a full xref rewrite (no incremental history).

use crate::pdf::geometry::PageGeometry;
use crate::pdf::redact::{paint_bars, RedactOpts};
use crate::pdf::redact_true::annotations::scrub_annotations_on_page;
use crate::pdf::redact_true::sanitize::{sanitize_document, SanitizeReport};
use crate::pdf::redact_true::text_stream::{drop_unused_xobjects, excise_page};
use crate::pdf::split::flatten_page_tree;
use crate::pdf::PdfError;
use lopdf::{Document, Object};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrueRedactReport {
    pub rects_painted: u32,
    pub text_runs_excised: u32,
    pub annotations_removed: u32,
    /// Images blanked under a rectangle, or removed if they could not be edited.
    #[serde(default)]
    pub images_redacted: u32,
    pub sanitize: SanitizeFlatReport,
}

/// Flat, JSON-serializable mirror of `SanitizeReport` (frontend-friendly).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SanitizeFlatReport {
    pub info_fields_cleared: u32,
    pub xmp_metadata_removed: bool,
    pub embedded_files_removed: u32,
    pub javascript_removed: u32,
    pub structure_tree_removed: bool,
}

impl From<SanitizeReport> for SanitizeFlatReport {
    fn from(r: SanitizeReport) -> Self {
        Self {
            info_fields_cleared: r.info_fields_cleared,
            xmp_metadata_removed: r.xmp_metadata_removed,
            embedded_files_removed: r.embedded_files_removed,
            javascript_removed: r.javascript_removed,
            structure_tree_removed: r.structure_tree_removed,
        }
    }
}

/// Run the full true-redaction pipeline.
///
/// `input` is the source PDF, `output` is where the redacted copy is written.
/// `opts.rects` defines the regions as percentages of the page as displayed
/// and `opts.gray` is the bar shade (0=black).
pub fn redact_true(
    input: &Path,
    output: &Path,
    opts: RedactOpts,
) -> Result<TrueRedactReport, PdfError> {
    if opts.rects.is_empty() {
        return Err(PdfError::Other("No redaction rectangles supplied.".into()));
    }

    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();
    let mut regions: BTreeMap<u32, Vec<[f32; 4]>> = BTreeMap::new();
    for r in &opts.rects {
        // A rectangle aimed at a page that does not exist is a mistake the
        // user must hear about: saving anyway would look like success.
        let Some(&page_id) = pages.get(&r.page) else {
            return Err(PdfError::Other(format!(
                "page {} out of range (1..={})",
                r.page,
                pages.len()
            )));
        };
        regions
            .entry(r.page)
            .or_default()
            .push(PageGeometry::of(&doc, page_id).percent_rect(
                r.left_pct,
                r.bottom_pct,
                r.right_pct,
                r.top_pct,
            ));
    }

    let report = redact_regions(&mut doc, &regions, opts.gray)?;
    save(doc, output)?;
    Ok(report)
}

/// Destroy everything under `regions` (page number to user-space rectangles),
/// scrub document metadata and paint the bars. The caller saves `doc`.
pub fn redact_regions(
    doc: &mut Document,
    regions: &BTreeMap<u32, Vec<[f32; 4]>>,
    gray: f32,
) -> Result<TrueRedactReport, PdfError> {
    // Shared page-tree nodes would keep old resource lists alive.
    flatten_page_tree(doc)?;
    strip_tree_attributes(doc);

    let pages = doc.get_pages();
    let mut report = TrueRedactReport::default();
    for (page_num, rects) in regions {
        let Some(&page_id) = pages.get(page_num) else {
            continue;
        };
        let excised = excise_page(doc, page_id, rects)?;
        report.text_runs_excised += excised.text_runs;
        report.images_redacted += excised.images;
        report.annotations_removed += scrub_annotations_on_page(doc, page_id, rects)?;
    }
    drop_unused_xobjects(doc);

    // Page thumbnails are pictures of the unredacted page.
    for page_id in pages.values() {
        if let Ok(page) = doc.get_object_mut(*page_id).and_then(Object::as_dict_mut) {
            page.remove(b"Thumb");
        }
    }

    // Metadata scrub; this also purges everything unlinked above.
    report.sanitize = sanitize_document(doc)?.into();

    for (page_num, rects) in regions {
        if let Some(&page_id) = pages.get(page_num) {
            report.rects_painted += paint_bars(doc, page_id, rects, gray)?;
        }
    }
    Ok(report)
}

/// Flattened pages carry their own attributes, so the root's copies go.
fn strip_tree_attributes(doc: &mut Document) {
    let Ok(root) = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
    else {
        return;
    };
    if let Ok(root) = doc.get_object_mut(root).and_then(Object::as_dict_mut) {
        for key in [&b"MediaBox"[..], b"CropBox", b"Resources", b"Rotate"] {
            root.remove(key);
        }
    }
}

fn save(mut doc: Document, output: &Path) -> Result<(), PdfError> {
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.compress();
    doc.save(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::redact::{RedactOpts, RedactRect};
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Object, Stream, StringFormat};

    fn write_tmp_pdf_with_text(text: &str, tx: f32, ty: f32) -> tempfile::TempPath {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new(
                    "Tf",
                    vec![Object::Name(b"F1".to_vec()), Object::Integer(12)],
                ),
                Operation::new("Td", vec![Object::Real(tx), Object::Real(ty)]),
                Operation::new(
                    "Tj",
                    vec![Object::String(
                        text.as_bytes().to_vec(),
                        StringFormat::Literal,
                    )],
                ),
                Operation::new("ET", vec![]),
            ],
        };
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => stream_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page_id)],
                "Count" => 1,
            }),
        );
        let info = doc.add_object(dictionary! {
            "Title" => Object::string_literal("LEAKY-TITLE"),
            "Author" => Object::string_literal("Alice"),
        });
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        doc.trailer.set("Info", info);

        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.into_temp_path();
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        std::fs::write(&path, buf).unwrap();
        path
    }

    #[test]
    fn redact_true_excises_text_and_paints_bar() {
        let input = write_tmp_pdf_with_text("SECRET-DATA", 100.0, 700.0);
        let out_dir = tempfile::tempdir().unwrap();
        let output = out_dir.path().join("out.pdf");

        let report = redact_true(
            input.as_ref(),
            &output,
            RedactOpts {
                rects: vec![RedactRect {
                    page: 1,
                    // 100/595 ≈ 16.8% — 200/595 ≈ 33.6%; 700/842 ≈ 83.1% — 720/842 ≈ 85.5%
                    left_pct: 15.0,
                    bottom_pct: 82.0,
                    right_pct: 34.0,
                    top_pct: 86.0,
                }],
                gray: 0.0,
            },
        )
        .unwrap();

        assert_eq!(report.rects_painted, 1, "visible bar painted");
        assert!(report.text_runs_excised >= 1, "text excised");
        assert!(report.sanitize.info_fields_cleared >= 1, "info scrubbed");

        // Output must not contain the original literal bytes anywhere.
        let bytes = std::fs::read(&output).unwrap();
        assert!(
            !bytes.windows(11).any(|w| w == b"SECRET-DATA"),
            "redacted text bytes still present in output PDF"
        );
        assert!(
            !bytes.windows(11).any(|w| w == b"LEAKY-TITLE"),
            "info dict title still present in output PDF"
        );
    }

    #[test]
    fn redact_true_empty_rects_errors() {
        let input = write_tmp_pdf_with_text("HI", 0.0, 0.0);
        let out_dir = tempfile::tempdir().unwrap();
        let output = out_dir.path().join("out.pdf");
        let r = redact_true(
            input.as_ref(),
            &output,
            RedactOpts {
                rects: vec![],
                gray: 0.0,
            },
        );
        assert!(r.is_err());
    }

    #[test]
    fn redact_true_leaves_outside_text_intact() {
        let input = write_tmp_pdf_with_text("KEEP-ME-VISIBLE", 50.0, 50.0);
        let out_dir = tempfile::tempdir().unwrap();
        let output = out_dir.path().join("out.pdf");

        let report = redact_true(
            input.as_ref(),
            &output,
            RedactOpts {
                rects: vec![RedactRect {
                    page: 1,
                    left_pct: 80.0,
                    bottom_pct: 80.0,
                    right_pct: 95.0,
                    top_pct: 95.0,
                }],
                gray: 0.0,
            },
        )
        .unwrap();
        assert_eq!(report.text_runs_excised, 0);

        // Note: Info dict scrub happens regardless of region, so we just check
        // the page text isn't lost.
        let bytes = std::fs::read(&output).unwrap();
        assert!(bytes.windows(15).any(|w| w == b"KEEP-ME-VISIBLE"));
    }
}
