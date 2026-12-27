//! Regressions seen through the public API: content that should be gone from a
//! saved file, or kept in it.
use lopdf::{dictionary, Document, Object, Stream};
use slab_lib::pdf;
use std::path::Path;

/// One page per entry in `texts`; fonts live behind an indirect /Font dict.
fn build(path: &Path, texts: &[&str], prefix: &str, inherit_resources: bool) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font =
        doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    let fonts = doc.add_object(dictionary! {"F1"=>font});
    let res = doc.add_object(dictionary! {"Font"=>fonts});
    let mut kids = vec![];
    for t in texts {
        let body = format!("{prefix} BT /F1 12 Tf 72 700 Td ({t}) Tj ET");
        let c = doc.add_object(Stream::new(dictionary! {}, body.into_bytes()));
        let mut page = dictionary! {"Type"=>"Page","Parent"=>pages_id,"Contents"=>c};
        if !inherit_resources {
            page.set("Resources", res);
        }
        kids.push(Object::Reference(doc.add_object(page)));
    }
    let n = kids.len() as i64;
    let mut root = dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>n,
    "MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()]};
    if inherit_resources {
        root.set("Resources", res);
    }
    doc.objects.insert(pages_id, Object::Dictionary(root));
    let xmp = doc.add_object(Stream::new(
        dictionary! {"Type"=>"Metadata"},
        b"<xmp>SECRETAUTHOR</xmp>".to_vec(),
    ));
    let cat = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages_id,"Metadata"=>xmp});
    doc.trailer.set("Root", cat);
    doc.save(path).unwrap();
}

fn all_bytes(path: &Path) -> String {
    let doc = Document::load(path).unwrap();
    let mut out = String::new();
    for o in doc.objects.values() {
        if let Object::Stream(s) = o {
            let b = s
                .decompressed_content()
                .unwrap_or_else(|_| s.content.clone());
            out.push_str(&String::from_utf8_lossy(&b));
        }
    }
    out
}

fn page_has_f1(path: &Path) -> bool {
    let doc = Document::load(path).unwrap();
    let id = doc.get_pages()[&1];
    doc.get_page_fonts(id)
        .unwrap()
        .contains_key(b"F1".as_slice())
}

#[test]
fn watermark_keeps_original_fonts() {
    for inherit in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a.pdf"), d.path().join("b.pdf"));
        build(&a, &["Hello"], "", inherit);
        pdf::watermark::watermark(&a, &b, Default::default(), &[]).unwrap();
        assert!(page_has_f1(&b), "inherit={inherit}: original font F1 lost");
    }
}

#[test]
fn split_drops_other_pages_content() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.pdf"), d.path().join("b.pdf"));
    build(&a, &["KEEPME", "PRIVATEPAGE"], "", false);
    pdf::split::extract_pages_to(&a, &[1], &b).unwrap();
    assert!(
        !all_bytes(&b).contains("PRIVATEPAGE"),
        "removed page still in file"
    );
}

#[test]
fn strip_metadata_removes_xmp() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.pdf"), d.path().join("b.pdf"));
    build(&a, &["x"], "", false);
    pdf::metadata::strip_metadata(&a, &b).unwrap();
    assert!(!all_bytes(&b).contains("SECRETAUTHOR"), "XMP still in file");
}

#[test]
fn utf16_title_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.pdf");
    build(&a, &["x"], "", false);
    let mut doc = Document::load(&a).unwrap();
    let mut t = vec![0xFE, 0xFF];
    for u in "Über".encode_utf16() {
        t.extend(u.to_be_bytes());
    }
    let info =
        doc.add_object(dictionary! {"Title"=>Object::String(t, lopdf::StringFormat::Hexadecimal)});
    doc.trailer.set("Info", info);
    doc.save(&a).unwrap();
    assert_eq!(
        pdf::metadata::read_metadata(&a).unwrap().title.as_deref(),
        Some("Über")
    );
}

#[test]
fn auto_redact_removes_the_match() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.pdf"), d.path().join("b.pdf"));
    build(&a, &["mail bob@example.com now"], "", false);
    let opts = pdf::auto_redact::AutoRedactOpts {
        patterns: vec![],
        presets: vec!["email".into()],
        gray: 0.0,
    };
    pdf::auto_redact::auto_redact(&a, &b, opts).unwrap();
    assert!(
        !all_bytes(&b).contains("bob@example.com"),
        "email still extractable"
    );
}

#[test]
fn true_redact_handles_ctm() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a.pdf"), d.path().join("b.pdf"));
    // Scale by 0.5: the text draws at (36, 350), not (72, 700).
    build(&a, &["CTMSECRET"], "0.5 0 0 0.5 0 0 cm", false);
    let rect = pdf::redact::RedactRect {
        page: 1,
        left_pct: 4.0,
        bottom_pct: 43.0,
        right_pct: 20.0,
        top_pct: 46.0,
    };
    pdf::redact_true::redact_true(
        &a,
        &b,
        pdf::redact::RedactOpts {
            rects: vec![rect],
            gray: 0.0,
        },
    )
    .unwrap();
    assert!(
        !all_bytes(&b).contains("CTMSECRET"),
        "text under the box survived"
    );
}

#[test]
fn merge_keeps_inherited_media_box() {
    let d = tempfile::tempdir().unwrap();
    let (a, b, c) = (
        d.path().join("a.pdf"),
        d.path().join("b.pdf"),
        d.path().join("c.pdf"),
    );
    build(&a, &["one"], "", false);
    build(&b, &["two"], "", false);
    let mut doc = Document::load(&b).unwrap();
    let page = doc.get_pages()[&1];
    let parent = doc
        .get_dictionary(page)
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_dictionary_mut(parent)
        .unwrap()
        .set("MediaBox", vec![0.into(), 0.into(), 300.into(), 300.into()]);
    doc.save(&b).unwrap();
    pdf::merge::merge_pdfs(&[a.as_path(), b.as_path()], c.as_path()).unwrap();
    let doc = Document::load(&c).unwrap();
    let box_of = |n: u32| {
        let mut id = doc.get_pages()[&n];
        loop {
            let dict = doc.get_dictionary(id).unwrap();
            if let Ok(m) = dict.get(b"MediaBox") {
                return m.as_array().unwrap()[2].as_float().unwrap();
            }
            id = dict.get(b"Parent").unwrap().as_reference().unwrap();
        }
    };
    assert_eq!((box_of(1), box_of(2)), (612.0, 300.0));
}
