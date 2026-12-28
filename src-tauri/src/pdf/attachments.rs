// Files carried inside a PDF: list them, add more, save them out, remove them.
//
// A PDF keeps attachments in two places: the document-wide EmbeddedFiles name
// tree, and "paperclip" FileAttachment annotations on individual pages. Both
// are listed here.

use crate::pdf::geometry::resolve;
use crate::pdf::safe_file::{sanitize_file_name, split_extension, write_new_file};
use crate::pdf::PdfError;
use lopdf::{
    decode_text_string, dictionary, text_string, Dictionary, Document, Object, ObjectId, Stream,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attachment {
    /// Unique within the document.
    pub name: String,
    /// Uncompressed size in bytes; `None` when the data cannot be decoded.
    pub size: Option<u64>,
    /// The page holding the paperclip, for attachments pinned to a page.
    pub page: Option<u32>,
}

struct Entry {
    name: String,
    /// Filespec, as a reference where the document uses one.
    spec: Object,
    page: Option<u32>,
}

pub fn list_attachments(input: &Path) -> Result<Vec<Attachment>, PdfError> {
    let doc = load(input)?;
    Ok(entries(&doc)
        .into_iter()
        .map(|e| Attachment {
            size: data_of(&doc, &e.spec).map(|d| d.len() as u64),
            name: e.name,
            page: e.page,
        })
        .collect())
}

/// Attach `files` to a copy of `input`. Returns how many were added.
pub fn add_attachments(input: &Path, files: &[PathBuf], output: &Path) -> Result<u32, PdfError> {
    check_output(input, output)?;
    if files.is_empty() {
        return Err(PdfError::NoInputs);
    }
    let mut doc = load(input)?;
    let mut taken: HashSet<String> = entries(&doc).into_iter().map(|e| e.name).collect();
    let mut tree = tree_pairs(&doc);
    let mut keys: HashSet<Vec<u8>> = tree.iter().map(|(k, _)| k.clone()).collect();

    for path in files {
        if !path.is_file() {
            return Err(PdfError::InputMissing(path.display().to_string()));
        }
        let data = std::fs::read(path)?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "attachment".into());
        let name = unique(&mut taken, &file_name);

        let size = data.len() as i64;
        let mut stream = Stream::new(
            dictionary! {
                "Type" => "EmbeddedFile",
                "Params" => dictionary! { "Size" => size },
            },
            data,
        );
        let _ = stream.compress();
        let stream_id = doc.add_object(stream);
        let text = text_string(&name);
        let spec_id = doc.add_object(dictionary! {
            "Type" => "Filespec",
            "F" => text.clone(),
            "UF" => text.clone(),
            "EF" => dictionary! { "F" => stream_id, "UF" => stream_id },
        });

        let mut key = text.as_str().map(<[u8]>::to_vec).unwrap_or_default();
        while !keys.insert(key.clone()) {
            key.push(b'_');
        }
        tree.push((key, Object::Reference(spec_id)));
    }

    write_tree(&mut doc, tree)?;
    save(doc, output)?;
    Ok(files.len() as u32)
}

/// Save attachments into `out_dir`. An empty `names` means all of them.
/// Existing files are kept; a clashing name gets a number.
pub fn save_attachments(
    input: &Path,
    names: &[String],
    out_dir: &Path,
) -> Result<Vec<PathBuf>, PdfError> {
    if out_dir.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    let doc = load(input)?;
    let chosen = choose(entries(&doc), names)?;
    // Decode everything first, so a bad attachment does not leave half a set.
    let mut decoded = Vec::with_capacity(chosen.len());
    for entry in chosen {
        let data = data_of(&doc, &entry.spec).ok_or_else(|| {
            PdfError::Other(format!("\"{}\" is damaged and cannot be read", entry.name))
        })?;
        decoded.push((sanitize_file_name(&entry.name), data));
    }
    std::fs::create_dir_all(out_dir)?;
    decoded
        .into_iter()
        .map(|(name, data)| write_new_file(out_dir, &name, &data))
        .collect()
}

