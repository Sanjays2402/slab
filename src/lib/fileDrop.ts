// Dropping a file from the desktop onto a tool.
//
// The webview does not expose dropped paths to the page's own drop events, so
// the app listens to Tauri's event, finds the tool's file button under (or
// nearest to) the pointer, and presses it with the dropped file as the answer.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { answerPickerWith } from "$lib/dialog";
import { notify } from "$lib/notify";

const ZONES = "[data-file-drop], .dropzone, .file-card, .path-row, .input-row";
const HOVER = "file-drop-target";

function buttonIn(zone: Element): HTMLButtonElement | null {
  const button =
    zone instanceof HTMLButtonElement ? zone : zone.querySelector<HTMLButtonElement>("button");
  // "Save as…" rows look alike but choose an output, not an input.
  if (!button || button.disabled || button.offsetParent === null || /save/i.test(button.textContent ?? "")) {
    return null;
  }
  return button;
}

function zoneAt(root: ParentNode, x: number, y: number): Element | null {
  const under = document.elementFromPoint(x, y)?.closest(ZONES);
  if (under && root.contains(under) && buttonIn(under)) return under;
  return [...root.querySelectorAll(ZONES)].find(buttonIn) ?? null;
}

/** Give a tool a file as if it had been dropped on it. Some tools need a
 *  moment before their button works, so this waits for up to eight seconds,
 *  or until `stillWanted` says the person has moved on. */
export async function giveFile(
  root: ParentNode,
  path: string,
  stillWanted: () => boolean,
): Promise<boolean> {
  for (let tries = 0; tries < 160 && stillWanted(); tries++) {
    const button = [...root.querySelectorAll(ZONES)].map(buttonIn).find(Boolean);
    if (button) {
      answerPickerWith([path], () => button.click(), () => notify.info("This tool can't open that file."));
      return true;
    }
    await new Promise((done) => setTimeout(done, 50));
  }
  return false;
}

/** `openInReader` handles drops on screens that have no file button. */
export async function watchFileDrops(
  screen: () => { root: Element | null; opensInReader: boolean },
  openInReader: (path: string) => void,
): Promise<() => void> {
  let lit: Element | null = null;
  const light = (zone: Element | null) => {
    if (zone === lit) return;
    lit?.classList.remove(HOVER);
    zone?.classList.add(HOVER);
    lit = zone;
  };
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") return light(null);
    const { root, opensInReader } = screen();
    const x = payload.position.x / window.devicePixelRatio;
    const y = payload.position.y / window.devicePixelRatio;
    const zone = root && !opensInReader ? zoneAt(root, x, y) : null;
    if (payload.type !== "drop") return light(opensInReader ? root : zone);
    light(null);
    if (payload.paths.length === 0) return;
    const button = zone && buttonIn(zone);
    if (button) {
      answerPickerWith(payload.paths, () => button.click(), () =>
        notify.info("This tool can't open that type of file."),
      );
      return;
    }
    const pdfs = payload.paths.filter((p) => /\.pdf$/i.test(p));
    const list = opensInReader && pdfs.length === 0 ? payload.paths.slice(0, 1) : pdfs;
    list.forEach(openInReader);
  });
}
