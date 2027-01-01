use lopdf::{dictionary, Document, Object};
use slab_lib::pdf::{
    forms,
    merge::{merge_pdfs, merge_selected},
    split::PageRange,
};
use std::path::Path;

// One widget per page. A blank name makes a page with no form.
fn make_pdf(path: &Path, rows: &[(&str, &str)], font: &str) {
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let mut kids = vec![];
    let mut fields = vec![];
    for &(name, value) in rows {
        let mut page = dictionary! {
            "Type" => "Page", "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()],
        };
        if !name.is_empty() {
            let field = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
                "T" => Object::string_literal(name), "V" => Object::string_literal(value),
                "Rect" => vec![10.into(), 20.into(), 110.into(), 45.into()],
            });
            fields.push(Object::Reference(field));
            page.set("Annots", doc.add_object(vec![Object::Reference(field)]));
        }
        kids.push(Object::Reference(doc.add_object(page)));
    }
    doc.objects.insert(
        pages,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => rows.len() as i64 }.into(),
    );
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
    if !fields.is_empty() {
        let face = doc
            .add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => font });
        let fonts = doc.add_object(dictionary! { "F1" => face });
        let fields = doc.add_object(fields);
        let form = doc.add_object(dictionary! {
            "Fields" => fields, "CO" => fields, "DR" => dictionary! { "Font" => fonts },
            "DA" => Object::string_literal("/F1 11 Tf 0 g"),
        });
        catalog.set("AcroForm", form);
    }
    let root = doc.add_object(catalog);
    doc.trailer.set("Root", root);
    doc.save(path).unwrap();
}

fn edit_form(path: &Path, edit: impl FnOnce(&mut Document, &mut lopdf::Dictionary)) {
    let mut doc = Document::load(path).unwrap();
    let id = doc
        .catalog()
        .unwrap()
        .get(b"AcroForm")
        .unwrap()
        .as_reference()
        .unwrap();
    let mut form = doc.get_dictionary(id).unwrap().clone();
    edit(&mut doc, &mut form);
    *doc.get_dictionary_mut(id).unwrap() = form;
    doc.save(path).unwrap();
}

#[test]
fn fields_below_unnamed_roots_keep_independent_values() {
    let dir = tempfile::tempdir().unwrap();
    let [a, b, out, filled] =
        ["a.pdf", "b.pdf", "out.pdf", "filled.pdf"].map(|n| dir.path().join(n));
    for (path, value) in [(&a, "Rome"), (&b, "Lima")] {
        make_pdf(path, &[("city", value)], "Helvetica");
        edit_form(path, |doc, form| {
            let kids = form.get(b"Fields").unwrap().clone();
            let child = doc.dereference(&kids).unwrap().1.as_array().unwrap()[0]
                .as_reference()
                .unwrap();
            let parent = doc.add_object(dictionary! { "Kids" => kids });
            doc.get_dictionary_mut(child).unwrap().set("Parent", parent);
            form.set("Fields", vec![Object::Reference(parent)]);
        });
    }
    merge_pdfs(&[&a, &b], &out).unwrap();
    let fields = forms::inspect(&out).unwrap().fields;
    assert_ne!(fields[0].name, fields[1].name);
    forms::fill(
        &out,
        &[(fields[1].name.clone(), "Oslo".into())].into(),
        &filled,
    )
    .unwrap();
    let fields = forms::inspect(&filled).unwrap().fields;
    assert_eq!(fields[0].value.as_deref(), Some("Rome"));
    assert_eq!(fields[1].value.as_deref(), Some("Oslo"));
}

