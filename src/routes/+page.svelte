<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import ReaderPanel from "$lib/panels/ReaderPanel.svelte";
  import ToolboxPanel from "$lib/panels/ToolboxPanel.svelte";
  import MergePanel from "$lib/panels/MergePanel.svelte";
  import InterleavePanel from "$lib/panels/InterleavePanel.svelte";
  import ResizePanel from "$lib/panels/ResizePanel.svelte";
  import BookletPanel from "$lib/panels/BookletPanel.svelte";
  import AttachmentsPanel from "$lib/panels/AttachmentsPanel.svelte";
  import ExtractImagesPanel from "$lib/panels/ExtractImagesPanel.svelte";
  import InvertPanel from "$lib/panels/InvertPanel.svelte";
  import SplitPanel from "$lib/panels/SplitPanel.svelte";
  import SplitPatternPanel from "$lib/panels/SplitPatternPanel.svelte";
  import PagesVisualPanel from "$lib/panels/PagesVisualPanel.svelte";
  import PagesListPanel from "$lib/panels/PagesListPanel.svelte";
  import EditTextPanel from "$lib/panels/EditTextPanel.svelte";
  import CompressPanel from "$lib/panels/CompressPanel.svelte";
  import OcrPanel from "$lib/panels/OcrPanel.svelte";
  import ExtractPanel from "$lib/panels/ExtractPanel.svelte";
  import EncryptPanel from "$lib/panels/EncryptPanel.svelte";
  import WatermarkPanel from "$lib/panels/WatermarkPanel.svelte";
  import ConvertPanel from "$lib/panels/ConvertPanel.svelte";
  import MetadataPanel from "$lib/panels/MetadataPanel.svelte";
  import PageNumbersPanel from "$lib/panels/PageNumbersPanel.svelte";
  import SignPanel from "$lib/panels/SignPanel.svelte";
  import LoomPanel from "$lib/panels/LoomPanel.svelte";
  import CropPanel from "$lib/panels/CropPanel.svelte";
  import InsertPanel from "$lib/panels/InsertPanel.svelte";
  import HeaderFooterPanel from "$lib/panels/HeaderFooterPanel.svelte";
  import BatesPanel from "$lib/panels/BatesPanel.svelte";
  import LegalStampPanel from "$lib/panels/LegalStampPanel.svelte";
  import SignetPanel from "$lib/panels/SignetPanel.svelte";
  import SignetBatchPanel from "$lib/panels/SignetBatchPanel.svelte";
  import RedactPanel from "$lib/panels/RedactPanel.svelte";
  import { checkForUpdates, getAutoCheck, getLastCheck, autoCheckDue, isSafeReleaseUrl } from "$lib/updates";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import RotatePanel from "$lib/panels/RotatePanel.svelte";
  import ImagesPanel from "$lib/panels/ImagesPanel.svelte";
  import BlankPagesPanel from "$lib/panels/BlankPagesPanel.svelte";
  import VeilPanel from "$lib/panels/VeilPanel.svelte";
  import CompactPanel from "$lib/panels/CompactPanel.svelte";
  import StreamlinePanel from "$lib/panels/StreamlinePanel.svelte";
  import ReflowPanel from "$lib/panels/ReflowPanel.svelte";
  import TabulatePanel from "$lib/panels/TabulatePanel.svelte";
  import NupPanel from "$lib/panels/NupPanel.svelte";
  import MarkdownPanel from "$lib/panels/MarkdownPanel.svelte";
  import MarkdownExportPanel from "$lib/panels/MarkdownExportPanel.svelte";
  import BindPanel from "$lib/panels/BindPanel.svelte";
  import GrayscalePanel from "$lib/panels/GrayscalePanel.svelte";
  import PageLabelsPanel from "$lib/panels/PageLabelsPanel.svelte";
  import AutoRedactPanel from "$lib/panels/AutoRedactPanel.svelte";
  import FlattenPanel from "$lib/panels/FlattenPanel.svelte";
  import SanitizePanel from "$lib/panels/SanitizePanel.svelte";
  import RepairPanel from "$lib/panels/RepairPanel.svelte";
  import BeaconChatPanel from "$lib/panels/BeaconChatPanel.svelte";
  import BeaconSearchPanel from "$lib/panels/BeaconSearchPanel.svelte";
  import BeaconPiiPanel from "$lib/panels/BeaconPiiPanel.svelte";
  import BeaconCitationsPanel from "$lib/panels/BeaconCitationsPanel.svelte";
  import BeaconStudyPanel from "$lib/panels/BeaconStudyPanel.svelte";
  import BeaconGlossaryPanel from "$lib/panels/BeaconGlossaryPanel.svelte";
  import BeaconVoicePanel from "$lib/panels/BeaconVoicePanel.svelte";
  import LibraryPanel from "$lib/panels/LibraryPanel.svelte";
  import LibrarySearchPanel from "$lib/panels/LibrarySearchPanel.svelte";
  import TablesPanel from "$lib/panels/TablesPanel.svelte";
  import DiffPanel from "$lib/panels/DiffPanel.svelte";
  import Diff3Panel from "$lib/panels/Diff3Panel.svelte";
  import StackPanel from "$lib/panels/StackPanel.svelte";
  import BedrockPanel from "$lib/panels/BedrockPanel.svelte";
  import PressPanel from "$lib/panels/PressPanel.svelte";
  import QuillHubPanel from "$lib/panels/QuillHubPanel.svelte";
  import { setActiveTab as setQuillTab } from "$lib/quill";
  import QuillBatchPanel from "$lib/panels/QuillBatchPanel.svelte";
  import QuillDesignerPanel from "$lib/panels/QuillDesignerPanel.svelte";
  import QuillAutodetectPanel from "$lib/panels/QuillAutodetectPanel.svelte";
  import AtelierPanel from "$lib/panels/AtelierPanel.svelte";
  import HopperPanel from "$lib/panels/HopperPanel.svelte";
  import LoupePanel from "$lib/panels/LoupePanel.svelte";
  import SlidesPanel from "$lib/panels/SlidesPanel.svelte";
  import TheaterPanel from "$lib/panels/TheaterPanel.svelte";
  import SettingsPanel from "$lib/panels/SettingsPanel.svelte";
  import KeymapPanel from "$lib/panels/KeymapPanel.svelte";
  import PluginsPanel from "$lib/panels/PluginsPanel.svelte";
  import CommandPalette from "$lib/CommandPalette.svelte";
  import ShortcutsOverlay from "$lib/ShortcutsOverlay.svelte";
  import VimIndicator from "$lib/vim/VimIndicator.svelte";
  import VimController from "$lib/vim/VimController.svelte";
  import { runReaderVim } from "$lib/vim/reader-adapter";
  import { runLibraryVim, registerLibraryNav, type LibraryVimResult } from "$lib/vim/library-adapter";
  import { runBeaconVim } from "$lib/vim/beacon-adapter";
  import { vimSearchQuery, resetVim } from "$lib/vim/mode";
  import type { VimAction } from "$lib/vim/types";
  import DetachedShell from "$lib/components/DetachedShell.svelte";
  import { isInTauri } from "$lib/tauri";
  import { openPanelWindow, closePanelWindow, focusPanelWindow, listPanelWindows, type WindowState } from "$lib/windows";
  import { matches } from "$lib/keymap";
  import { basename } from "$lib/types";
  import { notify } from "$lib/notify";
  import { t, tStore } from "$lib/i18n";
  import type { RecentFile } from "$lib/recent";

  type Feature = {
    id: string;
    label: string;
    icon: string;
    ready: boolean;
    group: string;
  };

  /** Sidebar nav sections, in display order. Labels live in i18n `nav.group.*`. */
  const NAV_GROUPS = [
    "start",
    "beacon",
    "assemble",
    "refine",
    "convert",
    "sign",
    "automate",
    "present",
  ] as const;

  const features: Feature[] = [
    { id: "toolbox", group: "start", label: "Toolbox", icon: "▦", ready: true },
    { id: "reader", group: "start", label: "Reader", icon: "▥", ready: true },
    { id: "library", group: "start", label: "Library", icon: "❐", ready: true },
    { id: "library-search", group: "start", label: "Search Library", icon: "⌕", ready: true },
    { id: "beacon", group: "beacon", label: "Beacon AI", icon: "✦", ready: true },
    { id: "search", group: "beacon", label: "Beacon Search", icon: "⌕", ready: true },
    { id: "pii", group: "beacon", label: "PII Redact", icon: "◍", ready: true },
    { id: "citations", group: "beacon", label: "Citations", icon: "❞", ready: true },
    { id: "study", group: "beacon", label: "Study", icon: "⊜", ready: true },
    { id: "glossary", group: "beacon", label: "Glossary", icon: "⌥", ready: true },
    { id: "voice", group: "beacon", label: "Voice", icon: "◊", ready: true },
    { id: "merge", group: "assemble", label: "Merge", icon: "⧉", ready: true },
    { id: "interleave", group: "assemble", label: "Interleave", icon: "⇵", ready: true },
    { id: "split", group: "assemble", label: "Split", icon: "⎯", ready: true },
    { id: "split-chapter", group: "assemble", label: "Split by Chapter", icon: "✂", ready: true },
    { id: "pages", group: "assemble", label: "Pages", icon: "▦", ready: true },
    { id: "pages-list", group: "assemble", label: "Pages (list)", icon: "≣", ready: true },
    { id: "edit-text", group: "refine", label: "Edit Text", icon: "✎", ready: true },
    { id: "compress", group: "convert", label: "Compress", icon: "▼", ready: true },
    { id: "extract", group: "convert", label: "Extract", icon: "❡", ready: true },
    { id: "extract-images", group: "convert", label: "Extract Images", icon: "🖼", ready: true },
    { id: "attachments", group: "convert", label: "Attachments", icon: "📎", ready: true },
    { id: "encrypt", group: "sign", label: "Encrypt", icon: "▣", ready: true },
    { id: "watermark", group: "refine", label: "Watermark", icon: "○", ready: true },
    { id: "convert", group: "convert", label: "Convert", icon: "↔", ready: true },
    { id: "metadata", group: "refine", label: "Metadata", icon: "ⓘ", ready: true },
    { id: "numbers", group: "refine", label: "Numbers", icon: "№", ready: true },
    { id: "sign", group: "sign", label: "Sign", icon: "✍", ready: true },
    { id: "loom", group: "refine", label: "Loom (PDF/UA)", icon: "♿", ready: true },
    { id: "crop", group: "refine", label: "Crop", icon: "⊟", ready: true },
    { id: "rotate", group: "refine", label: "Rotate", icon: "⟳", ready: true },
    { id: "images", group: "convert", label: "PDF → Images", icon: "🖼", ready: true },
    { id: "blank-pages", group: "refine", label: "Remove Blank Pages", icon: "▯", ready: true },
    { id: "insert", group: "assemble", label: "Insert", icon: "＋", ready: true },
    { id: "headerfooter", group: "refine", label: "Header/Footer", icon: "≡", ready: true },
    { id: "bates", group: "refine", label: "Bates", icon: "№", ready: true },
    { id: "stamp", group: "refine", label: "Legal Stamp", icon: "✸", ready: true },
    { id: "signet", group: "sign", label: "Signet", icon: "✍︎", ready: true },
    { id: "signet-batch", group: "sign", label: "Batch Sign", icon: "✱", ready: true },
    { id: "redact", group: "refine", label: "Redact", icon: "▮", ready: true },
    { id: "veil", group: "refine", label: "Veil", icon: "🛡", ready: true },
    { id: "compact", group: "refine", label: "Compact", icon: "📦", ready: true },
    { id: "streamline", group: "refine", label: "Streamline (Fast Web View)", icon: "⚡", ready: true },
    { id: "reflow", group: "convert", label: "Reflow (PDF → Word)", icon: "📝", ready: true },
    { id: "tabulate", group: "convert", label: "Tabulate (PDF → Excel)", icon: "📊", ready: true },
    { id: "mdexport", group: "convert", label: "Markdown (PDF → MD / HTML)", icon: "🅼", ready: true },
    { id: "bind", group: "assemble", label: "Bind (PDF → EPUB)", icon: "📖", ready: true },
    { id: "autoredact", group: "refine", label: "Auto-Redact", icon: "⊘", ready: true },
    { id: "nup", group: "assemble", label: "N-up", icon: "▦", ready: true },
    { id: "booklet", group: "assemble", label: "Booklet", icon: "📓", ready: true },
    { id: "resize", group: "refine", label: "Resize Pages", icon: "⤢", ready: true },
    { id: "markdown", group: "convert", label: "Markdown → PDF", icon: "Ⓜ", ready: true },
    { id: "grayscale", group: "refine", label: "Grayscale", icon: "◐", ready: true },
    { id: "invert", group: "refine", label: "Invert Colors", icon: "◑", ready: true },
    { id: "labels", group: "refine", label: "Page Labels", icon: "ⅰ", ready: true },
    { id: "flatten", group: "refine", label: "Flatten", icon: "▤", ready: true },
    { id: "sanitize", group: "refine", label: "Sanitize", icon: "⊗", ready: true },
    { id: "repair", group: "refine", label: "Repair", icon: "✚", ready: true },
    { id: "ocr", group: "convert", label: "OCR", icon: "◉", ready: true },
    { id: "tables", group: "convert", label: "Tables → CSV", icon: "⊞", ready: true },
    { id: "diff", group: "present", label: "Diff", icon: "≢", ready: true },
    { id: "diff3", group: "present", label: "Compare 3-way", icon: "⫲", ready: true },
    { id: "stack", group: "present", label: "Compare", icon: "⇄", ready: true },
    { id: "bedrock", group: "convert", label: "Archive (PDF/A)", icon: "⌬", ready: true },
    { id: "press", group: "convert", label: "Press (PDF/X-4)", icon: "🖨", ready: true },
    { id: "forms", group: "automate", label: "Forms", icon: "✎", ready: true },
    { id: "quill-batch", group: "automate", label: "Quill Batch (CSV merge)", icon: "⋮", ready: true },
    { id: "quill-designer", group: "automate", label: "Quill Designer (author fields)", icon: "✎", ready: true },
    { id: "quill-autodetect", group: "automate", label: "Quill Auto-Detect (✨ propose fields)", icon: "✨", ready: true },
    { id: "atelier", group: "automate", label: "Atelier (Recipes)", icon: "⚙", ready: true },
    { id: "hopper", group: "automate", label: "Hopper (Watched Folders)", icon: "🪣", ready: true },
    { id: "loupe", group: "automate", label: "Loupe (PDF/A check)", icon: "⌕", ready: true },
    { id: "slides", group: "present", label: "Slides", icon: "▷", ready: true },
    { id: "theater", group: "present", label: "Theater", icon: "❖", ready: true },
  ];

  /** Sidebar nav sections, in display order. Items stay in `features` order. */
  const groupedFeatures = $derived(
    NAV_GROUPS.map((g) => ({
      id: g,
      items: features.filter((f) => f.group === g),
    })).filter((g) => g.items.length > 0),
  );

  let active = $state("toolbox");
  let paletteOpen = $state(false);
  let shortcutsOpen = $state(false);

  // ---------- Cabinet (v1.1.0) — detached-window mode ----------
  //
  // When this route is mounted inside a child WebviewWindow opened via
  // `slab_window_open`, the URL carries `?panel=&windowId=&doc=` params.
  // We flip into "detached mode": the whole sidebar/tabstrip shell is
  // skipped and we render exactly one panel filling the window.
  let detached = $state(false);
  let detachedPanel = $state<string | null>(null);
  let detachedWindowId = $state<string | null>(null);
  let detachedDoc = $state<string | null>(null);

  /** Pretty label for the DetachedShell titlebar (uses i18n bundle). */
  function titleForPanel(id: string | null): string {
    if (!id) return "Slab";
    return t(`features.${id}`);
  }

  /**
   * Panels that have a useful "detach into its own window" experience.
   * One-shot wizards (Encrypt, Compress, Merge, Split, etc.) aren't here:
   * detaching them adds nothing because you close them immediately after
   * running the action. The set here is the durable, "lives next to your
   * reader" set — chat with the doc, browse the library, search, etc.
   */
  const DETACHABLE_PANELS = new Set<string>([
    "reader",
    "library",
    "beacon",
    "search",
    "pii",
    "citations",
    "study",
    "glossary",
    "voice",
    "pages",
    "pages-list",
    "diff",
    "stack",
    "slides",
    "tables",
    "markdown",
    "mdexport",
    "bind",
    "plugins",
  ]);

  function supportsDetach(id: string): boolean {
    return DETACHABLE_PANELS.has(id);
  }

  /**
   * Fire-and-forget detach from the sidebar. We swallow the Promise here
   * because the call already logs on failure and never throws; surfacing
   * a toast on success is Slice 7's job.
   */
  function detachActive(id: string): void {
    void openPanelWindow(id).then((label) => {
      if (label) {
        const featLabel = t(`features.${id}`);
        notify.info(t("toast.detached", { panel: featLabel }));
        // Optimistic refresh so the Windows menu shows the new entry
        // immediately rather than waiting for the next 2s poll.
        void refreshOpenWindows();
      }
    });
  }

  // ---------- Slice 7: Windows menu (main window only) ----------
  //
  // Sidebar footer lists every currently-open detached window so the
  // user has a single point of control for the swarm. Polls every 2s
  // because Tauri 2 doesn't broadcast window-created/-destroyed events
  // on a documented public channel — cheaper than maintaining a custom
  // event bus on the Rust side, and 2s feels live enough.
  let openWindows = $state<WindowState[]>([]);
  let windowsPollTimer: ReturnType<typeof setInterval> | null = null;

  async function refreshOpenWindows(): Promise<void> {
    try {
      openWindows = await listPanelWindows();
    } catch (e) {
      // Non-fatal — leave the previous snapshot in place.
      console.error("[cabinet] listPanelWindows failed:", e);
    }
  }

  async function closeWindow(label: string): Promise<void> {
    await closePanelWindow(label);
    notify.info(t("toast.closedDetached"));
    void refreshOpenWindows();
  }

  function prettyWindowLabel(w: WindowState): string {
    const name = t(`features.${w.panelId}`);
    if (w.targetDoc) {
      // Show just the file's basename, not the absolute path.
      const base = w.targetDoc.split(/[/\\]/).pop() ?? w.targetDoc;
      return `${name} — ${base}`;
    }
    return name;
  }

  // ---------- Reader tabs (Lathe Slice 5) ----------
  //
  // Each tab is its own ReaderPanel instance with its own pdfjs viewer, so we
  // can keep document state alive across tab switches. Inactive tabs are
  // kept in the DOM but hidden via `display: none` — switching is just
  // updating `activeTabId`. This is the same pattern the Reader panel uses
  // internally for the document <-> empty-state swap.
  type Tab = {
    id: string;
    initialPath: string | null;
    /** Atlas v2.2.0 — page-jump hint forwarded from LibrarySearchPanel.
     *  1-based to match the user-facing pager. Consumed once by ReaderPanel
     *  on mount; subsequent navigation overrides it. */
    initialPage?: number | null;
    /** Atlas v2.2.0 — highlight query forwarded from LibrarySearchPanel.
     *  ReaderPanel runs a find() with `highlightAll: true` after the
     *  initial page renders, so every occurrence is visible at once. */
    initialHighlight?: string | null;
    title: string;
  };
  let nextTabSeq = 0;
  function newTabId(): string {
    nextTabSeq += 1;
    return `tab-${Date.now().toString(36)}-${nextTabSeq}`;
  }
  const initialTab: Tab = { id: newTabId(), initialPath: null, title: "New tab" };
  let tabs = $state<Tab[]>([initialTab]);
  let activeTabId = $state(initialTab.id);

  function setActiveTab(id: string) {
    activeTabId = id;
    active = "reader";
  }

  function openNewTab(
    initialPath: string | null = null,
    opts: { initialPage?: number | null; initialHighlight?: string | null } = {},
  ) {
    const tab: Tab = {
      id: newTabId(),
      initialPath,
      initialPage: opts.initialPage ?? null,
      initialHighlight: opts.initialHighlight ?? null,
      title: initialPath ? basename(initialPath) : "New tab",
    };
    tabs = [...tabs, tab];
    setActiveTab(tab.id);
  }

  function closeTab(id: string) {
    // Always keep at least one tab open. If the last tab is closed,
    // reset it to an empty "New tab" instead of disappearing.
    if (tabs.length === 1) {
      tabs = [{ id: newTabId(), initialPath: null, title: "New tab" }];
      activeTabId = tabs[0].id;
      return;
    }
    const idx = tabs.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const next = tabs.filter((t) => t.id !== id);
    tabs = next;
    if (activeTabId === id) {
      // Activate the tab that took the closed one's slot, or the last one.
      activeTabId = next[Math.min(idx, next.length - 1)].id;
    }
  }

  /** Called by ReaderPanel after a successful load. Updates the tab label. */
  function onTabTitleChange(id: string, title: string) {
    tabs = tabs.map((t) => (t.id === id ? { ...t, title } : t));
  }

  // ---------- Glass II Vim adapter dispatch (v1.2.0 Slice 2 + 3) ----------
  //
  // VimController emits `action` events with the high-level `VimAction`
  // produced by the keymap reducer. We route each action through the
  // panel-appropriate adapter. Reader and Library are the only panels
  // wrapped right now — every other panel uses native shortcuts.

  function onReaderVimAction(e: CustomEvent<VimAction>) {
    const action = e.detail;
    const pending = $vimSearchQuery;
    const res = runReaderVim(action, pending);
    if (res.closeTab) {
      closeTab(activeTabId);
      resetVim();
    }
    if (res.gotoTab !== undefined) {
      const idx = res.gotoTab - 1;
      if (idx >= 0 && idx < tabs.length) setActiveTab(tabs[idx].id);
    }
  }

  function onLibraryVimAction(e: CustomEvent<VimAction>) {
    const action = e.detail;
    const res: LibraryVimResult = runLibraryVim(action);
    // `o` (detach into new window) is plan-future — keymap currently routes it
    // through Insert mode. When that's panel-specialised in a later slice,
    // res.detachActive will fire here.
    if (res.detachActive) {
      detachActive("library");
    }
  }

  function onBeaconVimAction(e: CustomEvent<VimAction>) {
    runBeaconVim(e.detail);
  }

  async function pickAndOpenInNewTab() {
    if (!isInTauri()) {
      // In browser dev, just create an empty tab — the user can pick via the
      // dropzone inside the panel.
      openNewTab(null);
      return;
    }
    const picked = await open({
      multiple: false,
      filters: [
        { name: "PDF only", extensions: ["pdf"] },
        {
          name: "Documents (PDF, Office, HTML, EPUB, CSV, JSON, XML, RTF, ODT)",
          extensions: [
            "pdf", "docx", "pptx", "xlsx", "xls",
            "html", "htm", "epub",
            "csv", "json", "xml", "rtf", "odt",
            "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp",
            "wav", "mp3", "m4a", "flac", "ogg",
          ],
        },
      ],
    });
    if (typeof picked !== "string") return;
    openNewTab(picked);
  }

  // Pending recent-file open request — Reader panel reads this and reacts.
  // Default: route to the *active* tab so the user's current view changes in
  // place. Pass `newTab: true` (Cmd/Ctrl-click or Cmd/Ctrl+Enter from the
  // palette) to open the file in a brand-new tab instead.
  function requestOpenRecent(file: RecentFile, opts: { newTab?: boolean } = {}) {
    if (opts.newTab) {
      openNewTab(file.path);
      return;
    }
    active = "reader";
    queueMicrotask(() => {
      window.dispatchEvent(new CustomEvent("slab:open-recent", { detail: file }));
    });
  }

  function onGlobalKey(e: KeyboardEvent) {
    // Glass Slice 7: every shortcut now flows through the user-customisable
    // keymap. `matches()` resolves against ~/.slab/config.toml [keymap].
    if (matches(e, "palette.open")) {
      e.preventDefault();
      paletteOpen = !paletteOpen;
      return;
    }
    // "?" opens the shortcuts overlay (but not while typing in a field).
    if (matches(e, "shortcuts.show")) {
      const target = e.target as HTMLElement | null;
      const inField =
        target && (target.matches("input,textarea") || target.isContentEditable);
      if (!inField) {
        e.preventDefault();
        shortcutsOpen = !shortcutsOpen;
        return;
      }
    }
    // Atlas (v2.2.0): Cmd+Shift+F → Search Library. Fires from any panel.
    // If already on the search panel, refocus the input so the user can
    // immediately type a new query.
    if (matches(e, "library.search")) {
      e.preventDefault();
      if (active === "library-search") {
        window.dispatchEvent(new CustomEvent("slab:focus-library-search"));
      } else {
        active = "library-search";
      }
      return;
    }
    // Theater (v2.3.0): customisable `theater.start` action — default
    // Mod+Shift+P. Promoted to the real keymap in v2.3.0 Slice 7 so
    // users can rebind it from Settings → Keymap → Theater.
    if (matches(e, "theater.start")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "theater";
        return;
      }
    }
    // Bedrock (v3.0.0): focus the PDF/A archive panel. Default Mod+Shift+A.
    if (matches(e, "bedrock.open")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "bedrock";
        return;
      }
    }
    // Press (v3.8.0): focus the PDF/X-4 convert panel. Default Mod+Shift+X.
    if (matches(e, "press.open")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "press";
        return;
      }
    }
    // Forms (v3.9.0 Quill): focus the AcroForm inspector. Default Mod+Shift+F.
    if (matches(e, "forms.open")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "forms";
        return;
      }
    }
    // Quill Batch (v3.25.0): CSV mail-merge form fill. Default Mod+Shift+B.
    // v3.28.0 Hub: shortcut now opens the unified Forms hub on the Batch tab.
    if (matches(e, "quill.batch")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        setQuillTab("batch");
        active = "forms";
        return;
      }
    }
    // Quill Designer (v3.26.0): author form fields. Default Mod+Shift+D.
    // v3.28.0 Hub: opens the Forms hub on the Design tab.
    if (matches(e, "quill.designer")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        setQuillTab("design");
        active = "forms";
        return;
      }
    }
    // Quill Auto-Detect (v3.27.0): propose form fields on flat PDFs. Default Mod+Shift+Y.
    // v3.28.0 Hub: opens the Forms hub on the Detect tab.
    if (matches(e, "quill.autodetect")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        setQuillTab("detect");
        active = "forms";
        return;
      }
    }
    // Quill Smart Fill (v3.30.0): AI-map a source doc onto an AcroForm.
    // Default Mod+Shift+I — "I" for "intelligent fill". Opens the Forms hub
    // on the Smart Fill tab.
    if (matches(e, "quill.smartfill")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        setQuillTab("smartfill");
        active = "forms";
        return;
      }
    }
    // v3.29.0 Forms Tour: replay the onboarding walkthrough. Default Mod+Shift+/.
    // Opens the Forms hub and immediately restarts the 5-step coachmark
    // tour so users can refresh on the workflow at any time.
    if (matches(e, "quill.tour")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "forms";
        import("$lib/quill-tour").then((m) => m.replayTour());
        return;
      }
    }
    // Atelier (v3.12.0): focus the recipe-runner panel. Default Mod+Shift+R.
    if (matches(e, "atelier.open")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "atelier";
        return;
      }
    }
    // Hopper (v3.20.0): focus the watched-folders panel. Default Mod+Shift+H.
    if (matches(e, "hopper.open")) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "hopper";
        return;
      }
    }
    // v3.4.0 Discovery: Bates (Cmd/Ctrl+Shift+B) and Legal Stamp
    // (Cmd/Ctrl+Shift+S). Hardcoded for ship velocity, matching the
    // Loupe pattern below — promote to the keymap registry later if
    // users ask to rebind.
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      (e.key === "B" || e.key === "b")
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "bates";
        return;
      }
    }
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      (e.key === "S" || e.key === "s")
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "stamp";
        return;
      }
    }
    // Hopper Loop (v3.22.0): Cmd/Ctrl+Shift+H opens the Hopper panel
    // and immediately dispatches `slab:open-hopper-backfill` so the
    // backfill overlay pops up on the watch the user was viewing.
    // Same hardcoded pattern as Bates/Stamp/Loupe above.
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      (e.key === "H" || e.key === "h")
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "hopper";
        queueMicrotask(() => {
          window.dispatchEvent(new CustomEvent("slab:open-hopper-backfill"));
        });
        return;
      }
    }
    // Stack (v3.23.0): focus the Diff panel for visual redline compare.
    // Cmd/Ctrl+Shift+D — same hardcoded pattern as Bates/Stamp/Hopper.
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      (e.key === "D" || e.key === "d")
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "diff";
        return;
      }
    }
    // Stack Pro (v3.24.0): three-way compare. Cmd/Ctrl+Shift+3 opens the
    // base/mine/theirs picker — the Litera-Compare killer.
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      e.key === "3"
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "diff3";
        return;
      }
    }
    // Loupe (v3.0.1): focus the PDF/A inspector. Mod+Shift+I (hardcoded — joins
    // the keymap registry in a future tick, kept simple for ship velocity).
    if (
      e.shiftKey &&
      (e.metaKey || e.ctrlKey) &&
      !e.altKey &&
      (e.key === "I" || e.key === "i")
    ) {
      const tgt = e.target as HTMLElement | null;
      const inField =
        tgt && (tgt.matches("input,textarea") || tgt.isContentEditable);
      if (!inField) {
        e.preventDefault();
        active = "loupe";
        return;
      }
    }
    // Tab shortcuts only fire when the Reader panel is the active feature.
    // Otherwise we'd hijack ⌘T for users wanting (e.g.) browser dev tools.
    if (active !== "reader") return;
    // Skip when typing in form fields so we don't steal ⌘T from inputs.
    const target = e.target as HTMLElement | null;
    if (target && (target.matches("input,textarea") || target.isContentEditable)) {
      // Still allow tabs.close to fire even when an input has focus — feels native.
      if (!matches(e, "tabs.close")) return;
    }
    if (matches(e, "tabs.new")) {
      e.preventDefault();
      void pickAndOpenInNewTab();
      return;
    }
    if (matches(e, "tabs.close")) {
      e.preventDefault();
      closeTab(activeTabId);
      return;
    }
    // tabs.goto1 … tabs.goto9. We use a small loop so users can rebind any
    // single one without us iterating in a fragile hardcoded order.
    const gotoIds = [
      "tabs.goto1", "tabs.goto2", "tabs.goto3",
      "tabs.goto4", "tabs.goto5", "tabs.goto6",
      "tabs.goto7", "tabs.goto8", "tabs.goto9",
    ] as const;
    for (let n = 1; n <= 9; n++) {
      if (matches(e, gotoIds[n - 1])) {
        if (n <= tabs.length) {
          e.preventDefault();
          setActiveTab(tabs[n - 1].id);
        }
        return;
      }
    }
    // Cycle through tabs. tabs.prev is checked first because Shift+Tab also
    // matches the modifier-less "Tab" pattern of tabs.next on some envs;
    // checking the more-specific binding first avoids that ambiguity.
    if (matches(e, "tabs.prev")) {
      e.preventDefault();
      const idx = tabs.findIndex((t) => t.id === activeTabId);
      if (idx < 0) return;
      const nextIdx = (idx - 1 + tabs.length) % tabs.length;
      setActiveTab(tabs[nextIdx].id);
      return;
    }
    if (matches(e, "tabs.next")) {
      e.preventDefault();
      const idx = tabs.findIndex((t) => t.id === activeTabId);
      if (idx < 0) return;
      const nextIdx = (idx + 1) % tabs.length;
      setActiveTab(tabs[nextIdx].id);
    }
  }

  // Middle-click on a tab closes it (browser convention).
  function onTabMouseDown(e: MouseEvent, id: string) {
    if (e.button === 1) {
      e.preventDefault();
      closeTab(id);
    }
  }

  // v2.3.0 Slice 7: Settings panel CTA fires this to ask us to switch
  // into the Theater panel. Mirrors the library-search focus pattern.
  function onFocusTheater() {
    active = "theater";
  }

  // LibraryPanel dispatches this when the user clicks a card. We open
  // the doc in a fresh Reader tab and flip the active feature so they
  // see it immediately.
  function onLibraryOpen(e: Event) {
    const detail = (e as CustomEvent<{ path: string; page?: number; highlight?: string }>).detail;
    if (!detail || typeof detail.path !== "string") return;
    // Atlas v2.2.0 — SearchPanel forwards `page` (1-based) + `highlight`
    // when a result is clicked. Reuse an existing tab if it already holds
    // this exact path so search-jumps don't pile up tabs.
    const existing = tabs.find((t) => t.initialPath === detail.path);
    if (existing) {
      // Re-broadcast onto the existing tab via a targeted event.
      setActiveTab(existing.id);
      queueMicrotask(() => {
        window.dispatchEvent(new CustomEvent("slab:reader-jump", {
          detail: {
            tabId: existing.id,
            page: detail.page ?? null,
            highlight: detail.highlight ?? null,
          },
        }));
      });
      return;
    }
    openNewTab(detail.path, {
      initialPage: detail.page ?? null,
      initialHighlight: detail.highlight ?? null,
    });
  }

  // Cabinet v1.1.0: detached LibraryPanel windows can't open Reader tabs
  // locally (no tabstrip in those windows), so they call the
  // `slab_request_open_in_main` Tauri command, which emits this event
  // *only* on the main window. We treat it just like a drag-drop or a
  // local library click — spawn a fresh Reader tab.
  let unlistenOpenDoc: UnlistenFn | null = null;

  onMount(() => {
    window.addEventListener("keydown", onGlobalKey);
    window.addEventListener("slab:open-library-doc", onLibraryOpen as EventListener);
    // v2.3.0 Slice 7: Settings panel CTA dispatches `slab:focus-theater`
    // to ask us to switch into the Theater panel. Same shape as the
    // library-search focus event — keeps the contract uniform.
    window.addEventListener("slab:focus-theater", onFocusTheater);

    // Opt-in launch check (off by default; at most once a day). Failures
    // are silent — a flaky network must never nag the user.
    if (isInTauri() && getAutoCheck() && autoCheckDue(Date.now(), getLastCheck())) {
      checkForUpdates()
        .then((info) => {
          if (!info.update_available) return;
          notify.info(`Slab ${info.latest} is available`, {
            action: {
              label: "Download",
              onClick: () => {
                if (isSafeReleaseUrl(info.url)) void openUrl(info.url);
              },
            },
          });
        })
        .catch(() => {});
    }

    // Cabinet: detect detached mode from URL params.
    let isDetached = false;
    try {
      const params = new URLSearchParams(window.location.search);
      const p = params.get("panel");
      const w = params.get("windowId");
      if (p && w) {
        detached = true;
        isDetached = true;
        detachedPanel = p;
        detachedWindowId = w;
        detachedDoc = params.get("doc");
        active = p;
      }
    } catch {
      // Non-browser env (SSR build) — leave detached=false.
    }

    // Only the *main* window subscribes to slab://open-doc. The backend
    // already targets the emit at the main window, but belt-and-braces:
    // detached windows skip the subscription entirely.
    if (!isDetached && isInTauri()) {
      listen<string>("slab://open-doc", (event) => {
        const path = event.payload;
        if (typeof path === "string" && path.length > 0) {
          openNewTab(path);
        }
      })
        .then((un) => {
          unlistenOpenDoc = un;
        })
        .catch((e) => {
          console.error("[cabinet] failed to subscribe to slab://open-doc:", e);
        });

      // Slice 7: poll the window registry every 2s so the sidebar's
      // Windows menu stays roughly in sync with reality. We do an
      // immediate first refresh too so the menu populates without a
      // 2s wait if the user reloads the main window while panels are
      // already detached.
      void refreshOpenWindows();
      windowsPollTimer = setInterval(() => {
        void refreshOpenWindows();
      }, 2000);
    }
  });
  onDestroy(() => {
    window.removeEventListener("keydown", onGlobalKey);
    window.removeEventListener("slab:open-library-doc", onLibraryOpen as EventListener);
    window.removeEventListener("slab:focus-theater", onFocusTheater);
    if (unlistenOpenDoc) {
      unlistenOpenDoc();
      unlistenOpenDoc = null;
    }
    if (windowsPollTimer) {
      clearInterval(windowsPollTimer);
      windowsPollTimer = null;
    }
  });
