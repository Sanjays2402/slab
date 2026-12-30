// One line icon per tool, shared by the sidebar, the Toolbox and the command
// palette. Icons are Lucide (ISC licence), imported one by one so only the
// ones listed here end up in the app.
import type { Component } from "svelte";
import Accessibility from "@lucide/svelte/icons/accessibility";
import Archive from "@lucide/svelte/icons/archive";
import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
import AudioLines from "@lucide/svelte/icons/audio-lines";
import BadgeCheck from "@lucide/svelte/icons/badge-check";
import BookA from "@lucide/svelte/icons/book-a";
import BookCopy from "@lucide/svelte/icons/book-copy";
import BookMarked from "@lucide/svelte/icons/book-marked";
import BookOpen from "@lucide/svelte/icons/book-open";
import BrushCleaning from "@lucide/svelte/icons/brush-cleaning";
import Columns2 from "@lucide/svelte/icons/columns-2";
import Combine from "@lucide/svelte/icons/combine";
import Contrast from "@lucide/svelte/icons/contrast";
import Crop from "@lucide/svelte/icons/crop";
import Diff from "@lucide/svelte/icons/diff";
import Droplets from "@lucide/svelte/icons/droplets";
import Eraser from "@lucide/svelte/icons/eraser";
import EyeOff from "@lucide/svelte/icons/eye-off";
import FileCode from "@lucide/svelte/icons/file-code";
import FileDown from "@lucide/svelte/icons/file-down";
import FileImage from "@lucide/svelte/icons/file-image";
import FilePlus2 from "@lucide/svelte/icons/file-plus-2";
import Files from "@lucide/svelte/icons/files";
import FileSpreadsheet from "@lucide/svelte/icons/file-spreadsheet";
import FileStack from "@lucide/svelte/icons/file-stack";
import FileText from "@lucide/svelte/icons/file-text";
import FileType from "@lucide/svelte/icons/file-type";
import FileX from "@lucide/svelte/icons/file-x";
import FolderSync from "@lucide/svelte/icons/folder-sync";
import Gavel from "@lucide/svelte/icons/gavel";
import GitCompare from "@lucide/svelte/icons/git-compare";
import GraduationCap from "@lucide/svelte/icons/graduation-cap";
import Grid2x2 from "@lucide/svelte/icons/grid-2x2";
import Grip from "@lucide/svelte/icons/grip";
import Hash from "@lucide/svelte/icons/hash";
import Images from "@lucide/svelte/icons/images";
import Info from "@lucide/svelte/icons/info";
import Keyboard from "@lucide/svelte/icons/keyboard";
import Layers2 from "@lucide/svelte/icons/layers-2";
import LayoutGrid from "@lucide/svelte/icons/layout-grid";
import Library from "@lucide/svelte/icons/library";
import List from "@lucide/svelte/icons/list";
import Lock from "@lucide/svelte/icons/lock";
import Microscope from "@lucide/svelte/icons/microscope";
import Moon from "@lucide/svelte/icons/moon";
import Package from "@lucide/svelte/icons/package";
import PanelTop from "@lucide/svelte/icons/panel-top";
import Paperclip from "@lucide/svelte/icons/paperclip";
import PencilRuler from "@lucide/svelte/icons/pencil-ruler";
import Presentation from "@lucide/svelte/icons/presentation";
import Printer from "@lucide/svelte/icons/printer";
import Puzzle from "@lucide/svelte/icons/puzzle";
import Quote from "@lucide/svelte/icons/quote";
import RotateCw from "@lucide/svelte/icons/rotate-cw";
import Scaling from "@lucide/svelte/icons/scaling";
import ScanSearch from "@lucide/svelte/icons/scan-search";
import ScanText from "@lucide/svelte/icons/scan-text";
import Scissors from "@lucide/svelte/icons/scissors";
import Search from "@lucide/svelte/icons/search";
import Settings from "@lucide/svelte/icons/settings";
import Shield from "@lucide/svelte/icons/shield";
import ShieldAlert from "@lucide/svelte/icons/shield-alert";
import Signature from "@lucide/svelte/icons/signature";
import Sparkles from "@lucide/svelte/icons/sparkles";
import Split from "@lucide/svelte/icons/split";
import SquareSplitHorizontal from "@lucide/svelte/icons/square-split-horizontal";
import SquarePen from "@lucide/svelte/icons/square-pen";
import Stamp from "@lucide/svelte/icons/stamp";
import Table from "@lucide/svelte/icons/table";
import Tags from "@lucide/svelte/icons/tags";
import Theater from "@lucide/svelte/icons/theater";
import Type from "@lucide/svelte/icons/type";
import WandSparkles from "@lucide/svelte/icons/wand-sparkles";
import Workflow from "@lucide/svelte/icons/workflow";
import Wrench from "@lucide/svelte/icons/wrench";
import Zap from "@lucide/svelte/icons/zap";

export const toolIcons: Record<string, Component<any>> = {
  toolbox: LayoutGrid,
  reader: BookOpen,
  library: Library,
  "library-search": Search,
  beacon: Sparkles,
  search: ScanSearch,
  pii: ShieldAlert,
  citations: Quote,
  study: GraduationCap,
  glossary: BookA,
  voice: AudioLines,
  merge: Combine,
  interleave: ArrowDownUp,
  split: Split,
  "split-chapter": Scissors,
  spreads: SquareSplitHorizontal,
  pages: Grip,
  "pages-list": List,
  insert: FilePlus2,
  bind: BookMarked,
  nup: Grid2x2,
  booklet: BookCopy,
  "edit-text": Type,
  watermark: Droplets,
  metadata: Info,
  numbers: Hash,
  loom: Accessibility,
  crop: Crop,
  rotate: RotateCw,
  "blank-pages": FileX,
  headerfooter: PanelTop,
  bates: Gavel,
  stamp: Stamp,
  redact: Eraser,
  veil: Shield,
  compact: Package,
  streamline: Zap,
  autoredact: EyeOff,
  resize: Scaling,
  grayscale: Contrast,
  invert: Moon,
  labels: Tags,
  flatten: Layers2,
  sanitize: BrushCleaning,
  repair: Wrench,
  compress: FileDown,
  extract: FileText,
  "extract-images": Images,
  attachments: Paperclip,
  convert: ArrowLeftRight,
  images: FileImage,
  reflow: FileType,
  tabulate: FileSpreadsheet,
  mdexport: FileCode,
  markdown: FileText,
  ocr: ScanText,
  tables: Table,
  bedrock: Archive,
  press: Printer,
  encrypt: Lock,
  sign: Signature,
  signet: BadgeCheck,
  "signet-batch": Files,
  forms: SquarePen,
  "quill-batch": FileStack,
  "quill-designer": PencilRuler,
  "quill-autodetect": WandSparkles,
  atelier: Workflow,
  hopper: FolderSync,
  loupe: Microscope,
  diff: Diff,
  diff3: GitCompare,
  stack: Columns2,
  slides: Presentation,
  theater: Theater,
  // Shell
  settings: Settings,
  plugins: Puzzle,
  keymap: Keyboard,
  // Shared
  "choose-file": FilePlus2,
};
