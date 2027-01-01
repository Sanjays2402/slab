// Markdown → PDF renderer.
//
// We parse markdown with `pulldown-cmark` into a token stream, then emit
// PDF content stream operators directly via `lopdf`. We use the 14 standard
// "base" PDF fonts (Helvetica family + Courier) so no font embedding is
// needed — the output PDF stays tiny and works in every viewer ever made.
//
// Supported elements:
//   - Headings H1-H6 (sized 24/20/16/14/12/11)
//   - Paragraphs with bold/italic/code inline
//   - Bullet & numbered lists (single level — nested falls back flat)
//   - Block code (Courier, indented)
//   - Hr rules
//   - Blockquotes (left indent)
//
// Layout: configurable page size (A4/Letter/Legal), 50pt margins.
// Auto page-break when cursor drops below the bottom margin.

use crate::pdf::overlay::{encode_text_lossy, text_operand, text_width};
use crate::pdf::PdfError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Md2PdfOpts {
    /// Markdown source text.
    pub markdown: String,
    /// "A4" | "Letter" | "Legal". Defaults to A4.
    #[serde(default)]
    pub page_size: String,
}

const PT_A4: (f32, f32) = (595.0, 842.0);
const PT_LETTER: (f32, f32) = (612.0, 792.0);
const PT_LEGAL: (f32, f32) = (612.0, 1008.0);

const MARGIN: f32 = 50.0;
const BASE_FONT_SIZE: f32 = 11.0;
const LINE_HEIGHT_RATIO: f32 = 1.35;

const F_REGULAR: &str = "F1"; // Helvetica
const F_BOLD: &str = "F2"; // Helvetica-Bold
const F_ITALIC: &str = "F3"; // Helvetica-Oblique
const F_BOLDIT: &str = "F4"; // Helvetica-BoldOblique
const F_MONO: &str = "F5"; // Courier

#[derive(Default, Clone, Copy)]
struct InlineState {
    bold: bool,
    italic: bool,
    code: bool,
}

impl InlineState {
    fn font(&self) -> &'static str {
        match (self.bold, self.italic, self.code) {
            (_, _, true) => F_MONO,
            (true, true, _) => F_BOLDIT,
            (true, false, _) => F_BOLD,
            (false, true, _) => F_ITALIC,
            (false, false, _) => F_REGULAR,
        }
    }
}

struct Renderer {
    page_w: f32,
    page_h: f32,
    pages: Vec<Vec<Operation>>,
    current: Vec<Operation>,
    y: f32,
    in_text: bool,
}

impl Renderer {
    fn new(page_w: f32, page_h: f32) -> Self {
        Self {
            page_w,
            page_h,
            pages: Vec::new(),
            current: Vec::new(),
            y: page_h - MARGIN,
            in_text: false,
        }
    }

    fn ensure_text_block(&mut self) {
        if !self.in_text {
            self.current.push(Operation::new("BT", vec![]));
            self.in_text = true;
        }
    }

    fn close_text_block(&mut self) {
        if self.in_text {
            self.current.push(Operation::new("ET", vec![]));
            self.in_text = false;
        }
    }

    fn page_break(&mut self) {
        self.close_text_block();
        let done = std::mem::take(&mut self.current);
        self.pages.push(done);
        self.y = self.page_h - MARGIN;
    }

    fn ensure_room(&mut self, line_h: f32) {
        if self.y - line_h < MARGIN {
            self.page_break();
        }
    }

    /// Start a line at an absolute position (`Td` would be relative to the
    /// previous line).
    fn move_to(&mut self, x: f32, y: f32) {
        self.ensure_text_block();
        let matrix = [1.0, 0.0, 0.0, 1.0, x, y];
        self.current.push(Operation::new(
            "Tm",
            matrix.into_iter().map(Object::Real).collect(),
        ));
    }

    fn set_font(&mut self, name: &str, size: f32) {
        self.ensure_text_block();
        self.current.push(Operation::new(
            "Tf",
            vec![Object::Name(name.as_bytes().to_vec()), Object::Real(size)],
        ));
    }

    /// Draw text that is already WinAnsi-encoded.
    fn show(&mut self, text: Vec<u8>) {
        self.ensure_text_block();
        self.current
            .push(Operation::new("Tj", vec![text_operand(text)]));
    }

    fn finish(mut self) -> Vec<Vec<Operation>> {
        self.close_text_block();
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }
        self.pages
    }
}