</script>

{#if detached}
  <!--
    Cabinet (v1.1.0) — detached panel window. No sidebar, no tabstrip,
    no command palette: just the single panel filling the window.
    The panel id is supplied by `?panel=` in the URL (parsed in
    onMount above).
  -->
  <DetachedShell
    panelId={detachedPanel ?? "reader"}
    title={titleForPanel(detachedPanel)}
  >
    {#if detachedPanel === "beacon"}
      <BeaconChatPanel />
    {:else if detachedPanel === "library"}
      <LibraryPanel detached={true} />
    {:else if detachedPanel === "search"}
      <BeaconSearchPanel />
    {:else if detachedPanel === "pii"}
      <BeaconPiiPanel />
    {:else if detachedPanel === "citations"}
      <BeaconCitationsPanel />
    {:else if detachedPanel === "study"}
      <BeaconStudyPanel />
    {:else if detachedPanel === "glossary"}
      <BeaconGlossaryPanel />
    {:else if detachedPanel === "voice"}
      <BeaconVoicePanel />
    {:else if detachedPanel === "reader"}
      <ReaderPanel
        tabId="detached"
        active={true}
        initialPath={detachedDoc}
      />
    {:else if detachedPanel === "pages"}
      <PagesVisualPanel />
    {:else if detachedPanel === "pages-list"}
      <PagesListPanel />
    {:else if detachedPanel === "diff"}
      <DiffPanel />
    {:else if detachedPanel === "stack"}
      <StackPanel />
    {:else if detachedPanel === "bedrock"}
      <BedrockPanel />
    {:else if detachedPanel === "loupe"}
      <LoupePanel />
    {:else if detachedPanel === "slides"}
      <SlidesPanel />
    {:else if detachedPanel === "tables"}
      <TablesPanel />
    {:else if detachedPanel === "markdown"}
      <MarkdownPanel />
    {:else if detachedPanel === "mdexport"}
      <MarkdownExportPanel />
    {:else if detachedPanel === "bind"}
      <BindPanel />
    {:else}
      <div class="detached-unsupported">
        <p>Panel <code>{detachedPanel}</code> doesn't support detached mode yet.</p>
        <p class="hint">Close this window and use the main Slab window for now.</p>
      </div>
    {/if}
  </DetachedShell>
{:else}

<aside class="sidebar">
  <div class="brand">
    <svg class="logo-mark" viewBox="0 0 64 64" aria-hidden="true">
      <rect x="10" y="8"  width="44" height="11" rx="5.5" fill="#f5b32b"/>
      <rect x="10" y="26" width="44" height="11" rx="5.5" fill="#e09b12"/>
      <rect x="10" y="44" width="44" height="11" rx="5.5" fill="#b97a0a"/>
    </svg>
    <span class="brand-name">Slab</span>
  </div>

  <nav aria-label="Primary">
    {#each groupedFeatures as g (g.id)}
      <p class="nav-group-label">{$tStore(`nav.group.${g.id}`)}</p>
      {#each g.items as f (f.id)}
        <div class="nav-row" class:active={active === f.id}>
          <button
            class="nav-item"
            class:active={active === f.id}
            class:locked={!f.ready}
            disabled={!f.ready}
            aria-current={active === f.id ? "page" : undefined}
            onclick={() => (active = f.id)}
          >
            <span class="nav-icon" aria-hidden="true">{f.icon}</span>
            <span class="nav-label">{$tStore(`features.${f.id}`)}</span>
            {#if !f.ready}<span class="badge">soon</span>{/if}
          </button>
          {#if active === f.id && f.ready && supportsDetach(f.id) && isInTauri()}
            <button
              class="detach-btn"
              type="button"
              title="Open {$tStore(`features.${f.id}`)} in a new window"
              aria-label="Open {$tStore(`features.${f.id}`)} in a new window"
              onclick={(e) => {
                e.stopPropagation();
                detachActive(f.id);
              }}
            >⤢</button>
          {/if}
        </div>
      {/each}
    {/each}
  </nav>

  <button class="palette-trigger" onclick={() => (paletteOpen = true)} title="Command palette">
    <span class="pt-icon" aria-hidden="true">⌕</span>
    <span class="pt-label">Jump to anything</span>
    <span class="pt-kbd">⌘K</span>
  </button>

  <div class="footer">
    {#if openWindows.length > 0}
      <div class="windows-list" role="group" aria-label="Detached windows">
        <h4>Detached</h4>
        {#each openWindows as w (w.label)}
          <div class="window-row" title={prettyWindowLabel(w)}>
            <button
              type="button"
              class="window-focus"
              onclick={() => focusPanelWindow(w.label)}
            >
              {prettyWindowLabel(w)}
            </button>
            <button
              type="button"
              class="window-close"
              onclick={() => closeWindow(w.label)}
              title="Close window"
              aria-label="Close detached window"
            >×</button>
          </div>
        {/each}
      </div>
    {/if}
    <div class="meta-row" role="group" aria-label="Slab meta">
      <button
        class="meta-btn"
        class:active={active === "settings"}
        title={$tStore("features.settings")}
        aria-label={$tStore("features.settings")}
        onclick={() => (active = "settings")}
      >⚙</button>
      <button
        class="meta-btn"
        class:active={active === "plugins"}
        title={$tStore("features.plugins")}
        aria-label={$tStore("features.plugins")}
        onclick={() => (active = "plugins")}
      >⊕</button>
      <button
        class="meta-btn"
        class:active={active === "keymap"}
        title={$tStore("features.keymap")}
        aria-label={$tStore("features.keymap")}
        onclick={() => (active = "keymap")}
      >⌨</button>
      <span class="version">v{__APP_VERSION__}</span>
    </div>
  </div>
</aside>

<main class="content">
  {#if active === "toolbox"}
    <ToolboxPanel on:open={(e) => (active = (e as CustomEvent<{ id: string }>).detail.id)} />
  {:else if active === "reader"}
    <!-- Tab strip — only shown for the Reader feature. -->
    <div class="tabstrip" role="tablist" aria-label="Open PDFs">
      {#each tabs as t (t.id)}
        <div
          class="tab"
          class:active={t.id === activeTabId}
          role="presentation"
          onmousedown={(e) => onTabMouseDown(e, t.id)}
          title={t.title}
        >
          <button
            class="tab-label"
            role="tab"
            tabindex={t.id === activeTabId ? 0 : -1}
            aria-selected={t.id === activeTabId}
            onclick={() => setActiveTab(t.id)}
          >
            <span class="tab-icon">▥</span>
            <span class="tab-title">{t.title}</span>
          </button>
          <button
            class="tab-close"
            aria-label="Close tab"
            title="Close (⌘W)"
            onclick={(e) => {
              e.stopPropagation();
              closeTab(t.id);
            }}
          >×</button>
        </div>
      {/each}
      <button
        class="tab-new"
        title="New tab (⌘T)"
        aria-label="Open a PDF in a new tab"
        onclick={pickAndOpenInNewTab}
      >+</button>
    </div>

    <!-- Render every tab; only the active one is visible. Keeping the
         hidden tabs mounted preserves their pdfjs viewer state (current
         page, zoom, find state, outline) across switches. -->
    <VimController panel="reader" on:action={onReaderVimAction as unknown as (e: Event) => void}>
      <div class="reader-stack">
        {#each tabs as t (t.id)}
          <div class="reader-slot" class:active={t.id === activeTabId}>
            <ReaderPanel
              tabId={t.id}
              active={t.id === activeTabId}
              initialPath={t.initialPath}
              initialPage={t.initialPage ?? null}
              initialHighlight={t.initialHighlight ?? null}
              onTitleChange={(title) => onTabTitleChange(t.id, title)}
            />
          </div>
        {/each}
      </div>
    </VimController>
  {:else if active === "beacon"}
    <VimController panel="beacon" on:action={onBeaconVimAction as unknown as (e: Event) => void}>
      <BeaconChatPanel />
    </VimController>
  {:else if active === "library"}
    <VimController panel="library" on:action={onLibraryVimAction as unknown as (e: Event) => void}>
      <LibraryPanel />
    </VimController>
  {:else if active === "library-search"}
    <LibrarySearchPanel />
  {:else if active === "search"}
    <BeaconSearchPanel />
  {:else if active === "pii"}
    <BeaconPiiPanel />
  {:else if active === "citations"}
    <BeaconCitationsPanel />
  {:else if active === "study"}
    <BeaconStudyPanel />
  {:else if active === "glossary"}
    <BeaconGlossaryPanel />
  {:else if active === "voice"}
    <BeaconVoicePanel />
  {:else if active === "merge"}
    <MergePanel />
  {:else if active === "interleave"}
    <InterleavePanel />
  {:else if active === "split"}
    <SplitPanel />
  {:else if active === "split-chapter"}
    <SplitPatternPanel />
  {:else if active === "pages"}
    <PagesVisualPanel />
  {:else if active === "pages-list"}
    <PagesListPanel />
  {:else if active === "edit-text"}
    <EditTextPanel />
  {:else if active === "compress"}
    <CompressPanel />
  {:else if active === "extract"}
    <ExtractPanel />
  {:else if active === "encrypt"}
    <EncryptPanel />
  {:else if active === "watermark"}
    <WatermarkPanel />
  {:else if active === "convert"}
    <ConvertPanel />
  {:else if active === "metadata"}
    <MetadataPanel />
  {:else if active === "numbers"}
    <PageNumbersPanel />
  {:else if active === "sign"}
    <SignPanel />
  {:else if active === "loom"}
    <LoomPanel />
  {:else if active === "crop"}
    <CropPanel />
  {:else if active === "rotate"}
    <RotatePanel />
  {:else if active === "images"}
    <ImagesPanel />
  {:else if active === "blank-pages"}
    <BlankPagesPanel />
  {:else if active === "insert"}
    <InsertPanel />
  {:else if active === "headerfooter"}
    <HeaderFooterPanel />
  {:else if active === "bates"}
    <BatesPanel />
  {:else if active === "stamp"}
    <LegalStampPanel />
  {:else if active === "signet"}
    <SignetPanel />
  {:else if active === "signet-batch"}
    <SignetBatchPanel />
  {:else if active === "redact"}
    <RedactPanel />
  {:else if active === "veil"}
    <VeilPanel />
  {:else if active === "compact"}
    <CompactPanel />
  {:else if active === "streamline"}
    <StreamlinePanel />
  {:else if active === "reflow"}
    <ReflowPanel />
  {:else if active === "tabulate"}
    <TabulatePanel />
  {:else if active === "mdexport"}
    <MarkdownExportPanel />
  {:else if active === "bind"}
    <BindPanel />
  {:else if active === "autoredact"}
    <AutoRedactPanel />
  {:else if active === "nup"}
    <NupPanel />
  {:else if active === "booklet"}
    <BookletPanel />
  {:else if active === "resize"}
    <ResizePanel />
  {:else if active === "attachments"}
    <AttachmentsPanel />
  {:else if active === "extract-images"}
    <ExtractImagesPanel />
  {:else if active === "invert"}
    <InvertPanel />
  {:else if active === "markdown"}
    <MarkdownPanel />
  {:else if active === "grayscale"}
    <GrayscalePanel />
  {:else if active === "labels"}
    <PageLabelsPanel />
  {:else if active === "flatten"}
    <FlattenPanel />
  {:else if active === "sanitize"}
    <SanitizePanel />
  {:else if active === "repair"}
    <RepairPanel />
  {:else if active === "ocr"}
    <OcrPanel />
  {:else if active === "tables"}
    <TablesPanel />
  {:else if active === "diff"}
    <DiffPanel />
  {:else if active === "diff3"}
    <Diff3Panel />
  {:else if active === "stack"}
    <StackPanel />
  {:else if active === "bedrock"}
    <BedrockPanel />
  {:else if active === "press"}
    <PressPanel />
  {:else if active === "forms"}
    <QuillHubPanel />
  {:else if active === "quill-batch"}
    <QuillBatchPanel />
  {:else if active === "quill-designer"}
    <QuillDesignerPanel />
  {:else if active === "quill-autodetect"}
    <QuillAutodetectPanel />
  {:else if active === "atelier"}
    <AtelierPanel />
  {:else if active === "hopper"}
    <HopperPanel />
  {:else if active === "loupe"}
    <LoupePanel />
  {:else if active === "slides"}
    <SlidesPanel />
  {:else if active === "theater"}
    <TheaterPanel />
  {:else if active === "settings"}
    <SettingsPanel />
  {:else if active === "plugins"}
    <PluginsPanel />
  {:else if active === "keymap"}
    <KeymapPanel />
  {/if}
</main>

<CommandPalette
  bind:open={paletteOpen}
  panels={features}
  activePanel={active}
  onClose={() => (paletteOpen = false)}
  onSelectPanel={(id) => {
    active = id;
    paletteOpen = false;
  }}
  onOpenRecent={(file, opts) => {
    paletteOpen = false;
    requestOpenRecent(file, opts);
  }}
  onShowShortcuts={() => {
    paletteOpen = false;
    shortcutsOpen = true;
  }}
/>

<ShortcutsOverlay bind:open={shortcutsOpen} onClose={() => (shortcutsOpen = false)} />

<VimIndicator />

{/if}

<style>
  .sidebar {
    width: var(--sidebar-w);
    background: var(--bg-2);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 14px 10px;
    flex-shrink: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px 20px;
  }
  .logo-mark {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    filter: drop-shadow(0 2px 6px rgba(245, 179, 43, 0.35));
  }
  .brand-name {
    font-weight: 800;
    font-size: 16px;
    letter-spacing: -0.2px;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    overflow-y: auto;
    padding-bottom: 8px;
  }

  /* Section labels for the grouped nav — quiet, uppercase, airy. */
  .nav-group-label {
    margin: 16px 10px 6px;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.12em;
    color: var(--text-3);
  }
  .nav-group-label:first-child {
    margin-top: 2px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-2);
    padding: 6px 10px;
    border-radius: var(--r-sm);
    font-size: 13px;
    position: relative;
    transition: background 0.12s ease, color 0.12s ease;
  }
  .nav-item:hover:not(:disabled) {
    background: var(--bg-3);
    color: var(--text);
  }
  .nav-item.active {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--text);
    font-weight: 600;
  }
  /* Accent rail on the active item — the "you are here" cue. */
  .nav-item.active::before {
    content: "";
    position: absolute;
    inset-inline-start: -11px;
    top: 6px;
    bottom: 6px;
    width: 3px;
    border-radius: 3px;
    background: var(--accent);
  }
  .nav-item.locked {
    opacity: 0.55;
  }
  .nav-icon {
    width: 24px;
    height: 24px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    text-align: center;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    border-radius: 7px;
    flex-shrink: 0;
    transition: background 0.12s ease;
  }
  .nav-item.active .nav-icon {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }
  .nav-label {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    font-size: 9px;
    text-transform: uppercase;
    color: var(--text-3);
    background: var(--bg);
    padding: 2px 5px;
    border-radius: 4px;
    letter-spacing: 0.5px;
  }

  /* ---------- Cabinet (v1.1.0) — detach button ---------- */
  .nav-row {
    display: flex;
    align-items: stretch;
    gap: 4px;
    position: relative;
  }
  .nav-row > .nav-item {
    flex: 1;
    min-width: 0;
  }
  .detach-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: 26px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-3);
    font-size: 13px;
    cursor: pointer;
    border-radius: var(--r-sm);
    padding: 0;
    line-height: 1;
    transition:
      background 80ms ease-out,
      color 80ms ease-out,
      border-color 80ms ease-out;
  }
  .detach-btn:hover {
    background: var(--bg);
    color: var(--text);
    border-color: var(--border);
  }
  .detach-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .detach-btn:active {
    transform: translateY(1px);
  }

  .palette-trigger {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--bg);
    color: var(--text-3);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    padding: 8px 10px;
    font-size: 12px;
    margin: 12px 0 8px;
    transition: border-color 0.12s ease, color 0.12s ease, background 0.12s ease;
  }
  .palette-trigger:hover {
    color: var(--text);
    background: var(--bg-3);
    border-color: var(--border-strong);
  }
  .pt-icon {
    color: var(--text-3);
    font-size: 13px;
  }
  .palette-trigger:hover .pt-icon {
    color: var(--accent);
  }
  .pt-label {
    flex: 1;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pt-kbd {
    font-size: 10px;
    font-family: var(--font-mono);
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    padding: 2px 6px;
    border-radius: 5px;
    letter-spacing: 0.5px;
    color: var(--text-2);
    flex-shrink: 0;
  }

  .footer {
    padding: 8px 10px;
    border-top: 1px solid var(--border);
    font-size: 11px;
    color: var(--text-3);
  }

  /* Slice 7: Detached windows submenu. Lives in the sidebar footer and
     only renders when at least one detached window is open. */
  .windows-list {
    margin-bottom: 6px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--border);
  }
  .windows-list h4 {
    margin: 0 0 4px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .window-row {
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 22px;
  }
  .window-focus {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    color: var(--text-2);
    text-align: left;
    padding: 2px 4px;
    font-size: 11px;
    font-family: inherit;
    cursor: pointer;
    border-radius: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .window-focus:hover {
    background: var(--bg-2);
    color: var(--text-1);
  }
  .window-close {
    flex-shrink: 0;
    width: 18px;
    height: 18px;
    background: transparent;
    border: none;
    color: var(--text-3);
    font-size: 13px;
    line-height: 1;
    cursor: pointer;
    border-radius: 3px;
    padding: 0;
  }
  .window-close:hover {
    background: var(--bg-2);
    color: var(--text-1);
  }

  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 28px 36px 36px;
    min-height: 0;
    align-items: stretch;
  }
  /* Centre the content stream once the viewport gets wide (fullscreen).
     Each panel caps its own readable width; the wrapper just keeps it
     pinned to the horizontal middle so the layout doesn't drift left. */
  .content > :global(*) {
    width: 100%;
    max-width: 1100px;
    margin-left: auto;
    margin-right: auto;
  }

  .meta-row {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 4px 0;
    border-top: 1px solid var(--border);
    margin-top: 8px;
  }
  .meta-btn {
    width: 28px;
    height: 28px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-2);
    border-radius: var(--r-sm);
    font-size: 14px;
    cursor: pointer;
  }
  .meta-btn:hover { background: var(--bg-3); color: var(--text); }
  .meta-btn.active {
    background: var(--bg-3);
    color: var(--accent);
    border-color: var(--accent);
  }
  .meta-row .version {
    margin-left: auto;
    font-size: 10px;
    color: var(--text-3);
    letter-spacing: 0.4px;
  }

  /* ---------- Tab strip (Reader only) ---------- */
  .tabstrip {
    display: flex;
    align-items: stretch;
    gap: 2px;
    margin: -8px -8px 12px;
    padding: 0 2px;
    border-bottom: 1px solid var(--border);
    overflow-x: auto;
    flex-shrink: 0;
    scrollbar-width: thin;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: 1px solid transparent;
    border-bottom: none;
    border-top-left-radius: 8px;
    border-top-right-radius: 8px;
    margin-bottom: -1px;
    max-width: 240px;
    min-width: 120px;
    position: relative;
    transition: background 0.12s ease;
  }
  .tab:hover {
    background: var(--bg-3);
  }
  .tab.active {
    background: var(--bg);
    border-color: var(--border);
    z-index: 1;
  }
  /* Accent underline on the active tab — ties the strip to the sidebar rail. */
  .tab.active::after {
    content: "";
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 5px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  .tab-label {
    flex: 1;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    background: transparent;
    border: none;
    padding: 6px 4px 7px 10px;
    font-size: 12px;
    color: var(--text-2);
    cursor: pointer;
    min-width: 0;
  }
  .tab:hover .tab-label,
  .tab.active .tab-label {
    color: var(--text);
  }
  .tab-icon {
    color: var(--accent);
    opacity: 0.9;
    font-size: 11px;
    flex-shrink: 0;
  }
  .tab-title {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }
  .tab-close {
    background: transparent;
    border: none;
    color: var(--text-3);
    font-size: 14px;
    line-height: 1;
    padding: 2px 6px;
    margin-right: 4px;
    border-radius: 3px;
    cursor: pointer;
    flex-shrink: 0;
  }
  .tab-close:hover {
    background: var(--bg-3);
    color: var(--text);
  }
  .tab.active .tab-close:hover {
    background: var(--bg-2);
  }
  .tab-new {
    background: transparent;
    border: none;
    color: var(--text-3);
    font-size: 16px;
    line-height: 1;
    padding: 0 10px;
    margin-left: 2px;
    cursor: pointer;
    align-self: center;
    border-radius: 4px;
  }
  .tab-new:hover {
    background: var(--bg-3);
    color: var(--text);
  }

  /* ---------- Reader stack ---------- */
  /* All tabs are mounted; only the active one is displayed. Keeps pdfjs
     viewer state alive across switches. */
  .reader-stack {
    flex: 1;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
  }
  .reader-slot {
    display: none;
    flex: 1;
    min-height: 0;
    flex-direction: column;
  }
  .reader-slot.active {
    display: flex;
  }

  /* Cabinet — detached-mode panel container (rare unsupported-panel case). */
  .detached-unsupported {
    padding: 24px;
    color: var(--fg-2, #8a8e94);
    font-size: 13px;
    line-height: 1.5;
  }
  .detached-unsupported code {
    background: var(--bg-1, #14161a);
    padding: 1px 6px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 12px;
  }
  .detached-unsupported .hint {
    margin-top: 8px;
    opacity: 0.7;
  }
</style>
