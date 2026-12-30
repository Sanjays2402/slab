// What the Toolbox says about each tool. toolbox.test.ts checks that every
// tool in features.ts has exactly one entry here.

export type Category =
  | "organize"
  | "edit"
  | "convert"
  | "optimize"
  | "security"
  | "standards"
  | "automate"
  | "present"
  | "intelligence";

export type ToolCard = { id: string; label: string; blurb: string; cat: Category };

export const CATEGORIES: { id: Category; label: string }[] = [
  { id: "organize", label: "Organize" },
  { id: "edit", label: "Edit" },
  { id: "convert", label: "Convert" },
  { id: "optimize", label: "Optimize" },
  { id: "security", label: "Security" },
  { id: "standards", label: "Standards" },
  { id: "automate", label: "Forms & automation" },
  { id: "present", label: "Compare & present" },
  { id: "intelligence", label: "Read & research" },
];

export const TOOL_CARDS: ToolCard[] = [
  { id: "merge", cat: "organize", label: "Merge", blurb: "Combine PDFs in any order, whole or by page." },
  { id: "interleave", cat: "organize", label: "Interleave", blurb: "Zip front and back scans into reading order." },
  { id: "split", cat: "organize", label: "Split", blurb: "Split by ranges, page count, file size, or odd and even pages." },
  { id: "split-chapter", cat: "organize", label: "Split by chapter", blurb: "One file per chapter, from the outline or a text pattern." },
  { id: "spreads", cat: "organize", label: "Split spreads", blurb: "Cut the double pages of a scanned book into single ones." },
  { id: "pages", cat: "organize", label: "Pages", blurb: "Drag thumbnails to reorder, rotate, duplicate or delete." },
  { id: "pages-list", cat: "organize", label: "Pages (list)", blurb: "Rotate, delete or reorder by page number." },
  { id: "insert", cat: "organize", label: "Insert", blurb: "Add another PDF or blank pages at any position." },
  { id: "blank-pages", cat: "organize", label: "Remove blank pages", blurb: "Find the empty pages in a scan and drop them." },
  { id: "labels", cat: "organize", label: "Page labels", blurb: "Roman front matter, Arabic body, custom prefixes." },
  { id: "nup", cat: "organize", label: "N-up", blurb: "2, 4, 6 or 9 pages per sheet for handouts." },
  { id: "booklet", cat: "organize", label: "Booklet", blurb: "Order pages for fold-and-staple printing." },
  { id: "resize", cat: "organize", label: "Resize pages", blurb: "Fit every page onto A4, Letter and other paper sizes." },

  { id: "edit-text", cat: "edit", label: "Edit text", blurb: "Click text on the page and retype it." },
  { id: "crop", cat: "edit", label: "Crop", blurb: "Trim margins by dragging or by number." },
  { id: "rotate", cat: "edit", label: "Rotate", blurb: "Turn sideways scans the right way up." },
  { id: "watermark", cat: "edit", label: "Watermark", blurb: "Stamp diagonal text across the pages." },
  { id: "stamp", cat: "edit", label: "Legal stamp", blurb: "Confidential, privileged, draft, or your own words." },
  { id: "headerfooter", cat: "edit", label: "Header & footer", blurb: "Add a line to the top or bottom of every page." },
  { id: "numbers", cat: "edit", label: "Page numbers", blurb: "Choose the position, style and starting number." },
  { id: "bates", cat: "edit", label: "Bates numbering", blurb: "Sequential IDs across a whole production set." },
  { id: "metadata", cat: "edit", label: "Metadata", blurb: "View, edit or strip title, author and keywords." },
  { id: "flatten", cat: "edit", label: "Flatten", blurb: "Bake annotations and form fields into the page." },
  { id: "grayscale", cat: "edit", label: "Grayscale", blurb: "Turn colored text and shapes gray." },
  { id: "invert", cat: "edit", label: "Invert colors", blurb: "Make a dark-mode copy for night reading." },

  { id: "convert", cat: "convert", label: "Convert", blurb: "Pages to images, or images to a PDF." },
  { id: "images", cat: "convert", label: "PDF → Images", blurb: "Save pages as PNG or JPEG at the resolution you pick." },
  { id: "reflow", cat: "convert", label: "PDF → Word", blurb: "An editable .docx with headings, lists and tables." },
  { id: "tabulate", cat: "convert", label: "PDF → Excel", blurb: "Detected tables as a typed .xlsx workbook." },
  { id: "tables", cat: "convert", label: "Tables → CSV", blurb: "Find the tables on a page and export them." },
  { id: "mdexport", cat: "convert", label: "PDF → Markdown", blurb: "Clean Markdown or semantic HTML." },
  { id: "markdown", cat: "convert", label: "Markdown → PDF", blurb: "Type Markdown, get a tidy PDF." },
  { id: "bind", cat: "convert", label: "PDF → EPUB", blurb: "A reflowable book for your e-reader." },
  { id: "extract", cat: "convert", label: "Extract text", blurb: "Pull out the plain text, preview it, save it." },
  { id: "extract-images", cat: "convert", label: "Extract images", blurb: "Save the pictures inside at full resolution." },
  { id: "attachments", cat: "convert", label: "Attachments", blurb: "Save, add or remove files carried inside a PDF." },
  { id: "ocr", cat: "convert", label: "OCR", blurb: "Turn scans into searchable, selectable text." },

  { id: "compress", cat: "optimize", label: "Compress", blurb: "Lossless: a smaller file with the same quality." },
  { id: "compact", cat: "optimize", label: "Compact", blurb: "Shrink images for much smaller files, with presets." },
  { id: "streamline", cat: "optimize", label: "Fast web view", blurb: "Show page one before the rest has downloaded." },
  { id: "repair", cat: "optimize", label: "Repair", blurb: "Rebuild a damaged PDF so it opens again." },

  { id: "redact", cat: "security", label: "Redact", blurb: "Remove text and images under the boxes you place." },
  { id: "autoredact", cat: "security", label: "Auto-redact", blurb: "Delete emails, phone, card and SSN numbers wherever they appear." },
  { id: "pii", cat: "security", label: "Personal info finder", blurb: "Find personal details, then redact them." },
  { id: "veil", cat: "security", label: "Veil", blurb: "Redact and scrub metadata, history and annotations." },
  { id: "encrypt", cat: "security", label: "Encrypt & unlock", blurb: "Add an AES-256 password, or remove one you know." },
  { id: "sanitize", cat: "security", label: "Sanitize", blurb: "Strip JavaScript, embedded files and other active content." },
  { id: "sign", cat: "security", label: "Sign", blurb: "Place a signature or logo on any page." },
  { id: "signet", cat: "security", label: "Digital signature", blurb: "Sign with a certificate and verify signed files." },
  { id: "signet-batch", cat: "security", label: "Batch sign", blurb: "Sign a whole folder of PDFs in one go." },

  { id: "loom", cat: "standards", label: "Accessibility", blurb: "Tag and check documents for PDF/UA." },
  { id: "bedrock", cat: "standards", label: "Archive (PDF/A)", blurb: "Convert for long-term storage." },
  { id: "loupe", cat: "standards", label: "PDF/A check", blurb: "See what stops a file being archive-ready." },
  { id: "press", cat: "standards", label: "Print-ready (PDF/X-4)", blurb: "Prepare a file for a commercial printer." },

  { id: "forms", cat: "automate", label: "Forms", blurb: "Detect, design and fill PDF forms." },
  { id: "quill-autodetect", cat: "automate", label: "Detect form fields", blurb: "Turn a flat PDF into a fillable one." },
  { id: "quill-designer", cat: "automate", label: "Form designer", blurb: "Draw and edit form fields by hand." },
  { id: "quill-batch", cat: "automate", label: "Form mail-merge", blurb: "One filled PDF for each row of a CSV." },
  { id: "atelier", cat: "automate", label: "Recipes", blurb: "Chain tools and run them on a folder." },
  { id: "hopper", cat: "automate", label: "Watched folders", blurb: "Process new PDFs as soon as they arrive." },

  { id: "diff", cat: "present", label: "Text diff", blurb: "See the lines added, removed and changed." },
  { id: "stack", cat: "present", label: "Visual compare", blurb: "Two versions side by side, changes highlighted." },
  { id: "diff3", cat: "present", label: "Three-way compare", blurb: "Two revisions against the original they came from." },
  { id: "slides", cat: "present", label: "Slides", blurb: "Treat a PDF as a deck, with speaker notes." },
  { id: "theater", cat: "present", label: "Theater", blurb: "Present with a timer, laser pointer and notes." },

  { id: "reader", cat: "intelligence", label: "Reader", blurb: "Read, search, highlight and annotate." },
  { id: "library", cat: "intelligence", label: "Library", blurb: "Your folders of PDFs, with tags and smart filters." },
  { id: "library-search", cat: "intelligence", label: "Search library", blurb: "Full-text search across every indexed PDF." },
  { id: "beacon", cat: "intelligence", label: "Beacon AI", blurb: "Ask questions about a PDF with a local model." },
  { id: "search", cat: "intelligence", label: "Beacon search", blurb: "Search by meaning, not just keywords." },
  { id: "citations", cat: "intelligence", label: "Citations", blurb: "Link in-text citations to the bibliography." },
  { id: "study", cat: "intelligence", label: "Study", blurb: "Flashcards with spaced repetition." },
  { id: "glossary", cat: "intelligence", label: "Glossary", blurb: "Collect jargon and acronyms with definitions." },
  { id: "voice", cat: "intelligence", label: "Voice", blurb: "Have text and answers read aloud." },
];

/** Tools that can carry on with a PDF another tool has just saved. */
export const NEXT_TOOLS = [
  "merge", "split", "pages", "rotate", "resize", "nup", "booklet",
  "watermark", "headerfooter", "numbers", "metadata", "flatten", "grayscale", "invert",
  "images", "reflow", "tabulate", "mdexport", "extract", "ocr",
  "compress", "compact", "redact", "autoredact", "veil", "encrypt", "sanitize", "sign",
];

/** Every word of the query must appear in the name, the description or the id. */
export function searchTools(query: string, cards: readonly ToolCard[] = TOOL_CARDS): ToolCard[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const hit = (c: ToolCard, w: string) => `${c.label} ${c.blurb} ${c.id}`.toLowerCase().includes(w);
  const found = cards.filter((c) => words.every((w) => hit(c, w)));
  // Name matches first; the sort is stable, so the rest keep their order.
  const named = (c: ToolCard) => words.some((w) => c.label.toLowerCase().includes(w));
  return words.length ? found.sort((a, b) => Number(named(b)) - Number(named(a))) : found;
}
