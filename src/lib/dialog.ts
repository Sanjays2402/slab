// Drop-in replacement for the dialog plugin. It behaves the same, except that
// when a file has just been dropped on a tool, the tool's own "Choose PDF"
// button receives that file instead of opening the picker. That gives every
// tool drag and drop without each one having to know about it.
import { open as nativeOpen, save as nativeSave, type OpenDialogOptions } from "@tauri-apps/plugin-dialog";
import { basename, stripExt } from "$lib/types";

export { save } from "@tauri-apps/plugin-dialog";

/** The dropped files a picker with these options would have accepted. */
export function acceptDropped(
  paths: readonly string[],
  options: OpenDialogOptions = {},
): string | string[] | null {
  const wanted = new Set(
    (options.filters ?? []).flatMap((f) => f.extensions).map((e) => e.replace(/^\./, "").toLowerCase()),
  );
  const fits = paths.filter((p) => {
    const name = p.split(/[\\/]/).pop() ?? "";
    const ext = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
    return wanted.size === 0 || wanted.has("*") || wanted.has(ext);
  });
  if (fits.length === 0) return null;
  return options.multiple ? fits : fits[0];
}

let dropped: string[] | null = null;
let refused: (() => void) | null = null;

/** Run `click` so that the picker it opens receives `paths`. */
export function answerPickerWith(paths: string[], click: () => void, onRefused: () => void): void {
  dropped = paths;
  refused = onRefused;
  click();
  // A button that never opened a picker must not feed a later one.
  setTimeout(() => {
    dropped = null;
    refused = null;
  }, 500);
}

export const open = (async (options: OpenDialogOptions = {}) => {
  if (!dropped || options.directory) return nativeOpen(options);
  const paths = dropped;
  const complain = refused;
  dropped = null;
  refused = null;
  const files = acceptDropped(paths, options);
  if (files === null) complain?.();
  return files;
}) as typeof nativeOpen;

/** Ask where to save the result of working on `input`. Null when cancelled. */
export async function chooseOutput(input: string, suffix: string, ext = "pdf"): Promise<string | null> {
  const stem = input ? stripExt(basename(input)) : "document";
  const output = await nativeSave({
    defaultPath: suffix ? `${stem}-${suffix}.${ext}` : `${stem}.${ext}`,
    filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
  });
  if (typeof output !== "string") return null;
  const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
  if (norm(output) === norm(input)) {
    throw new Error("Choose a new file name, so the original stays as it is.");
  }
  return output;
}
