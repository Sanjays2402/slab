// Page geometry and inherited page attributes.
//
// Every tool that draws on a page has to answer the same questions: how big
// is the page as the reader sees it, where is its origin, is it rotated, and
// which resources does it really use? PDF lets all of these be inherited from
// ancestor /Pages nodes and hidden behind indirect references, so they are
// resolved here once instead of in each tool.

use lopdf::{Dictionary, Document, Object, ObjectId};

/// US Letter, used when a page declares no usable /MediaBox.
const LETTER: [f32; 4] = [0.0, 0.0, 612.0, 792.0];

/// A PDF transformation matrix `[a b c d e f]` (row-vector convention).
pub type Matrix = [f32; 6];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The transform that applies `first` and then `then`.
pub fn multiply(first: Matrix, then: Matrix) -> Matrix {
    let [a1, b1, c1, d1, e1, f1] = first;
    let [a2, b2, c2, d2, e2, f2] = then;
    [
        a1 * a2 + b1 * c2,
        a1 * b2 + b1 * d2,
        c1 * a2 + d1 * c2,
        c1 * b2 + d1 * d2,
        e1 * a2 + f1 * c2 + e2,
        e1 * b2 + f1 * d2 + f2,
    ]
}

pub fn transform_point(m: Matrix, x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// Axis-aligned bounds `[left, bottom, right, top]` of a transformed rectangle.
pub fn transform_rect(m: Matrix, rect: [f32; 4]) -> [f32; 4] {
    let [l, b, r, t] = rect;
    let corners = [
        transform_point(m, l, b),
        transform_point(m, r, b),
        transform_point(m, l, t),
        transform_point(m, r, t),
    ];
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (x, y) in corners {
        out[0] = out[0].min(x);
        out[1] = out[1].min(y);
        out[2] = out[2].max(x);
        out[3] = out[3].max(y);
    }
    out
}

/// Follow indirect references until a direct object is reached.
pub fn resolve<'a>(doc: &'a Document, mut object: &'a Object) -> &'a Object {
    for _ in 0..32 {
        match object {
            Object::Reference(id) => match doc.get_object(*id) {
                Ok(next) => object = next,
                Err(_) => break,
            },
            _ => break,
        }
    }
    object
}

pub fn number(object: &Object) -> Option<f32> {
    match object {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

/// Look `key` up on the page, then on its ancestors.
pub fn inherited<'a>(doc: &'a Document, page_id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut node = page_id;
    for _ in 0..64 {
        let dict = doc.get_dictionary(node).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(resolve(doc, value));
        }
        node = dict.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

/// A rectangle array, normalised so left < right and bottom < top.
pub fn rect(doc: &Document, object: &Object) -> Option<[f32; 4]> {
    let array = resolve(doc, object).as_array().ok()?;
    if array.len() < 4 {
        return None;
    }
    let mut n = [0.0f32; 4];
    for (slot, value) in n.iter_mut().zip(array) {
        *slot = number(resolve(doc, value))?;
    }
    Some([
        n[0].min(n[2]),
        n[1].min(n[3]),
        n[0].max(n[2]),
        n[1].max(n[3]),
    ])
}

/// Where a page's visible area is and how it is turned.
#[derive(Debug, Clone, Copy)]
pub struct PageGeometry {
    pub media: [f32; 4],
    /// The visible box: /CropBox clipped to /MediaBox.
    pub view: [f32; 4],
    /// Clockwise display rotation: 0, 90, 180 or 270.
    pub rotate: i64,
}

impl PageGeometry {
    pub fn of(doc: &Document, page_id: ObjectId) -> Self {
        let media = inherited(doc, page_id, b"MediaBox")
            .and_then(|o| rect(doc, o))
            .filter(|r| r[2] > r[0] && r[3] > r[1])
            .unwrap_or(LETTER);
        let view = inherited(doc, page_id, b"CropBox")
            .and_then(|o| rect(doc, o))
            .map(|c| {
                [
                    c[0].max(media[0]),
                    c[1].max(media[1]),
                    c[2].min(media[2]),
                    c[3].min(media[3]),
                ]
            })
            .filter(|r| r[2] > r[0] && r[3] > r[1])
            .unwrap_or(media);
        let rotate = inherited(doc, page_id, b"Rotate")
            .and_then(number)
            .map(|r| (r as i64).rem_euclid(360) / 90 * 90)
            .unwrap_or(0);
        PageGeometry {
            media,
            view,
            rotate,
        }
    }

    /// Width and height of the page as displayed.
    pub fn size(&self) -> (f32, f32) {
        let w = self.view[2] - self.view[0];
        let h = self.view[3] - self.view[1];
        if self.rotate == 90 || self.rotate == 270 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Maps displayed coordinates (origin at the bottom-left of the page as
    /// the reader sees it) to the page's user space.
    pub fn to_user(&self) -> Matrix {
        let [x0, y0, x1, y1] = self.view;
        match self.rotate {
            90 => [0.0, 1.0, -1.0, 0.0, x1, y0],
            180 => [-1.0, 0.0, 0.0, -1.0, x1, y1],
            270 => [0.0, -1.0, 1.0, 0.0, x0, y1],
            _ => [1.0, 0.0, 0.0, 1.0, x0, y0],
        }
    }

    /// Inverse of [`Self::to_user`].
    pub fn from_user(&self) -> Matrix {
        let [x0, y0, x1, y1] = self.view;
        match self.rotate {
            90 => [0.0, -1.0, 1.0, 0.0, -y0, x1],
            180 => [-1.0, 0.0, 0.0, -1.0, x1, y1],
            270 => [0.0, 1.0, -1.0, 0.0, y1, -x0],
            _ => [1.0, 0.0, 0.0, 1.0, -x0, -y0],
        }
    }

    /// Convert a rectangle given as 0..100 percentages of the displayed page
    /// into user space. Corners may be given in either order.
    pub fn percent_rect(&self, left: f32, bottom: f32, right: f32, top: f32) -> [f32; 4] {
        let (w, h) = self.size();
        let x = |p: f32| w * p.clamp(0.0, 100.0) / 100.0;
        let y = |p: f32| h * p.clamp(0.0, 100.0) / 100.0;
        transform_rect(self.to_user(), [x(left), y(bottom), x(right), y(top)])
    }
}

/// The resources a page actually draws with, as a self-contained dictionary.
///
/// /Resources may be inherited, and it and its categories may each be an
/// indirect reference. Returning direct category dictionaries means a caller
/// can add an entry without losing the existing ones, and without editing an
/// object that other pages share.
pub fn page_resources(doc: &Document, page_id: ObjectId) -> Dictionary {
    let own = inherited(doc, page_id, b"Resources").and_then(|o| o.as_dict().ok());
    direct_categories(doc, own)
}

/// Copy a resource dictionary with each category dereferenced.
pub fn direct_categories(doc: &Document, resources: Option<&Dictionary>) -> Dictionary {
    let mut out = resources.cloned().unwrap_or_default();
    for key in [
        &b"Font"[..],
        b"XObject",
        b"ExtGState",
        b"ColorSpace",
        b"Pattern",
        b"Shading",
        b"Properties",
    ] {
        let direct = out
            .get(key)
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_dict().ok())
            .cloned();
        if let Some(dict) = direct {
            out.set(key.to_vec(), Object::Dictionary(dict));
        }
    }
    out
}

/// Object ids of a page's content streams, in drawing order. Handles a single
/// stream, an array, and an indirect reference to an array.
pub fn content_stream_ids(doc: &Document, page_id: ObjectId) -> Vec<ObjectId> {
    let mut out = Vec::new();
    let Ok(dict) = doc.get_dictionary(page_id) else {
        return out;
    };
    let Ok(contents) = dict.get(b"Contents") else {
        return out;
    };
    let mut pending = vec![contents];
    let mut budget = 10_000;
    while let Some(object) = pending.pop() {
        budget -= 1;
        if budget == 0 {
            break;
        }
        match object {
            Object::Reference(id) => match doc.get_object(*id) {
                Ok(Object::Stream(_)) => out.push(*id),
                Ok(other) => pending.push(other),
                Err(_) => {}
            },
            Object::Array(items) => pending.extend(items.iter().rev()),
            _ => {}
        }
    }
    out
}

/// A page's content streams decompressed and joined, as a viewer reads them.
pub fn page_content(doc: &Document, page_id: ObjectId) -> Vec<u8> {
    let mut out = Vec::new();
    for id in content_stream_ids(doc, page_id) {
        if let Ok(Object::Stream(stream)) = doc.get_object(id) {
            let bytes = stream
                .decompressed_content()
                .unwrap_or_else(|_| stream.content.clone());
            out.extend_from_slice(&bytes);
            out.push(b'\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(rotate: i64) -> PageGeometry {
        PageGeometry {
            media: [10.0, 20.0, 110.0, 220.0],
            view: [10.0, 20.0, 110.0, 220.0],
            rotate,
        }
    }

    #[test]
    fn rotation_swaps_displayed_size() {
        assert_eq!(geometry(0).size(), (100.0, 200.0));
        assert_eq!(geometry(90).size(), (200.0, 100.0));
        assert_eq!(geometry(270).size(), (200.0, 100.0));
    }

    #[test]
    fn displayed_bottom_left_maps_to_the_right_corner() {
        // Rotating clockwise by 90 brings the user-space bottom-right corner
        // to the displayed bottom-left, and so on round the page.
        for (rotate, corner) in [
            (0, (10.0, 20.0)),
            (90, (110.0, 20.0)),
            (180, (110.0, 220.0)),
            (270, (10.0, 220.0)),
        ] {
            assert_eq!(
                transform_point(geometry(rotate).to_user(), 0.0, 0.0),
                corner
            );
        }
    }

    #[test]
    fn from_user_inverts_to_user() {
        for rotate in [0, 90, 180, 270] {
            let g = geometry(rotate);
            let (x, y) = transform_point(g.to_user(), 7.0, 13.0);
            let (u, v) = transform_point(g.from_user(), x, y);
            assert!(
                (u - 7.0).abs() < 1e-3 && (v - 13.0).abs() < 1e-3,
                "{rotate}"
            );
        }
    }
}
