// Resize pages to a standard paper size.
//
// Each page's visible area is scaled to fit the chosen sheet and centred, so
// nothing is cut off or stretched. Text stays text: only a transform is added
// around the page content, and annotations (links, highlights, form fields) are
// moved with it.

use crate::pdf::geometry::{multiply, number, resolve, Matrix, PageGeometry};
use crate::pdf::overlay::wrap_content;
use crate::pdf::split::flatten_page_tree;
use crate::pdf::PdfError;
use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    A3,
    A4,
    A5,
    Letter,
    Legal,
}

impl Paper {
    /// Portrait width and height in points.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::A3 => (841.89, 1190.55),
            Paper::A4 => (595.28, 841.89),
            Paper::A5 => (419.53, 595.28),
            Paper::Letter => (612.0, 792.0),
            Paper::Legal => (612.0, 1008.0),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "a3" => Some(Paper::A3),
            "a4" => Some(Paper::A4),
            "a5" => Some(Paper::A5),
            "letter" => Some(Paper::Letter),
            "legal" => Some(Paper::Legal),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Landscape sheets for landscape pages, portrait for the rest.
    #[default]
    Auto,
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ResizeOpts {
    pub paper: Paper,
    #[serde(default)]
    pub orientation: Orientation,
    /// Blank space kept on every side, in points.
    #[serde(default)]
    pub margin: f32,
}

/// Write `input` to `output` with every page on the chosen paper. Returns the
/// number of pages.
pub fn resize_pages(input: &Path, output: &Path, opts: ResizeOpts) -> Result<u32, PdfError> {
    if output.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    let (short, long) = opts.paper.size();
    if !opts.margin.is_finite() || opts.margin < 0.0 || opts.margin * 2.0 >= short {
        return Err(PdfError::Other(format!(
            "margin must be between 0 and {:.0} points for this paper",
            (short / 2.0).floor() - 1.0
        )));
    }

    let mut doc = Document::load(input)?;
    // Inherited boxes and rotation move onto each page before they are changed.
    flatten_page_tree(&mut doc)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut moved: BTreeSet<ObjectId> = BTreeSet::new();

    for &page_id in &pages {
        let old = PageGeometry::of(&doc, page_id);
        let (w, h) = old.size();
        let landscape = match opts.orientation {
            Orientation::Auto => w > h,
            Orientation::Portrait => false,
            Orientation::Landscape => true,
        };
        let (sheet_w, sheet_h) = if landscape {
            (long, short)
        } else {
            (short, long)
        };
        let scale = ((sheet_w - 2.0 * opts.margin) / w).min((sheet_h - 2.0 * opts.margin) / h);
        let fit: Matrix = [
            scale,
            0.0,
            0.0,
            scale,
            (sheet_w - w * scale) / 2.0,
            (sheet_h - h * scale) / 2.0,
        ];

        // The page keeps its /Rotate, so the box is stored unrotated.
        let (box_w, box_h) = if old.rotate == 90 || old.rotate == 270 {
            (sheet_h, sheet_w)
        } else {
            (sheet_w, sheet_h)
        };
        let sheet = [0.0, 0.0, box_w, box_h];
        let new = PageGeometry {
            media: sheet,
            view: sheet,
            rotate: old.rotate,
        };
        let m = multiply(multiply(old.from_user(), fit), new.to_user());

        // Clip to what was visible, so content outside an old crop box does
        // not reappear in the new margins.
        let [x0, y0, x1, y1] = old.view;
        let lead = format!(
            "q\n{} {} {} {} {} {} cm\n{} {} {} {} re W n\n",
            m[0],
            m[1],
            m[2],
            m[3],
            m[4],
            m[5],
            x0,
            y0,
            x1 - x0,
            y1 - y0
        );
        wrap_content(&mut doc, page_id, &lead, b"Q\n")?;
        move_annotations(&mut doc, page_id, m, &mut moved)?;

        let media: Vec<Object> = sheet.iter().map(|v| Object::Real(*v)).collect();
        let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
        page.set("MediaBox", Object::Array(media.clone()));
        page.set("CropBox", Object::Array(media));
        for key in [b"BleedBox".as_slice(), b"TrimBox", b"ArtBox"] {
            page.remove(key);
        }
    }

    doc.prune_objects();
    doc.compress();
    doc.save(output)?;
    Ok(pages.len() as u32)
}

/// Apply `m` to the coordinates of every annotation on the page.
fn move_annotations(
    doc: &mut Document,
    page_id: ObjectId,
    m: Matrix,
    moved: &mut BTreeSet<ObjectId>,
) -> Result<(), PdfError> {
    let annots = match doc.get_dictionary(page_id)?.get(b"Annots") {
        Ok(object) => match resolve(doc, object).as_array() {
            Ok(list) => list.clone(),
            Err(_) => return Ok(()),
        },
        Err(_) => return Ok(()),
    };

    let mut out = Vec::with_capacity(annots.len());
    for entry in annots {
        match entry {
            // One annotation object may be listed by several pages.
            Object::Reference(id) => {
                if moved.insert(id) {
                    if let Ok(Object::Dictionary(dict)) = doc.get_object(id) {
                        let updates = moved_coordinates(doc, dict, m);
                        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(id) {
                            for (key, value) in updates {
                                dict.set(key, value);
                            }
                        }
                    }
                }
                out.push(Object::Reference(id));
            }
            Object::Dictionary(mut dict) => {
                for (key, value) in moved_coordinates(doc, &dict, m) {
                    dict.set(key, value);
                }
                out.push(Object::Dictionary(dict));
            }
            other => out.push(other),
        }
    }
    doc.get_object_mut(page_id)?
        .as_dict_mut()?
        .set("Annots", Object::Array(out));
    Ok(())
}

/// The new values for the coordinate entries of one annotation. Resize only
/// scales and shifts, so every x,y pair maps independently.
fn moved_coordinates(
    doc: &Document,
    dict: &lopdf::Dictionary,
    m: Matrix,
) -> Vec<(&'static str, Object)> {
    let points = |object: &Object| -> Option<Object> {
        let list = resolve(doc, object).as_array().ok()?;
        let mut out = Vec::with_capacity(list.len());
        for pair in list.chunks(2) {
            let x = number(resolve(doc, pair.first()?))?;
            let y = number(resolve(doc, pair.get(1)?))?;
            out.push(Object::Real(m[0] * x + m[4]));
            out.push(Object::Real(m[3] * y + m[5]));
        }
        Some(Object::Array(out))
    };

    let mut updates = Vec::new();
    for key in ["Rect", "QuadPoints", "Vertices", "L", "CL"] {
        if let Some(value) = dict.get(key.as_bytes()).ok().and_then(points) {
            updates.push((key, value));
        }
    }
    if let Some(strokes) = dict
        .get(b"InkList")
        .ok()
        .and_then(|o| resolve(doc, o).as_array().ok())
    {
        let strokes = strokes
            .iter()
            .map(|s| points(s).unwrap_or_else(|| s.clone()))
            .collect();
        updates.push(("InkList", Object::Array(strokes)));
    }
    updates
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;
    use lopdf::dictionary;

    fn opts(paper: Paper) -> ResizeOpts {
        ResizeOpts {
            paper,
            orientation: Orientation::Auto,
            margin: 0.0,
        }
    }

    fn first_page(doc: &Document) -> ObjectId {
        *doc.get_pages().values().next().unwrap()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.05
    }

    fn rect_of(doc: &Document, id: ObjectId) -> [f32; 4] {
        let list = doc
            .get_dictionary(id)
            .unwrap()
            .get(b"Rect")
            .unwrap()
            .as_array()
            .unwrap();
        [0, 1, 2, 3].map(|i| number(&list[i]).unwrap())
    }

    #[test]
    fn puts_every_page_on_the_chosen_paper() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("in.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 3);
        assert_eq!(resize_pages(&src, &out, opts(Paper::A4)).unwrap(), 3);
        let doc = Document::load(&out).unwrap();
        for &page in doc.get_pages().values() {
            let (w, h) = PageGeometry::of(&doc, page).size();
            assert!(close(w, 595.28) && close(h, 841.89), "{w} x {h}");
        }
    }

    #[test]
    fn moves_links_with_the_content_and_keeps_rotation() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("in.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 1);
        let mut doc = Document::load(&src).unwrap();
        let page = first_page(&doc);
        let link = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Link",
            "Rect" => vec![0.into(), 0.into(), 100.into(), 50.into()],
        });
        let dict = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
        dict.set("MediaBox", vec![0.into(), 0.into(), 200.into(), 400.into()]);
        dict.set("Rotate", 90);
        dict.set("Annots", vec![link.into()]);
        doc.save(&src).unwrap();