/// Remove attachments from a copy of `input`, including their data. An empty
/// `names` means all of them. Returns how many were removed.
pub fn remove_attachments(input: &Path, names: &[String], output: &Path) -> Result<u32, PdfError> {
    check_output(input, output)?;
    let mut doc = load(input)?;
    let all = entries(&doc);
    let chosen = choose(all, names)?;
    let removed = chosen.len() as u32;

    let specs: BTreeSet<ObjectId> = chosen
        .iter()
        .filter_map(|e| e.spec.as_reference().ok())
        .collect();
    let direct: Vec<Object> = chosen
        .iter()
        .filter(|e| e.spec.as_reference().is_err())
        .map(|e| e.spec.clone())
        .collect();
    let gone = |doc: &Document, spec: &Object| match spec.as_reference() {
        Ok(id) => specs.contains(&id),
        Err(_) => direct.contains(resolve(doc, spec)),
    };

    // Data streams to delete: those no surviving attachment also points at.
    let mut drop_streams: BTreeSet<ObjectId> = chosen
        .iter()
        .flat_map(|e| streams_of(&doc, &e.spec))
        .collect();
    for entry in entries(&doc) {
        if !gone(&doc, &entry.spec) {
            for id in streams_of(&doc, &entry.spec) {
                drop_streams.remove(&id);
            }
        }
    }

    let tree: Vec<(Vec<u8>, Object)> = tree_pairs(&doc)
        .into_iter()
        .filter(|(_, spec)| !gone(&doc, spec))
        .collect();
    write_tree(&mut doc, tree)?;
    remove_annotations(&mut doc, &gone)?;

    // Associated-files lists (PDF 2.0, PDF/A-3) point at the same filespecs.
    for object in doc.objects.values_mut() {
        let dict = match object {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &mut s.dict,
            _ => continue,
        };
        if let Ok(Object::Array(list)) = dict.get_mut(b"AF") {
            list.retain(|o| !o.as_reference().is_ok_and(|id| specs.contains(&id)));
        }
    }
    for id in specs.iter().chain(drop_streams.iter()) {
        doc.objects.remove(id);
    }

    save(doc, output)?;
    Ok(removed)
}

fn load(input: &Path) -> Result<Document, PdfError> {
    if !input.exists() {
        return Err(PdfError::InputMissing(input.display().to_string()));
    }
    let doc = Document::load(input)?;
    if doc.is_encrypted() {
        return Err(PdfError::Other(
            "this PDF is password-protected — unlock it with Encrypt first".into(),
        ));
    }
    Ok(doc)
}

fn check_output(input: &Path, output: &Path) -> Result<(), PdfError> {
    if output.as_os_str().is_empty() {
        return Err(PdfError::EmptyOutput);
    }
    if let (Ok(a), Ok(b)) = (input.canonicalize(), output.canonicalize()) {
        if a == b {
            return Err(PdfError::Other(
                "pick an output file that isn't the input".into(),
            ));
        }
    }
    Ok(())
}

fn save(mut doc: Document, output: &Path) -> Result<(), PdfError> {
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    doc.prune_objects();
    doc.save(output)?;
    Ok(())
}

fn choose(all: Vec<Entry>, names: &[String]) -> Result<Vec<Entry>, PdfError> {
    if all.is_empty() {
        return Err(PdfError::Other("this PDF has no attachments".into()));
    }
    if names.is_empty() {
        return Ok(all);
    }
    for name in names {
        if !all.iter().any(|e| &e.name == name) {
            return Err(PdfError::Other(format!("no attachment called \"{name}\"")));
        }
    }
    Ok(all
        .into_iter()
        .filter(|e| names.contains(&e.name))
        .collect())
}

/// `name`, or `name (2)` when it is already used.
fn unique(taken: &mut HashSet<String>, name: &str) -> String {
    let (stem, ext) = split_extension(name);
    let mut candidate = name.to_string();
    let mut n = 1;
    while !taken.insert(candidate.clone()) {
        n += 1;
        candidate = format!("{stem} ({n}){ext}");
    }
    candidate
}

fn entries(doc: &Document) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut taken = HashSet::new();
    let mut seen: HashSet<ObjectId> = HashSet::new();

    for (key, spec) in tree_pairs(doc) {
        if let Ok(id) = spec.as_reference() {
            seen.insert(id);
        }
        if let Some(name) = spec_name(doc, &spec, &key) {
            out.push(Entry {
                name: unique(&mut taken, &name),
                spec,
                page: None,
            });
        }
    }

    for (number, page_id) in doc.get_pages() {
        for annot in annotations(doc, page_id) {
            let Ok(dict) = resolve(doc, &annot).as_dict() else {
                continue;
            };
            let Some(spec) = file_attachment_spec(dict) else {
                continue;
            };
            if let Ok(id) = spec.as_reference() {
                if !seen.insert(id) {
                    continue;
                }
            }
            if let Some(name) = spec_name(doc, spec, b"attachment") {
                out.push(Entry {
                    name: unique(&mut taken, &name),
                    spec: spec.clone(),
                    page: Some(number),
                });
            }
        }
    }
    out
}

