// A CSS variable that is used but never defined silently falls back to
// whatever colour was typed next to it, which ignores the chosen theme. That
// once left ten screens with white boxes and unreadable text in dark mode.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : /\.(svelte|css)$/.test(e.name) ? [join(dir, e.name)] : [],
  );
const defined = (css: string) =>
  new Set([...css.matchAll(/(?:style:)?(--[\w-]+)\s*[:=]/g)].map((m) => m[1]));

const shared = defined(readFileSync("src/app.css", "utf8"));
const missing: string[] = [];
for (const file of files("src")) {
  const css = readFileSync(file, "utf8");
  const own = defined(css);
  for (const [, name] of css.matchAll(/var\(\s*(--[\w-]+)/g)) {
    if (!shared.has(name) && !own.has(name)) missing.push(`${file}: ${name}`);
  }
}
assert.deepEqual([...new Set(missing)], [], "every CSS variable in use is defined");
console.log("ok: every CSS variable in use is defined");