fn flush_runs(r: &mut Renderer, runs: &mut Vec<(InlineState, String)>, size: f32, indent: f32) {
    // A trailing newline (every code block has one) is not an extra line.
    if let Some((_, last)) = runs.last_mut() {
        if last.ends_with('\n') {
            last.pop();
        }
    }
    if runs.is_empty() {
        return;
    }
    let line_h = size * LINE_HEIGHT_RATIO;
    let max_x = r.page_w - MARGIN;
    // Even a deeply nested list needs room for at least one glyph.
    let start_x = (MARGIN + indent).min(max_x - 2.0 * size);
    let next_line = |r: &mut Renderer| {
        r.y -= line_h;
        r.ensure_room(line_h);
        r.move_to(start_x, r.y - size);
    };
    let words: Vec<(InlineState, String)> = runs
        .drain(..)
        .flat_map(|(st, txt)| {
            txt.replace('\t', "    ")
                .split_inclusive([' ', '\n'])
                .map(|w| (st, w.to_string()))
                .collect::<Vec<_>>()
        })
        .collect();

    r.ensure_room(line_h);
    r.move_to(start_x, r.y - size);
    let mut current_x = start_x;
    for (st, word) in words {
        let (word, ends_line) = match word.strip_suffix('\n') {
            Some(rest) => (rest, true),
            None => (word.as_str(), false),
        };
        let bytes = encode_text_lossy(word);
        let w = word_width(st, &bytes, size);
        if current_x > start_x && current_x + w > max_x {
            next_line(r);
            current_x = start_x;
        }
        r.set_font(st.font(), size);
        if w > max_x - start_x {
            // WinAnsi uses one byte per glyph. Split only words that cannot
            // fit on an empty line, measuring them in the active font.
            let mut part = Vec::new();
            for byte in bytes {
                let advance = word_width(st, &[byte], size);
                if current_x + advance > max_x {
                    r.show(std::mem::take(&mut part));
                    next_line(r);
                    r.set_font(st.font(), size);
                    current_x = start_x;
                }
                part.push(byte);
                current_x += advance;
            }
            r.show(part);
        } else {
            r.show(bytes);
            current_x += w;
        }
        if ends_line {
            next_line(r);
            current_x = start_x;
        }
    }
    r.y -= line_h;
}

fn word_width(style: InlineState, bytes: &[u8], size: f32) -> f32 {
    if style.code {
        // Every Courier glyph is 600/1000 em.
        bytes.len() as f32 * size * 0.6
    } else {
        text_width(bytes, size, style.bold)
    }
}