/// The filespec's display name, if it actually embeds data.
fn spec_name(doc: &Document, spec: &Object, fallback: &[u8]) -> Option<String> {
    let dict = resolve(doc, spec).as_dict().ok()?;
    dict.get(b"EF").ok()?;
    let text = |key: &[u8]| {
        dict.get(key)
            .ok()
            .and_then(|o| decode_text_string(resolve(doc, o)).ok())
            .filter(|s| !s.is_empty())
    };
    Some(
        text(b"UF")
            .or_else(|| text(b"F"))
            .unwrap_or_else(|| String::from_utf8_lossy(fallback).into_owned()),
    )
}

fn streams_of(doc: &Document, spec: &Object) -> Vec<ObjectId> {
    let Some(ef) = resolve(doc, spec)
        .as_dict()
        .ok()
        .and_then(|d| d.get(b"EF").ok())
        .and_then(|o| resolve(doc, o).as_dict().ok())
    else {
        return Vec::new();
    };
    ef.iter()
        .filter_map(|(_, v)| v.as_reference().ok())
        .collect()
}

fn data_of(doc: &Document, spec: &Object) -> Option<Vec<u8>> {
    let ef = resolve(doc, spec).as_dict().ok()?.get(b"EF").ok()?;
    let ef = resolve(doc, ef).as_dict().ok()?;
    let stream = ef.get(b"UF").or_else(|_| ef.get(b"F")).ok()?;
    let stream = resolve(doc, stream).as_stream().ok()?;
    stream.decompressed_content().ok()
}

/// Every (key, filespec) pair in the EmbeddedFiles name tree.
fn tree_pairs(doc: &Document) -> Vec<(Vec<u8>, Object)> {
    let root = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"Names").ok())
        .and_then(|o| resolve(doc, o).as_dict().ok())
        .and_then(|names| names.get(b"EmbeddedFiles").ok());
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    let mut stack: Vec<&Object> = root.into_iter().collect();
    while let Some(node) = stack.pop() {
        if let Ok(id) = node.as_reference() {
            if !visited.insert(id) {
                continue;
            }
        }
        let Ok(dict) = resolve(doc, node).as_dict() else {
            continue;
        };
        if let Some(names) = dict
            .get(b"Names")
            .ok()
            .and_then(|o| resolve(doc, o).as_array().ok())
        {
            for [key, spec] in names.as_chunks::<2>().0 {
                if let Ok(key) = resolve(doc, key).as_str() {
                    out.push((key.to_vec(), spec.clone()));
                }
            }
        }
        if let Some(kids) = dict
            .get(b"Kids")
            .ok()
            .and_then(|o| resolve(doc, o).as_array().ok())
        {
            stack.extend(kids.iter().rev());
        }
    }
    out
}

/// Replace the EmbeddedFiles tree with a single sorted node.
fn write_tree(doc: &mut Document, mut pairs: Vec<(Vec<u8>, Object)>) -> Result<(), PdfError> {
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut names: Dictionary = doc
        .catalog()?
        .get(b"Names")
        .ok()
        .and_then(|o| resolve(doc, o).as_dict().ok())
        .cloned()
        .unwrap_or_default();

    if pairs.is_empty() {
        names.remove(b"EmbeddedFiles");
    } else {
        let flat: Vec<Object> = pairs
            .into_iter()
            .flat_map(|(key, spec)| [Object::string_literal(key), spec])
            .collect();
        names.set(
            "EmbeddedFiles",
            dictionary! { "Names" => Object::Array(flat) },
        );
    }

    let catalog = doc.catalog_mut()?;
    if names.is_empty() {
        catalog.remove(b"Names");
    } else {
        catalog.set("Names", Object::Dictionary(names));
    }
    Ok(())
}

fn annotations(doc: &Document, page_id: ObjectId) -> Vec<Object> {
    doc.get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
        .and_then(|o| resolve(doc, o).as_array().ok())
        .cloned()
        .unwrap_or_default()
}

fn file_attachment_spec(annot: &Dictionary) -> Option<&Object> {
    let subtype = annot.get(b"Subtype").ok()?.as_name().ok()?;
    if subtype != b"FileAttachment" {
        return None;
    }
    annot.get(b"FS").ok()
}