#[test]
fn alignment_uses_each_form_default_unless_overridden_on_a_field() {
    let dir = tempfile::tempdir().unwrap();
    let [a, b, c, out] = ["a.pdf", "b.pdf", "c.pdf", "out.pdf"].map(|n| dir.path().join(n));
    make_pdf(&a, &[("right", "A")], "Helvetica");
    make_pdf(&b, &[("center", "B"), ("override", "C")], "Helvetica");
    make_pdf(&c, &[("left", "D")], "Helvetica");
    edit_form(&a, |_, form| form.set("Q", 2));
    edit_form(&b, |doc, form| {
        form.set("Q", 1);
        let field = form.get_deref(b"Fields", doc).unwrap().as_array().unwrap()[1]
            .as_reference()
            .unwrap();
        doc.get_dictionary_mut(field).unwrap().set("Q", 2);
    });
    merge_pdfs(&[&a, &b, &c], &out).unwrap();
    let doc = Document::load(&out).unwrap();
    let form = doc
        .catalog()
        .unwrap()
        .get_deref(b"AcroForm", &doc)
        .unwrap()
        .as_dict()
        .unwrap();
    let alignments = form
        .get_deref(b"Fields", &doc)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|field| {
            let field = doc.get_dictionary(field.as_reference().unwrap()).unwrap();
            field
                .get(b"Q")
                .or_else(|_| form.get(b"Q"))
                .unwrap()
                .as_i64()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(alignments, [2, 1, 2, 0]);
}

#[test]
fn default_appearances_use_their_own_graphics_state_and_color_space() {
    let dir = tempfile::tempdir().unwrap();
    let [a, b, out] = ["a.pdf", "b.pdf", "out.pdf"].map(|n| dir.path().join(n));
    for (path, color, opacity) in [(&a, "DeviceRGB", 1.0), (&b, "DeviceGray", 0.5)] {
        make_pdf(path, &[("city", "Lima")], "Helvetica");
        edit_form(path, |_, form| {
            let dr = form.get_mut(b"DR").unwrap().as_dict_mut().unwrap();
            dr.set(
                "ExtGState",
                dictionary! { "GS1" => dictionary! { "ca" => opacity } },
            );
            dr.set("ColorSpace", dictionary! { "CS1" => color });
            form.set("DA", Object::string_literal("/GS1 gs /CS1 cs /F1 11 Tf"));
        });
    }
    merge_pdfs(&[&a, &b], &out).unwrap();
    let doc = Document::load(&out).unwrap();
    let form = doc
        .catalog()
        .unwrap()
        .get_deref(b"AcroForm", &doc)
        .unwrap()
        .as_dict()
        .unwrap();
    let fields = form.get_deref(b"Fields", &doc).unwrap().as_array().unwrap();
    let second = doc
        .get_dictionary(fields[1].as_reference().unwrap())
        .unwrap();
    let da = second.get(b"DA").unwrap().as_str().unwrap();
    let appearance = lopdf::content::Content::decode_strict(da).unwrap();
    assert_eq!(
        appearance.operations[0].operands[0].as_name().unwrap(),
        b"GS1_2"
    );
    assert_eq!(
        appearance.operations[1].operands[0].as_name().unwrap(),
        b"CS1_2"
    );
}

#[test]
fn merged_fields_with_the_same_name_remain_independently_fillable() {
    let dir = tempfile::tempdir().unwrap();
    let [a, b, out, filled] =
        ["a.pdf", "b.pdf", "out.pdf", "filled.pdf"].map(|n| dir.path().join(n));
    make_pdf(&a, &[("city", "Rome")], "Helvetica");
    make_pdf(&b, &[("city", "Lima")], "Courier");
    merge_pdfs(&[&a, &b], &out).unwrap();

    let fields = forms::inspect(&out).unwrap().fields;
    assert_eq!(fields.len(), 2);
    assert_ne!(fields[0].name, fields[1].name);
    assert_eq!(fields[0].name, "city");
    assert_eq!((fields[0].page, fields[1].page), (Some(1), Some(2)));
    assert_eq!(fields[1].value.as_deref(), Some("Lima"));
    forms::fill(
        &out,
        &[(fields[1].name.clone(), "Oslo".into())].into(),
        &filled,
    )
    .unwrap();
    let fields = forms::inspect(&filled).unwrap().fields;
    assert_eq!(fields[0].value.as_deref(), Some("Rome"));
    assert_eq!(fields[1].value.as_deref(), Some("Oslo"));

    // Each field must still use its own font, despite both sources using /F1.
    let doc = Document::load(&out).unwrap();
    let form = doc
        .catalog()
        .unwrap()
        .get_deref(b"AcroForm", &doc)
        .unwrap()
        .as_dict()
        .unwrap();
    let fonts = form
        .get_deref(b"DR", &doc)
        .unwrap()
        .as_dict()
        .unwrap()
        .get_deref(b"Font", &doc)
        .unwrap()
        .as_dict()
        .unwrap();
    let roots = form.get_deref(b"Fields", &doc).unwrap().as_array().unwrap();
    for (field, expected) in roots.iter().zip(["Helvetica", "Courier"]) {
        let dict = doc.get_dictionary(field.as_reference().unwrap()).unwrap();
        let da = dict
            .get(b"DA")
            .or_else(|_| form.get(b"DA"))
            .unwrap()
            .as_str()
            .unwrap();
        let key = da
            .split(|c| *c == b' ')
            .next()
            .unwrap()
            .strip_prefix(b"/")
            .unwrap();
        let font = fonts.get_deref(key, &doc).unwrap().as_dict().unwrap();
        assert_eq!(
            font.get(b"BaseFont").unwrap().as_name().unwrap(),
            expected.as_bytes()
        );
    }
}

#[test]
fn selected_pages_keep_only_their_fields_after_a_plain_first_input() {
    let dir = tempfile::tempdir().unwrap();
    let [a, b, out] = ["a.pdf", "b.pdf", "out.pdf"].map(|n| dir.path().join(n));
    make_pdf(&a, &[("", "")], "");
    make_pdf(&b, &[("omit", "a"), ("keep", "b")], "Courier");
    merge_selected(
        &[(a, vec![]), (b, vec![PageRange::new(2, 2).unwrap()])],
        &out,
    )
    .unwrap();
    let fields = forms::inspect(&out).unwrap().fields;
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "keep");
    assert_eq!(fields[0].page, Some(2));
    let doc = Document::load(&out).unwrap();
    let form = doc
        .catalog()
        .unwrap()
        .get_deref(b"AcroForm", &doc)
        .unwrap()
        .as_dict()
        .unwrap();
    assert_eq!(form.get(b"CO").unwrap(), form.get(b"Fields").unwrap());
}
