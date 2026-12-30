# Changelog

All notable changes to **Slab** are tracked here. Format follows
[Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and the
project adheres to [Semantic Versioning 2.0.0](https://semver.org/).

Older release notes (pre-2.0.1) live as full prose on the
[GitHub Releases page](https://github.com/Sanjays2402/slab/releases) and
are not duplicated here. From v2.0.1 onward every release gets an entry
in this file too.

---


## [3.47.0] — 2026-12-29 — Split Spreads & Favorites

### Added
- **Split spreads**: cut the double pages of a scanned book into single ones, with options for covers and right-to-left books (app panel and `slab spreads`).
- **Favorites**: star a tool in the Toolbox to keep it at the top there and in the sidebar. The Toolbox also shows the tools you used last.
- **Next steps after saving**: open the result in the Reader, show it in its folder, or carry on with it in another tool.

### Changed
- Thirteen tools that asked for typed file paths now use the same file picker as the rest, and ask where to save when they run.
- The command palette's hints stay on one line, and its pin no longer covers the Enter symbol.
- Shorter names in the sidebar, with a description on hover.

### Fixed
- Sign & Stamp showed the full path instead of the file name on Windows.
- Compactor reported a smaller copy even when nothing had shrunk.

## [3.46.1] — 2026-12-29 — A Cleaner Look & Drag and Drop

Version 3.46.0 was tagged but never published; its changes are all here.

### Fixed
- **Unreadable screens in dark themes.** Reflow, Tabulate, Bind, Markdown export, Press, Streamline, Study, Batch Sign and Loupe drew white boxes with pale text. About 90 colour variables were used but never defined; a test now fails if that happens again.
- **Dropping files from the desktop did nothing in the app**, including on boxes that say "Drop a PDF here".
- **Dragging rows and pages to reorder** on Windows, where receiving desktop files switches off the webview's own drag and drop.
- Two Toolbox problems: the Annotate tile opened an empty screen, and 17 tools were missing.
- Detached windows clipped long screens and had no margins.
- Shortcut hints showed Mac symbols on Windows and Linux.
- Auto-Redact's note said matched text stays in the file. It has been deleted since 3.43.0.

### Added
- **Drop a file on any tool** to use it there, or on the Toolbox or Reader to open it.
- Sidebar sections fold, and stay folded after a restart.

### Changed
- Tool descriptions, the tour and the README now talk only about what Slab does.
- New Toolbox: one icon per tool, nine categories, and a search that opens the best match on Enter.
- One set of line icons, headings, form controls and button colours across every screen.
- Text meets a 4:1 contrast minimum on the opening view of every tool in the Dark, OLED, Light, White and Glass themes, checked by a test.

## [3.45.0] — 2026-12-28 — Attachments, Extract Images & Invert Colors

### Fixed
- **Fax (CCITT), JBIG2 and JPEG 2000 images drew as blank space** in the Reader, page grid, presenter and theater views, and PDF → Images: pdf.js was never told where its decoders are.
- **`slab invert`** recoloured only explicit colour operators, so default black text was left alone and other text could turn white on a white page. It now inverts the finished page.
- `slab help` showed the `interleave` description under `split-size`.

### Added
- **Attachments**: list, save, add and remove embedded files (app panel and `slab attachments`).
- **Extract images** at original resolution (app panel and `slab extract-images`).
- **Invert colors** panel.

## [3.44.0] — 2026-12-27 — Resize, Split by Size & Booklets

### Added
- **Resize pages** to A4, Letter, Legal, A3 or A5, with an optional margin. Pages are scaled to fit, links and form fields move with them, and cropped content stays hidden (app panel and `slab resize`).
- **Split by file size** into parts that each stay under a limit, for email and upload forms (Split panel and `slab split-size`).
- **Booklet** panel: fold-and-staple imposition, previously only in the CLI.

## [3.43.0] — 2026-12-27 — Safer Redaction, AES-256 & Interleave

If you used an earlier version to redact a file, strip its metadata or remove pages from it, run the original through this version again before sharing it.

### Security
- **True redaction** could leave text in the file when the page scaled, moved or rotated it. It now tracks transforms, font widths and Form XObjects, and blanks covered image pixels.
- **Auto-redact** could leave matched text extractable.
- **Split / extract** kept removed pages' content in the output.
- **Strip metadata / Sanitize** left XMP and per-object metadata behind.
- **Encryption** is now AES-256 (was 40-bit RC4). Unlocking older files still works.

### Added
- **Interleave** front and back scans (app panel and `slab interleave`).
- **Split into odd and even pages** (app, browser tools, `slab split-odd-even`).
- CLI commands `watermark`, `page-numbers` and `redact`.
- A PDF regression test suite, run in CI.

### Fixed
- The Redact panel sent coordinates the backend rejected.
- Watermark, page numbers, Bates, legal stamp and header/footer could drop the page's fonts, and misplaced stamps on rotated or cropped pages.
- Markdown to PDF drew every line after the first off the page; code blocks, accents, tables and nested lists now lay out correctly.
- N-up sent the wrong option names from the app; N-up and booklet failed on inherited page sizes and ignored rotation.
- Merge and insert could lose inherited page sizes.
- Non-Latin metadata was garbled.
- Failed operations could look successful in many panels.
- The Document Inspector's reveal button called a command that does not exist.

## [3.42.7] — 2026-10-22 — Server Error Codes, Split Ranges & Accessibility

### Fixed
- **Slab Server returned `500` with a Rust debug string for invalid input** (page out of range, empty or wrong password). These are now `400` with a plain message.
- **`SLAB_MAX_UPLOAD_MB` defaulted to 200** outside Docker while the docs and image say 256. The default is now 256.
- **`Authorization: bearer <key>`** (lower case) was rejected; the scheme is now case-insensitive.
- **Split rejected ranges with spaces** such as `1 - 3`; Merge already accepted them.
- **Browser tools:** removing a nonexistent page index reported "cannot remove every page".

### Changed
- Form controls in eight panels are now associated with their labels; dead CSS and deprecated `on:click` syntax removed (`svelte-check` warnings 104 → 26).
- README gains quick links, API-key setup, plugin and contributing sections.

## [3.42.6] — 2026-10-08 — Server Fixes, API Key & Rotation Fixes

This release also carries the changes from v3.42.3, v3.42.4 and v3.42.5. Those tags
were created, but their builds failed (a clippy lint in CI, then a version
mismatch), so they were never published.

### Added
- **`SLAB_API_KEY`** for Slab Server. When set, every `/api/v1/*` operation except `/api/v1/ops` requires `Authorization: Bearer <key>` or `X-Api-Key: <key>`. Unset (the default) keeps the server open as before.

### Fixed
- **Reordering or extracting pages silently lost pages** from PDFs with nested page trees (a 3-page file came back with 2). Pages are now flattened to the root first, with inherited attributes such as MediaBox carried over.
- **Docker image listened on the wrong port.** The image set `SLAB_BIND=0.0.0.0:8080`, but the server ignored it and listened on 7300, so `docker run -p 8080:8080` and the healthcheck failed. The server now honours `SLAB_BIND`, defaulting to 8080. `SLAB_HOST` / `SLAB_PORT` still work.
- **Rotating a page ignored a rotation inherited from its parent.** Rotating by 90° again produced 90° instead of 180°.
- **Remove Blank Pages** on an all-blank scan now explains that nothing would be left, and suggests Lenient.

## [3.42.4] — 2026-10-08 — Rotation & Blank Page Fixes

### Fixed
- **Rotating a page ignored a rotation inherited from its parent** (`/Rotate` set on a page-tree node). Rotating by 90° again produced 90° instead of 180°. Rotation now follows the inheritance chain.
- **Remove Blank Pages** on a scan where every page is blank reported the generic "refusing to delete every page". It now explains that nothing would be left and suggests Lenient.

## [3.42.3] — 2026-10-08 — Server Fixes & API Key

### Added
- **`SLAB_API_KEY`** for Slab Server. When set, every `/api/v1/*` operation except `/api/v1/ops` requires `Authorization: Bearer <key>` or `X-Api-Key: <key>`. Unset (the default) keeps the server open as before.

### Fixed
- **Reordering or extracting pages silently lost pages** from PDFs with nested page trees (a 3-page file came back with 2). Pages are now flattened to the root first, with inherited attributes such as MediaBox carried over.
- **Docker image listened on the wrong port.** The image set `SLAB_BIND=0.0.0.0:8080`, but the server ignored it and listened on 7300, so `docker run -p 8080:8080` and the healthcheck failed. The server now honours `SLAB_BIND`, and its default port is 8080 to match the docs. `SLAB_HOST` / `SLAB_PORT` still work.

## [3.42.2] — 2026-10-08 — Server Responsiveness

### Fixed
- **HTTP server stalls under load.** PDF work ran directly on the async runtime's worker threads, so one slow document could hold up every other request, including `/healthz`. All 16 PDF endpoints now run on a blocking thread.

## [3.42.1] — 2026-10-08 — Bug Fixes

### Fixed
- **Duplicated pages** (Pages → Duplicate and any extract that repeats a page) wrote a PDF in which one page object was referenced twice, which some readers reject. Each extra copy now gets its own page object.
- **Table extraction** could panic on a malformed PDF whose coordinates were NaN. Sorting now handles NaN.

## [3.42.0] — 2026-10-08 — Update Check

### Added
- **Check for updates** in Settings → Updates: asks GitHub's public releases API for the latest stable release, says whether you're up to date, and opens the release page to download. Nothing is sent about you or your documents.
- Optional **check once a day at launch**, off by default, with a one-click Download in the notification. Slab still never contacts anything unless you ask or opt in.

## [3.41.1] — 2026-10-08 — Page Range Fixes

### Fixed
- **Delete pages** ignored page numbers that don't exist (including `0`), reported the wrong number of pages deleted, and let an out-of-range number bypass the "refusing to delete every page" guard. Out-of-range pages are now rejected.
- **Split every N** overflowed on a very large chunk size (a panic in debug builds).
- **Rotate** and **PDF → Images** panels froze on a huge range such as `1-4000000000`; ranges past the end of the document are now rejected.
- **Server `/api/v1/to-images`** named images `input-N` instead of after the uploaded file.

## [3.41.0] — 2026-10-08 — Images & Blank Pages

### Added
- **PDF → Images**: export pages as PNG or JPEG at 36–600 DPI, with optional page ranges. Panel, `slab to-images`, and `POST /api/v1/to-images`.
- **Remove Blank Pages**: render-based blank detection with Strict/Normal/Lenient sensitivity and a live list of detected pages. Panel, `slab remove-blank [--dry-run]`, and `POST /api/v1/remove-blank`.
- Both use Poppler `pdftoppm`, like OCR and Flatten.

## [3.40.0] — 2026-10-04 — Balanced Split

### Added

- Split PDFs into an exact number of balanced files, with every page included once.
- Live filenames, page ranges, and counts for all split modes; validation before saving.
- Frontend type checking, split-plan property tests, and static build checks in CI.

### Fixed

- Duplicate Tauri rotation commands and an undefined Merge output variable that blocked compilation.
- PDF.js loading-task cleanup and typed-array PDF downloads after dependency updates.


## [3.27.0] — 2026-05-24 — Quill Auto-Detect

### Added

- **Heuristic form-field detector** — content-stream pass over each page
  picks up underlines, boxes, and labels that look like form prompts. Each
  candidate ships with a confidence score so you can filter noise.
- **New panel: Quill Auto-Detect** — pick a PDF, choose a page range, run
  the scan, review candidates side-by-side. Toggle individually, bulk-accept
  high-confidence ones, commit straight into a Designer document via the
  existing `slab_forms_design_add` pipeline.
- **Shortcut**: **⌘⇧Y** (Ctrl+Shift+Y) opens the panel anywhere.
- New module `pdf::forms_detect` (~845 LOC, 15 unit tests) — pure-Rust, no
  new deps, runs on the same `lopdf` content streams the rest of the
  pipeline uses.

### Fixed

- Clippy: collapsed double-if into match guards in `forms_detect.rs`.

## [3.28.0] — 2026-05-24 — Quill Hub

### Added

- **Unified Forms hub** — the four Quill panels (Detect, Design, Fill, Batch)
  collapse into one tabbed workspace. Drop a PDF once and walk it from flat
  scan → fillable form → filled form → 200 filled forms without re-picking
  a file.
- Three entry points: sidebar **Forms** (lands on smart-default tab),
  **⌘⇧F** (last-used tab), and **⌘K → "forms"** (palette surfaces every
  sub-tab as its own action).

## [3.29.0] — 2026-05-24 — Forms Tour

### Added

- **Auto-firing coachmark tour** the first time you open Forms — glowing
  spotlight ring tracks each of the four tabs, bubbles ease in with
  cubic-bezier motion, and the whole flow is keyboard-driven: `→` next,
  `←` back, `Esc` to dismiss. Replayable any time.

## [3.30.0] — 2026-05-25 — Quill Smart Fill

### Added

- **Quill Smart Fill** — drop a source document (resume, contact card, CSV
  row, anything) onto one zone, drop the target AcroForm PDF onto the other,
  hit **Propose with AI**. Slab maps source content onto every fillable
  field with a per-row confidence score.
- **100% local** — runs through your Beacon provider (Ollama by default).
  Nothing leaves the machine.
- **Confidence-coded diff UI** — green ≥ 85%, amber ≥ 50%, red below.
  Inline editing per row; Accept All / Reject All when the model nails it
  (or doesn't). Provider footer shows exactly which model answered.
- **Shortcut**: **⌘⇧I** (Ctrl+Shift+I) jumps to Smart Fill from anywhere.

## [3.31.0] — 2026-05-25 — Atlas Lite

### Added

- **Continue reading** — hero card on Home for the last document you were
  reading, with thumbnail, pulsing progress bar, and a big resume button.
  Bound to **⌘0**.
- **Per-file last-page resume** — close mid-page, reopen tomorrow, land on
  the same page with a quiet "Resumed at page 47 of 120" toast.
- **Pinned strip** on Home — right-click any recent file (or hover-pin icon)
  to float it above the eviction line forever.
- **Eight progress dots** per Home card — at-a-glance read progress without
  opening the document.

## [3.32.0] — 2026-05-25 — Atlas

### Added

- **Collections** — named groups (e.g. "Tax 2026", "Q2 contracts"). A document
  can live in any number of collections without copying files.
- **Smart Collections** — saved searches that re-evaluate every time you open
  them. "Recently added" auto-fills as you scan; build your own from any
  filter combo.
- **Animated count badges** that pulse when membership changes.
- **Seeded defaults** — "Recently added" and "All documents" smart collections
  ship pre-loaded on first launch.
- End-to-end: SQLite tables, 11 Tauri commands, full TS client bindings,
  sidebar UI, persistent across restarts.

## [3.33.0] — 2026-05-25 — Atlas Smart

### Added

- **Visual Smart Collection builder** (⌘⇧N / Ctrl+Shift+N) — name, icon
  (12 glyphs), colour (8 swatches), repeating filter rules
  (Title contains / Tag is / Folder is), sort order, and a **live preview
  pane** that re-runs against your library as you type. Match-count badge
  pulses on every result-set change.
- **Drag any doc card onto a manual collection** in the sidebar to add it
  instantly. Drop target lights up with a dashed glass outline; smart
  collections politely refuse with a rose-tinted "blocked" outline and a
  toast.
- **Right-click any smart collection** for Edit rules… / Delete; double-click
  jumps straight into the editor.
- New backend helper `update_smart_collection` for partial updates from the
  builder UI.

## [3.35.0] — 2026-05-25 — Atlas Smart+ & Atlas Presets

### Added

- **Nested AND/OR/NOT smart-collection rules** (v3.34.0 rolled in) — recursive
  `FilterGroup` / `FilterClause` model, recursive SQL builder, and an
  Advanced rules mode with a recursive `ClauseGroup` component.
- **Built-in smart-collection presets** — curated registry of common library
  views (recent invoices, untagged scans, etc.).
- **Preset Picker modal** — pick and apply any preset with **⌘⇧P** (Ctrl+Shift+P).
  Already-applied presets are visually marked; new-smart palette entries
  surface every preset as its own command-palette action.

## [3.36.0] — 2026-05-25 — Atlas Personal Presets

### Added

- **Save any Smart Collection as a personal preset** — right-click any smart
  collection → "Save as personal preset…" persists the entire filter tree
  for reuse. Personal presets show up in the Preset Picker alongside the
  built-ins.
- **`.slabpresets` pack import/export** — share preset bundles across machines
  or teams in a single portable file. Conflict policy is explicit via
  `ImportConflictPolicy` (skip / overwrite / rename).

## [3.37.0] — 2026-05-25 — Atlas Smart Folders Hub

### Added

- **Unified Smart Folders Hub** — single workspace combining built-in presets,
  personal presets, and ad-hoc smart collections in one searchable view.
  Drag to reorder, pin favourites, export as a pack. New
  `library_smart_folder_order` table, `smart_folders` Tauri module, and
  `SmartFoldersHubPanel` (sidebar entry + palette + dedicated shortcut).

## [3.38.0] — 2026-05-25 — Atlas Suggest

### Added

- **Beacon-style Smart Folder suggestions from your search history** — Slab now
  watches what you search for, clusters recurring queries, and proposes new
  Smart Folders for them. Accept with one click, dismiss to never see again.
  Schema v6 → v7 (`library_search_log` + `library_dismissed_suggestions`),
  heuristic clusterer in `pdf::library::folder_suggest`, Tauri commands +
  TS client, and a new `SuggestedFolders` panel surfacing the proposals.

## [3.26.0] — 2026-05-24 — Quill Designer

### Added

- **Author form fields on flat PDFs (Quill Designer)**. Add **Text**,
  **Checkbox**, **Dropdown**, and **Signature** fields by drawing
  rects, configure defaults / options / multiline / required /
  read-only / tooltip per field, then save. Existing fields can be
  edited in place (default value, tooltip, required flag) or deleted.
  After every Apply / Edit / Delete the panel re-inspects the output
  PDF so changes are visible instantly. Pure-Rust engine at
  `src-tauri/src/pdf/forms_design.rs` (lopdf, AcroForm tree ensure +
  annot push, 1100 LOC, 15 unit tests). New sidebar entry **Quill
  Designer (author fields)** under Forms, bound to **Cmd/Ctrl + Shift +
  D**. Liquid Glass two-card layout (drafts on the left, existing
  fields on the right) with kind-specific config inputs and a per-field
  error report panel for unknown / duplicate names. Free, fully
  offline, cross-platform.

---

## [3.25.0] — 2026-05-24 — Quill Pro Batch

### Added

- **Mail-merge for PDFs (Quill Batch)** — drop a fillable AcroForm
  template + a CSV, get one filled, named PDF per row. Filename
  templating with `{row}` and `{column}` placeholders, filesystem-
  unsafe character sanitization, optional flatten on output, optional
  ZIP packaging of the whole batch, and a per-row pass/fail report
  CSV emitted next to the outputs. New sidebar entry **Quill Batch
  (CSV merge)** under Forms, bound to **Cmd/Ctrl + Shift + B**.
  Pure-Rust pipeline at `src-tauri/src/pdf/forms_batch.rs` (`csv` +
  `lopdf` + `zip`), 13 unit tests, runs on a Tauri `spawn_blocking`
  worker so the UI stays responsive on thousand-row batches.

### Notes

- See `docs/release-notes/v3.25.0.md` for the full marketing-tier
  walkthrough.

---

## [3.24.0] — 2026-05-24 — Stack Pro

### Added

- **Three-way PDF compare (Stack Pro)** — pick a Base, Mine, and Theirs
  revision, get a side-by-side classified diff (both agree / mine only /
  theirs only / conflict), resolve conflicts, and materialize a merged
  PDF. Free + offline.
- **Export redline PDF** — bake the three-way diff to a self-contained
  colour-coded PDF (Base | Mine | Theirs columns) using standard-14
  fonts. Recipient does not need Slab installed.
- New `pdf::stack_diff3_export` module + six unit tests.
- New Tauri command `slab_diff3_export_pdf` and "Export redline PDF"
  action in the Diff3 panel.

## [3.41.0] — 2026-10-08 — Images & Blank Pages

### v3.4.0 "Discovery" (preview — backend + UI on `feature/v3.4.0-discovery-slice-1-3`)

The release litigation paralegals have been asking for. Bates numbering is
the legal-discovery standard for stamping a sequential identifier on every
page of every document in a production set. Now it's free, offline.

#### Added

- **Bates numbering panel** — prefix, zero-padded digits (1–12), six
  positions, custom font size and gray. `Cmd/Ctrl + Shift + B`.
- **Batch mode** — drop a folder of PDFs, get a numbered production set
  with a single monotonic counter chained across every page of every file,
  in seconds. Optional document review platforms–compatible CSV or JSON
  load file written next to the output.
- **Legal stamp panel** — four canonical preset chips
  (CONFIDENTIAL, ATTORNEY EYES ONLY, PRIVILEGED & CONFIDENTIAL, DRAFT)
  plus custom-text diagonal stamps with opacity, font-size, rotation, and
  page-subset controls. `Cmd/Ctrl + Shift + S`.
- **Live preview** — both panels re-render the stamped label as you type,
  drag a slider, or click a position. Paralegals can see exactly what
  page 1 will look like before they touch a document.
- **Command palette + sidebar entries + ShortcutsOverlay entries** so the
  two panels are discoverable from every existing entry point.
- **7-language UI** — feature labels in English, German, French, Spanish,
  Hindi, Tamil, Telugu (plus Arabic for the Slab feature index).

### Earlier on this branch (Slices 1–4, 2026-05-23)

- `bates_label_for()` pure helper extracted from the original `apply_bates`
  primitive, with unit-test coverage.
- `bates_batch` module — counter-chaining driver across an ordered list of
  PDFs, output-directory writer, CSV/JSON load-file emission.
- `legal_stamp` module — diagonal stamp engine with 4 canonical presets
  + custom-text preset, rotation, opacity, RGB color, optional page subset.
- Tauri IPC commands `slab_bates_apply`, `slab_bates_batch`,
  `slab_legal_stamp_apply` wired into the handler registry.

## [2.0.1] — 2026-05-20 — Bundled Hello Workshop 🧩

### Added

- **Three example plugins now ship in the binary itself.** Open a brand-new
  Slab v2.0.1 and you immediately see
  `com.slab.examples.hello-workshop`,
  `com.slab.examples.storage-counter`, and `com.slab.examples.url-fetch`
  in Cabinet → Plugins — fully working, sandboxed, source-readable.
  No marketplace round-trip required to try out the plugin system.
- **"Bundled" pill in the Installed-Plugins panel** so users know the
  three pre-installed plugins came from Slab (not from a marketplace install)
  and are safe to disable or uninstall (they'll come back on a fresh install).
- **Onboarding tour now has a "🧩 Plugins, included" step** between
  Beacon AI and the Command Palette walk-through. Drives discovery of the
  bundled plugins, the SDK, and the marketplace in one screen.
- New unit tests pin the bundled-plugin roster and the manifest-id ⇄ roster
  parity. Drift between the rust roster and the SDK example manifests now
  fails the build with an actionable error pointing at the esbuild + shasum
  recipe.

### Changed

- Example plugin ids were renamed from short forms (`hello-workshop`) to
  reverse-DNS (`com.slab.examples.hello-workshop`) so they actually validate
  against the host's `id` rule. The published examples never loaded as-is
  before this release. Versions bumped to 0.2.0 and pinned sha256 hashes
  refreshed.

### Why it matters

The v2.0.0 "Workshop" release shipped the entire plugin platform — the
typed SDK, the capability-gated sandbox, the consent UI, the marketplace
client, the Cabinet integration. But a brand-new v2.0.0 user opening the
Plugins panel saw an empty list and no on-ramp. v2.0.1 closes that "0 → 1"
gap: the moment Slab starts, the platform has something to show.

---

## [2.0.0] — 2026-05-20 — Workshop 🔧

The first release with **plugins** — see the
[GitHub release notes](https://github.com/Sanjays2402/slab/releases/tag/v2.0.0)
for the full prose.

Headline:

- `@slab/plugin-sdk` typed TypeScript SDK with `definePlugin`, lifecycle
  hooks, `slab.ui.notify`, `slab.ui.registerTool`, `slab.storage`,
  `slab.fetch`.
- Permission-gated capability system. No plugin can silently read your
  filesystem or hit the network — the user grants each capability per-plugin.
- Cmd-K command palette + keyboard shortcuts wired through Mira's command
  layer; plugins register the same way the host does.
- Foundry plugin marketplace (browse / install / update / uninstall).

## Older releases

For releases v1.9.2 and earlier, see the
[GitHub Releases page](https://github.com/Sanjays2402/slab/releases).

[Unreleased]: https://github.com/Sanjays2402/slab/compare/v2.0.1...HEAD
[2.0.1]: https://github.com/Sanjays2402/slab/releases/tag/v2.0.1
[2.0.0]: https://github.com/Sanjays2402/slab/releases/tag/v2.0.0