/// Take away the paperclips (and their pop-ups) of removed attachments.
fn remove_annotations(
    doc: &mut Document,
    gone: &dyn Fn(&Document, &Object) -> bool,
) -> Result<(), PdfError> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for page_id in pages {
        let annots = annotations(doc, page_id);
        let mut dropped: BTreeSet<ObjectId> = BTreeSet::new();
        let kept: Vec<Object> = annots
            .iter()
            .filter(|annot| {
                let drop = resolve(doc, annot)
                    .as_dict()
                    .ok()
                    .and_then(file_attachment_spec)
                    .is_some_and(|spec| gone(doc, spec));
                if drop {
                    dropped.extend(annot.as_reference().ok());
                }
                !drop
            })
            .cloned()
            .collect();
        if kept.len() == annots.len() {
            continue;
        }
        let kept: Vec<Object> = kept
            .into_iter()
            .filter(|annot| {
                let parent = resolve(doc, annot)
                    .as_dict()
                    .ok()
                    .and_then(|d| d.get(b"Parent").ok())
                    .and_then(|o| o.as_reference().ok());
                !parent.is_some_and(|id| dropped.contains(&id))
            })
            .collect();
        doc.get_object_mut(page_id)?
            .as_dict_mut()?
            .set("Annots", Object::Array(kept));
        for id in dropped {
            doc.objects.remove(&id);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::test_fixtures::make_n_page_pdf;

    fn files(dir: &Path) -> Vec<PathBuf> {
        let a = dir.join("notes.txt");
        let b = dir.join("数据.csv");
        std::fs::write(&a, "hello ".repeat(200)).unwrap();
        std::fs::write(&b, "a,b\n1,2\n").unwrap();
        vec![a, b]
    }

    #[test]
    fn add_list_save_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 2);
        assert!(list_attachments(&src).unwrap().is_empty());
        let added = add_attachments(&src, &files(tmp.path()), &out).unwrap();
        assert_eq!(added, 2);

        let listed = list_attachments(&out).unwrap();
        let names: Vec<&str> = listed.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"notes.txt") && names.contains(&"数据.csv"));

        let saved = save_attachments(&out, &[], &tmp.path().join("saved")).unwrap();
        assert_eq!(saved.len(), 2);
        for path in saved {
            let original = tmp.path().join(path.file_name().unwrap());
            assert_eq!(
                std::fs::read(path).unwrap(),
                std::fs::read(original).unwrap()
            );
        }
    }

    #[test]
    fn same_name_twice_stays_distinct() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let one = tmp.path().join("one.pdf");
        let two = tmp.path().join("two.pdf");
        make_n_page_pdf(&src, 1);
        let file = files(tmp.path()).remove(0);
        add_attachments(&src, std::slice::from_ref(&file), &one).unwrap();
        add_attachments(&one, std::slice::from_ref(&file), &two).unwrap();
        let names: Vec<String> = list_attachments(&two)
            .unwrap()
            .into_iter()
            .map(|a| a.name)
            .collect();
        // The list is in name-tree order, where a space sorts before a dot.
        assert_eq!(names, ["notes (2).txt", "notes.txt"]);
    }

    #[test]
    fn remove_deletes_the_data() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let with = tmp.path().join("with.pdf");
        let without = tmp.path().join("without.pdf");
        make_n_page_pdf(&src, 1);
        add_attachments(&src, &files(tmp.path()), &with).unwrap();

        let n = remove_attachments(&with, &["数据.csv".into()], &without).unwrap();
        assert_eq!(n, 1);
        let left = list_attachments(&without).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].name, "notes.txt");

        remove_attachments(&with, &[], &without).unwrap();
        assert!(list_attachments(&without).unwrap().is_empty());
        let doc = Document::load(&without).unwrap();
        assert!(!doc.objects.values().any(|o| o
            .as_stream()
            .is_ok_and(|s| s.dict.has_type(b"EmbeddedFile"))));
    }

    #[test]
    fn page_paperclips_are_listed_and_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let pinned = tmp.path().join("pinned.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 2);
        let mut doc = Document::load(&src).unwrap();
        let page = doc.get_pages()[&2];
        let data = doc.add_object(Stream::new(dictionary! {}, b"secret".to_vec()));
        let annot = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "FileAttachment",
            "Rect" => vec![10.into(), 10.into(), 30.into(), 30.into()],
            "FS" => dictionary! {
                "Type" => "Filespec",
                "F" => Object::string_literal("pin.txt"),
                "EF" => dictionary! { "F" => data },
            },
        });
        doc.get_object_mut(page)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Annots", vec![Object::Reference(annot)]);
        doc.save(&pinned).unwrap();

        let listed = list_attachments(&pinned).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].page, listed[0].size), (Some(2), Some(6)));

        assert_eq!(remove_attachments(&pinned, &[], &out).unwrap(), 1);
        assert!(list_attachments(&out).unwrap().is_empty());
        let bytes = std::fs::read(&out).unwrap();
        assert!(!bytes.windows(6).any(|w| w == b"secret"));
    }

    #[test]
    fn unknown_name_and_same_output_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        let out = tmp.path().join("out.pdf");
        make_n_page_pdf(&src, 1);
        add_attachments(&src, &files(tmp.path()), &out).unwrap();
        assert!(save_attachments(&out, &["nope".into()], tmp.path()).is_err());
        assert!(remove_attachments(&out, &[], &out).is_err());
        assert!(remove_attachments(&src, &[], &out).is_err());
    }
}
