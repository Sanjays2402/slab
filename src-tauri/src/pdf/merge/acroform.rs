//! Combine AcroForms after renumbering, while each input still has its catalog.
//! Fields and page annotations can reference the same object. Edit that object
//! in place so a fill through the merged field tree also updates the widget.

use lopdf::{
    content::Content, decode_text_string, text_string, Dictionary, Document, Object, ObjectId,
};
use std::collections::{BTreeMap, BTreeSet};

type ResourceNames = BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, Vec<u8>>>;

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
        let renames = self.merge_resources(doc, form)?;
        let default_da = form.get_deref(b"DA", doc).ok().cloned();
        let default_q = form
            .get_deref(b"Q", doc)
            .and_then(Object::as_i64)
            .unwrap_or(0);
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
            .filter_map(|f| f.as_reference().ok().map(|id| (id, true, true)))
            .collect();
        let mut visited = BTreeSet::new();
        while let Some((id, root, unqualified)) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            let dict = doc.get_dictionary(id)?;
            // An unnamed ancestor contributes nothing to the qualified field name.
            let name = dict
                .get_deref(b"T", doc)
                .and_then(decode_text_string)
                .ok()
                .filter(|name| !name.is_empty());
            let pass_through = unqualified && name.is_none();
            let mut kids = array(doc, dict, b"Kids");
            kids.retain(retained);
            pending.extend(
                kids.iter()
                    .filter_map(|f| f.as_reference().ok().map(|id| (id, false, pass_through))),
            );
            let da = dict
                .get_deref(b"DA", doc)
                .ok()
                .or_else(|| default_da.as_ref().filter(|_| root))
                .cloned();
            let dict = doc.get_dictionary_mut(id)?;
            if keep.is_some() && dict.has(b"Kids") {
                dict.set("Kids", kids);
            }
            if root && !dict.has(b"Q") {
                dict.set("Q", default_q);
            }
            if let Some(name) = name.filter(|_| unqualified) {
                // Rename the first named field. Its descendants inherit the prefix.
                if !self.names.insert(name.clone()) {
                    let mut suffix = 2;
                    while !self.names.insert(format!("{name}_{suffix}")) {
                        suffix += 1;
                    }
                    dict.set("T", text_string(&format!("{name}_{suffix}")));
                }
            }
            if let Some(da) = da {
                dict.set("DA", remap_resources(da, &renames)?);
            }
        }
        self.fields.extend(roots);
        Ok(())
    }

    fn merge_resources(
        &mut self,
        doc: &Document,
        form: &Dictionary,
    ) -> lopdf::Result<ResourceNames> {
        let mut renames = ResourceNames::new();
        let Ok(resources) = form.get_deref(b"DR", doc).and_then(Object::as_dict) else {
            return Ok(renames);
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
                if &dest != key {
                    renames
                        .entry(kind.clone())
                        .or_default()
                        .insert(key.clone(), dest.clone());
                }
                target.set(dest, item.clone());
            }
        }
        Ok(renames)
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

// Resource names are scoped to their category. A /F1 font and a /F1
// graphics state may need different replacements in the same appearance.
fn remap_resources(da: Object, renames: &ResourceNames) -> lopdf::Result<Object> {
    if renames.is_empty() {
        return Ok(da);
    }
    let mut content = Content::decode_strict(da.as_str()?)?;
    for op in &mut content.operations {
        let (kind, operand): (&[u8], _) = match op.operator.as_str() {
            "Tf" => (b"Font", op.operands.first_mut()),
            "gs" => (b"ExtGState", op.operands.first_mut()),
            "cs" | "CS" => (b"ColorSpace", op.operands.first_mut()),
            "scn" | "SCN" => (b"Pattern", op.operands.last_mut()),
            "sh" => (b"Shading", op.operands.first_mut()),
            "Do" => (b"XObject", op.operands.first_mut()),
            "BDC" | "DP" => (b"Properties", op.operands.get_mut(1)),
            _ => continue,
        };
        if let Some(Object::Name(key)) = operand {
            if let Some(new) = renames.get(kind).and_then(|names| names.get(key)) {
                *key = new.clone();
            }
        }
    }
    Ok(Object::string_literal(content.encode()?))
}
