//! Combine AcroForms after renumbering, while each input still has its catalog.
//! Fields and page annotations can reference the same object. Edit that object
//! in place so a fill through the merged field tree also updates the widget.

use lopdf::{
    content::Content, decode_text_string, text_string, Dictionary, Document, Object, ObjectId,
};
use std::collections::{BTreeMap, BTreeSet};

type FontNames = BTreeMap<Vec<u8>, Vec<u8>>;

#[derive(Default)]
pub(super) struct Forms {
    settings: Option<Dictionary>,
    fields: Vec<Object>,
    calculation_order: Vec<Object>,
    names: BTreeSet<String>,
    resources: Dictionary,
}

impl Forms {
    pub(super) fn append(
        &mut self,
        doc: &mut Document,
        keep: Option<&BTreeSet<u32>>,
    ) -> lopdf::Result<()> {
        let Ok(form) = doc
            .catalog()?
            .get_deref(b"AcroForm", doc)
            .and_then(Object::as_dict)
        else {
            return Ok(());
        };
        let mut roots = array(doc, form, b"Fields");
        let visible = keep.map(|pages| selected_fields(doc, pages));
        let retained = |field: &Object| {
            visible
                .as_ref()
                .is_none_or(|ids| field.as_reference().is_ok_and(|id| ids.contains(&id)))
        };
        roots.retain(retained);
        // References in /CO must not keep excluded fields alive.
        self.calculation_order
            .extend(array(doc, form, b"CO").into_iter().filter(retained));
        let fonts = self.merge_resources(doc, form)?;
        let default_da = form.get_deref(b"DA", doc).ok().cloned();
        let settings = self.settings.get_or_insert_with(|| form.clone());
        if matches!(
            form.get_deref(b"NeedAppearances", doc)
                .and_then(Object::as_bool),
            Ok(true)
        ) {
            settings.set("NeedAppearances", true);
        }

        let mut pending: Vec<_> = roots
            .iter()
            .filter_map(|f| f.as_reference().ok().map(|id| (id, true)))
            .collect();
        let mut visited = BTreeSet::new();
        while let Some((id, root)) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            let dict = doc.get_dictionary(id)?;
            let mut kids = array(doc, dict, b"Kids");
            kids.retain(retained);
            pending.extend(
                kids.iter()
                    .filter_map(|f| f.as_reference().ok().map(|id| (id, false))),
            );
            let name = dict.get_deref(b"T", doc).and_then(decode_text_string).ok();
            let da = dict
                .get_deref(b"DA", doc)
                .ok()
                .or_else(|| default_da.as_ref().filter(|_| root))
                .cloned();
            let dict = doc.get_dictionary_mut(id)?;
            if keep.is_some() && dict.has(b"Kids") {
                dict.set("Kids", kids);
            }
            if let Some(name) = name.filter(|_| root) {
                // Rename only roots. Nested fields inherit their qualified prefix.
                if !self.names.insert(name.clone()) {
                    let mut suffix = 2;
                    while !self.names.insert(format!("{name}_{suffix}")) {
                        suffix += 1;
                    }
                    dict.set("T", text_string(&format!("{name}_{suffix}")));
                }
            }
            if let Some(da) = da {
                dict.set("DA", remap_fonts(da, &fonts)?);
            }
        }
        self.fields.extend(roots);
        Ok(())
    }

    fn merge_resources(&mut self, doc: &Document, form: &Dictionary) -> lopdf::Result<FontNames> {
        let mut fonts = FontNames::new();
        let Ok(resources) = form.get_deref(b"DR", doc).and_then(Object::as_dict) else {
            return Ok(fonts);
        };
        for (kind, entries) in resources.iter() {
            let Ok(entries) = doc.dereference(entries)?.1.as_dict() else {
                self.resources.set(kind.clone(), entries.clone());
                continue;
            };
            if !self.resources.has(kind) {
                self.resources.set(kind.clone(), Dictionary::new());
            }
            let target = self.resources.get_mut(kind)?.as_dict_mut()?;
            for (key, item) in entries.iter() {
                let mut dest = key.clone();
                let mut suffix = 2;
                while target.has(&dest) && target.get(&dest)? != item {
                    dest = [key.as_slice(), format!("_{suffix}").as_bytes()].concat();
                    suffix += 1;
                }
                if kind == b"Font" && &dest != key {
                    fonts.insert(key.clone(), dest.clone());
                }
                target.set(dest, item.clone());
            }
        }
        Ok(fonts)
    }

    pub(super) fn install(self, catalog: &mut Dictionary) {
        if let Some(mut form) = self.settings {
            form.set("Fields", self.fields);
            if !self.calculation_order.is_empty() || form.has(b"CO") {
                form.set("CO", self.calculation_order);
            }
            if !self.resources.is_empty() {
                form.set("DR", self.resources);
            }
            catalog.set("AcroForm", form);
        }
    }
}

fn array(doc: &Document, dict: &Dictionary, key: &[u8]) -> Vec<Object> {
    dict.get_deref(key, doc)
        .and_then(Object::as_array)
        .cloned()
        .unwrap_or_default()
}

// Walk up from selected widgets, keeping their ancestors but not siblings
// on omitted pages. Stop at shared parents and malformed cycles.
fn selected_fields(doc: &Document, keep: &BTreeSet<u32>) -> BTreeSet<ObjectId> {
    let mut visible = BTreeSet::new();
    for (number, page) in doc.get_pages() {
        if !keep.contains(&number) {
            continue;
        }
        let Ok(page) = doc.get_dictionary(page) else {
            continue;
        };
        for annot in array(doc, page, b"Annots") {
            let mut current = annot.as_reference();
            while let Ok(id) = current {
                if !visible.insert(id) {
                    break;
                }
                current = doc
                    .get_dictionary(id)
                    .and_then(|d| d.get(b"Parent"))
                    .and_then(Object::as_reference);
            }
        }
    }
    visible
}

// Decode only default appearances that may need a different font resource.
// Replacing text directly could also change /F10 when renaming /F1.
fn remap_fonts(da: Object, fonts: &FontNames) -> lopdf::Result<Object> {
    if fonts.is_empty() {
        return Ok(da);
    }
    let mut content = Content::decode_strict(da.as_str()?)?;
    for op in &mut content.operations {
        if op.operator == "Tf" {
            if let Some(Object::Name(key)) = op.operands.first_mut() {
                if let Some(new) = fonts.get(key) {
                    *key = new.clone();
                }
            }
        }
    }
    Ok(Object::string_literal(content.encode()?))
}