pub fn render(input_md: &str, output: &Path, opts: Md2PdfOpts) -> Result<u32, PdfError> {
    let (page_w, page_h) = match opts.page_size.as_str() {
        "Letter" => PT_LETTER,
        "Legal" => PT_LEGAL,
        _ => PT_A4,
    };

    let mut parser_opts = Options::empty();
    parser_opts.insert(Options::ENABLE_STRIKETHROUGH);
    parser_opts.insert(Options::ENABLE_TABLES);
    let parser = Parser::new_ext(input_md, parser_opts);

    let mut r = Renderer::new(page_w, page_h);
    let mut inline = InlineState::default();
    let mut list_stack: Vec<Option<u64>> = Vec::new();
    let mut in_block_quote = false;
    let mut in_code_block = false;
    let mut current_block: Vec<(InlineState, String)> = Vec::new();
    let mut heading_size: Option<f32> = None;

    for ev in parser {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                heading_size = Some(heading_size_for(level));
                inline.bold = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                let size = heading_size.take().unwrap_or(BASE_FONT_SIZE);
                flush_runs(&mut r, &mut current_block, size, 0.0);
                inline.bold = false;
                r.y -= size * 0.4;
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                let quote = if in_block_quote { 20.0 } else { 0.0 };
                let indent = quote + 20.0 * list_stack.len() as f32;
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, indent);
                r.y -= BASE_FONT_SIZE * 0.4;
            }
            Event::Start(Tag::BlockQuote(_)) => in_block_quote = true,
            Event::End(TagEnd::BlockQuote(_)) => in_block_quote = false,
            Event::Start(Tag::CodeBlock(_)) => {
                in_code_block = true;
                inline.code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, 20.0);
                inline.code = false;
                in_code_block = false;
                r.y -= BASE_FONT_SIZE * 0.5;
            }
            Event::Start(Tag::List(first_num)) => {
                // Draw the parent item's text before its sub-list.
                let indent = 20.0 * list_stack.len() as f32;
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, indent);
                list_stack.push(first_num);
            }
            Event::Start(Tag::TableHead) => inline.bold = true,
            Event::End(TagEnd::TableCell) => current_block.push((inline, "    ".to_string())),
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, 0.0);
                inline.bold = false;
            }
            Event::End(TagEnd::Table) => r.y -= BASE_FONT_SIZE * 0.5,
            Event::End(TagEnd::List(_)) => {
                list_stack.pop();
                r.y -= BASE_FONT_SIZE * 0.3;
            }
            Event::Start(Tag::Item) => {
                let bullet = match list_stack.last_mut() {
                    Some(Some(n)) => {
                        let s = format!("{n}. ");
                        *n += 1;
                        s
                    }
                    _ => "• ".to_string(),
                };
                current_block.push((inline, bullet));
            }
            Event::End(TagEnd::Item) => {
                let indent = 20.0 * list_stack.len().max(1) as f32;
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, indent);
            }
            Event::Start(Tag::Emphasis) => inline.italic = true,
            Event::End(TagEnd::Emphasis) => inline.italic = false,
            Event::Start(Tag::Strong) => inline.bold = true,
            Event::End(TagEnd::Strong) => inline.bold = false,
            Event::Code(s) => {
                let mut st = inline;
                st.code = true;
                current_block.push((st, s.to_string()));
            }
            Event::Text(s) => {
                let mut st = inline;
                if in_code_block {
                    st.code = true;
                }
                current_block.push((st, s.to_string()));
            }
            Event::SoftBreak => {
                current_block.push((inline, " ".to_string()));
            }
            Event::HardBreak => {
                let indent = if in_block_quote { 20.0 } else { 0.0 };
                flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, indent);
            }
            Event::Rule => {
                r.ensure_room(12.0);
                r.close_text_block();
                let y = r.y - 4.0;
                r.current.push(Operation::new("q", vec![]));
                r.current.push(Operation::new(
                    "rg",
                    vec![0.6.into(), 0.6.into(), 0.6.into()],
                ));
                r.current.push(Operation::new(
                    "re",
                    vec![
                        Object::Real(MARGIN),
                        Object::Real(y),
                        Object::Real(r.page_w - 2.0 * MARGIN),
                        Object::Real(0.6),
                    ],
                ));
                r.current.push(Operation::new("f", vec![]));
                r.current.push(Operation::new("Q", vec![]));
                r.y -= 12.0;
            }
            _ => {}
        }
    }

    flush_runs(&mut r, &mut current_block, BASE_FONT_SIZE, 0.0);

    let pages_ops = r.finish();
    let n_pages = pages_ops.len() as u32;

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let f_regular = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_bold = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_italic = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Oblique",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_boldit = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-BoldOblique",
        "Encoding" => "WinAnsiEncoding",
    });
    let f_mono = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Courier",
        "Encoding" => "WinAnsiEncoding",
    });
    let font_dict = dictionary! {
        F_REGULAR => f_regular,
        F_BOLD => f_bold,
        F_ITALIC => f_italic,
        F_BOLDIT => f_boldit,
        F_MONO => f_mono,
    };
    let resources_id = doc.add_object(dictionary! {
        "Font" => font_dict,
    });

    let mut kids: Vec<Object> = Vec::with_capacity(pages_ops.len());
    for ops in pages_ops {
        let content = Content { operations: ops };
        let encoded = content
            .encode()
            .map_err(|e| PdfError::Other(format!("md2pdf encode: {e}")))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, encoded));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Contents" => stream_id,
            "Resources" => resources_id,
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => n_pages as i64,
        }),
    );
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog);

    doc.compress();
    doc.save(output)?;
    Ok(n_pages)
}

