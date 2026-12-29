// The app, the README and the docs describe Slab only, and never name or compare
// themselves with other companies' products. The names are stored as hashes so
// that this file doesn't list them either.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const NAMES = new Set([
  "01d734ab586006f7",
  "07666505c2779eef",
  "07e9d76d8ced2981",
  "0e24308edcd40119",
  "0efc7ad87e828dc8",
  "155e607825187242",
  "15d30b122b0c50cb",
  "15d6af39d0223a05",
  "1acb4ff7d8884098",
  "1eb803eef75dcad0",
  "24415532349ddf70",
  "2690aa4ee8591c31",
  "2a7a1cb84c8691da",
  "2b4179ddaa3e5bf6",
  "2be2c358304866be",
  "2bf7cf76a6c689d7",
  "2bfe8d93f02249b3",
  "31f61ed3e6e210c5",
  "3730d4ecb1d9cb50",
  "3b52d97f0c96e295",
  "4205501b2d802fd4",
  "45a5228a1dff9cf9",
  "4e2295dd929e424a",
  "5319085cc20962db",
  "5b79d0d574eedd09",
  "60965168ce762e94",
  "69bf3575281a970f",
  "6a1492e15aff00ff",
  "750ee68edac197f4",
  "75170593d559f227",
  "77fe460fd5b42382",
  "7abdcc4cf6e07278",
  "7d452887e90ad7e1",
  "8ae56be495a96f1f",
  "8b5f99aa02ce7b14",
  "8b77065060d98eaa",
  "8c3908175a49e353",
  "8c62a63b5cb29d0b",
  "913be13c30e6bb4e",
  "983d9de751b1ceb3",
  "995945426cf67659",
  "9cfdc719f125bfd2",
  "9d053755e078005e",
  "9e100ed23c5ecd55",
  "9fed30b374547f5b",
  "a028936d91b82b28",
  "b48c6f284eb2807d",
  "bd4bdbe846085acf",
  "c600edf6ce0739a9",
  "cb40cae55b5cae19",
  "cef9ac934fa8514b",
  "cfec4737d8618e32",
  "d0cb79002de0e418",
  "d1becb704260e7a2",
  "d1ce1002a1bac8e9",
  "d31dca266795ad52",
  "d5986d8e34fe3903",
  "e1297ee687b3af07",
  "e3aa0c88475b4892",
  "e4db53b8cd05f864",
  "ee9021c84f33366b",
]);

// Identifiers fixed by the PDF and XMP standards, or by macOS. Files and signatures stop
// working without them, and nobody sees them on screen.
const STANDARD = [/https?:\/\/ns\.[a-z]+\.com\/(xap|pdf)\/[\w./]*/g, /"[a-z]+:ns:meta\/\\?"/g, /\/?\b[A-Z][a-z]+\.PPKLite\b/g, /\bcom\.[a-z]+\.pdf\b/g];
// Reads the producer name inside a PDF to tell slides from documents.
const DETECTOR = join("src-tauri", "src", "pdf", "slides.rs");

const id = (name: string) => createHash("sha256").update(name).digest("hex").slice(0, 16);

function named(text: string): string[] {
  const plain = STANDARD.reduce((t, re) => t.replace(re, " "), text);
  const words = plain.toLowerCase().match(/[a-z0-9]+/g) ?? [];
  return words.flatMap((w, i) => [w, `${w} ${words[i + 1] ?? ""}`]).filter((n) => NAMES.has(id(n)));
}

const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory()
      ? files(join(dir, e.name))
      : /\.(svelte|ts|css|html|json|rs|md)$/.test(e.name)
        ? [join(dir, e.name)]
        : [],
  );

const found = ["README.md", "CHANGELOG.md", ...files("docs"), ...files("src"), ...files(join("src-tauri", "src")), ...files(join("src-tauri", "resources"))]
  .filter((file) => file !== DETECTOR)
  .flatMap((file) =>
    readFileSync(file, "utf8")
      .split("\n")
      .flatMap((line, i) => named(line).map((n) => `${file}:${i + 1}: ${n}`)),
  );

assert.deepEqual(found, [], "no other products are named");
console.log("ok: the app, README and docs name no other products");
