// Writing files whose names come from inside a PDF.
//
// Attachment names are chosen by whoever made the document, so they are never
// trusted as paths, and an existing file is never overwritten.

use crate::pdf::PdfError;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_NAME_CHARS: usize = 150;

/// Reduce `name` to a plain file name that is safe on Windows, macOS and Linux.
pub fn sanitize_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            // Bidirectional overrides can make `exe.txt` read as `txt.exe`.
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return "attachment".into();
    }

    let (stem, ext) = split_extension(cleaned);
    // A very long "extension" is just part of the name.
    let (stem, ext) = if ext.chars().count() > 20 {
        (cleaned, "")
    } else {
        (stem, ext)
    };
    let keep = MAX_NAME_CHARS - ext.chars().count();
    let mut stem: String = stem.chars().take(keep).collect();

    let device = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |prefix: &str| {
        device
            .strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    if matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || numbered("COM")
        || numbered("LPT")
    {
        stem.insert(0, '_');
    }
    format!("{stem}{ext}")
}

/// `report.final.pdf` → (`report.final`, `.pdf`).
pub fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// Create `dir/name`, or `dir/name (2)` and so on if that is taken.
pub fn write_new_file(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, PdfError> {
    let (stem, ext) = split_extension(name);
    for n in 1..10_000 {
        let candidate = if n == 1 {
            dir.join(name)
        } else {
            dir.join(format!("{stem} ({n}){ext}"))
        };
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(PdfError::Other(format!("too many files called {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_directories_and_reserved_characters() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name(r"C:\Windows\evil.dll"), "evil.dll");
        assert_eq!(sanitize_file_name("a<b>:c?.txt"), "a_b__c_.txt");
        assert_eq!(sanitize_file_name(".."), "attachment");
        assert_eq!(sanitize_file_name("name. . "), "name");
        assert_eq!(sanitize_file_name("con.txt"), "_con.txt");
        assert_eq!(sanitize_file_name("COM1"), "_COM1");
        assert_eq!(sanitize_file_name("common.txt"), "common.txt");
        assert_eq!(sanitize_file_name("a\u{202e}txt.exe"), "a_txt.exe");
        let long = format!("{}.pdf", "é".repeat(400));
        let out = sanitize_file_name(&long);
        assert_eq!(out.chars().count(), MAX_NAME_CHARS);
        assert!(out.ends_with(".pdf"));
    }

    #[test]
    fn never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let first = write_new_file(tmp.path(), "a.txt", b"one").unwrap();
        let second = write_new_file(tmp.path(), "a.txt", b"two").unwrap();
        assert_eq!(std::fs::read(first).unwrap(), b"one");
        assert_eq!(second, tmp.path().join("a (2).txt"));
    }
}
