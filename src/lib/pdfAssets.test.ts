import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// A getDocument call without pdfAssets draws fax and JPEG 2000 scans blank.
const src = fileURLToPath(new URL("..", import.meta.url));
let calls = 0;
for (const name of readdirSync(src, { recursive: true, encoding: "utf8" })) {
  if (!/\.(svelte|ts)$/.test(name) || /\.test\.ts$/.test(name)) continue;
  const text = readFileSync(join(src, name), "utf8");
  for (const match of text.matchAll(/getDocument\(([^)]*)/g)) {
    // Ignore prose such as "getDocument()".
    if (!match[1].trim()) continue;
    calls++;
    assert.match(match[1], /\.\.\.pdfAssets\b/, `${name}: getDocument needs ...pdfAssets`);
  }
}
assert.ok(calls >= 9, `expected the known pdf.js loads, found ${calls}`);