        // Shown as 400 x 200, so auto picks a landscape sheet.
        resize_pages(&src, &out, opts(Paper::Letter)).unwrap();
        let doc = Document::load(&out).unwrap();
        let page = first_page(&doc);
        let geometry = PageGeometry::of(&doc, page);
        assert_eq!(geometry.rotate, 90);
        assert_eq!(geometry.size(), (792.0, 612.0));

        // 200 x 400 user box scales by 1.98 and is centred on 612 x 792.
        let link = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()[0]
            .as_reference()
            .unwrap();
        let r = rect_of(&doc, link);
        assert!(close(r[0], 108.0) && close(r[1], 0.0), "{r:?}");
        assert!(close(r[2], 306.0) && close(r[3], 99.0), "{r:?}");
    }

    #[test]
    fn keeps_cropped_content_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("in.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 1);
        let mut doc = Document::load(&src).unwrap();
        let page = first_page(&doc);
        doc.get_object_mut(page)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set(
                "CropBox",
                vec![50.into(), 60.into(), 250.into(), 360.into()],
            );
        doc.save(&src).unwrap();

        resize_pages(&src, &out, opts(Paper::A5)).unwrap();
        let doc = Document::load(&out).unwrap();
        let content = crate::pdf::geometry::page_content(&doc, first_page(&doc));
        let text = String::from_utf8_lossy(&content);
        assert!(text.contains("50 60 200 300 re W n"), "{text}");
    }

    #[test]
    fn rejects_a_margin_that_leaves_no_room() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("in.pdf");
        make_n_page_pdf(&src, 1);
        let mut bad = opts(Paper::A5);
        bad.margin = 300.0;
        let err = resize_pages(&src, &tmp.path().join("out.pdf"), bad).unwrap_err();
        assert!(err.to_string().contains("margin"), "{err}");
    }
}
