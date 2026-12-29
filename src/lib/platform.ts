// Which desktop is this, and how should shortcuts read on it?

const agent =
  typeof navigator === "undefined" ? "" : navigator.platform || navigator.userAgent || "";

export const IS_MAC = /Mac|iPhone|iPad|iPod/.test(agent);
export const IS_WINDOWS = /^Win|Windows/.test(agent);

const NAMES: [string, string][] = [
  ["⌘", "Ctrl"],
  ["⌃", "Ctrl"],
  ["⌥", "Alt"],
  ["⇧", "Shift"],
];

/** Shortcut hints are written with Mac symbols ("⇧⌘F"). Everywhere else they
 *  read as "Ctrl+Shift+F". Text around the shortcut is left alone. */
export function keys(text: string, mac: boolean = IS_MAC): string {
  if (mac) return text;
  return text.replace(/[⌘⌃⌥⇧]+(?=(\S)?)/g, (run, next: string | undefined) => {
    const names = [...new Set(NAMES.filter(([s]) => run.includes(s)).map(([, n]) => n))];
    return names.join("+") + (next && !"/)".includes(next) ? "+" : "");
  });
}