fn heading_size_for(level: HeadingLevel) -> f32 {
    match level {
        HeadingLevel::H1 => 24.0,
        HeadingLevel::H2 => 20.0,
        HeadingLevel::H3 => 16.0,
        HeadingLevel::H4 => 14.0,
        HeadingLevel::H5 => 12.0,
        HeadingLevel::H6 => 11.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_md_produces_one_page() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        let n = render(
            "",
            &out,
            Md2PdfOpts {
                markdown: "".into(),
                page_size: "A4".into(),
            },
        )
        .unwrap();
        assert_eq!(n, 1);
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn renders_heading_and_paragraph() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        let md = "# Hello\n\nThis is **bold** and *italic* and `code`.\n";
        let n = render(
            md,
            &out,
            Md2PdfOpts {
                markdown: md.into(),
                page_size: "A4".into(),
            },
        )
        .unwrap();
        assert_eq!(n, 1);
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
    }

    #[test]
    fn renders_list() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        let md = "- one\n- two\n- three\n\n1. first\n2. second\n";
        let n = render(
            md,
            &out,
            Md2PdfOpts {
                markdown: md.into(),
                page_size: "Letter".into(),
            },
        )
        .unwrap();
        assert!(n >= 1);
    }

    #[test]
    fn every_line_lands_on_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        let md = "# Title\n\nFirst.\n\nSecond “café”.\n\n```\none\ntwo\n```\n\n\
                  - outer\n  - inner\n\n| a | b |\n|---|---|\n| c | d |\n";
        render(
            md,
            &out,
            Md2PdfOpts {
                markdown: md.into(),
                page_size: "A4".into(),
            },
        )
        .unwrap();
        let doc = Document::load(&out).unwrap();
        let mut lines: Vec<(f32, String)> = Vec::new();
        for glyph in crate::pdf::redact_true::page_glyphs(&doc, doc.get_pages()[&1]).unwrap() {
            let (x, y) = glyph.origin;
            assert!((MARGIN..595.0 - MARGIN).contains(&x), "x = {x}");
            assert!((MARGIN..842.0 - MARGIN).contains(&y), "y = {y}");
            match lines.last_mut() {
                Some((line_y, text)) if (*line_y - y).abs() < 0.1 => text.push_str(&glyph.text),
                _ => lines.push((y, glyph.text)),
            }
        }
        assert!(lines.windows(2).all(|w| w[0].0 > w[1].0), "{lines:?}");
        let text: Vec<&str> = lines.iter().map(|(_, t)| t.trim_end()).collect();
        assert_eq!(
            text,
            [
                "Title",
                "First.",
                "Second “café”.",
                "one",
                "two",
                "• outer",
                "• inner",
                "a    b",
                "c    d"
            ]
        );
    }

    #[test]
    fn long_words_stay_inside_the_margins_without_losing_text() {
        let url = format!("https://example.com/{}", "a".repeat(140));
        let code = "Wi".repeat(2000);
        for (md, expected, indent) in [
            (url.clone(), url.clone(), 0.0),
            (format!("- {url} tail"), format!("• {url} tail"), 20.0),
            (
                format!("```\n{code}\nnext\n```"),
                format!("{code}next"),
                20.0,
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let out = dir.path().join("out.pdf");
            render(
                &md,
                &out,
                Md2PdfOpts {
                    markdown: md.clone(),
                    page_size: "A4".into(),
                },
            )
            .unwrap();
            let doc = Document::load(&out).unwrap();
            let mut text = String::new();
            for page in doc.get_pages().into_values() {
                for glyph in crate::pdf::redact_true::page_glyphs(&doc, page).unwrap() {
                    assert!(glyph.origin.0 >= MARGIN + indent);
                    assert!(glyph.bbox[2] <= PT_A4.0 - MARGIN + 0.01, "{:?}", glyph.bbox);
                    text.push_str(&glyph.text);
                }
            }
            assert_eq!(text, expected);
        }
    }

    #[test]
    fn ordinary_words_move_to_the_next_line_intact() {
        let mut renderer = Renderer::new(2.0 * MARGIN + 45.0, PT_A4.1);
        let mut runs = vec![(InlineState::default(), "one two three".into())];
        flush_runs(&mut renderer, &mut runs, BASE_FONT_SIZE, 0.0);
        let mut lines = Vec::new();
        for op in &renderer.current {
            match op.operator.as_str() {
                "Tm" => lines.push(Vec::new()),
                "Tj" => lines
                    .last_mut()
                    .unwrap()
                    .extend_from_slice(op.operands[0].as_str().unwrap()),
                _ => {}
            }
        }
        assert_eq!(lines, [b"one two ".to_vec(), b"three".to_vec()]);
    }

    #[test]
    fn paginates_long_content() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        let mut md = String::new();
        for i in 0..200 {
            md.push_str(&format!("Paragraph {i} with some text.\n\n"));
        }
        let n = render(
            &md,
            &out,
            Md2PdfOpts {
                markdown: md.clone(),
                page_size: "A4".into(),
            },
        )
        .unwrap();
        assert!(n >= 2, "Expected pagination, got {n} pages");
    }
}
