import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { features, NAV_GROUPS } from "./features";
import { CATEGORIES, TOOL_CARDS, searchTools } from "./toolbox";

const ids = features.map((f) => f.id);
assert.equal(new Set(ids).size, ids.length, "tool ids are unique");
assert.deepEqual(
  TOOL_CARDS.map((c) => c.id).sort(),
  ids.filter((id) => id !== "toolbox").sort(),
  "the Toolbox lists every tool exactly once",
);
for (const f of features) assert.ok((NAV_GROUPS as readonly string[]).includes(f.group), `${f.id} has a sidebar section`);
for (const c of TOOL_CARDS) assert.ok(CATEGORIES.some((k) => k.id === c.cat), `${c.id} has a category`);

const icons = readFileSync("src/lib/toolIcons.ts", "utf8");
for (const id of ids) assert.match(icons, new RegExp(`^  "?${id}"?: \\w+,$`, "m"), `${id} has an icon`);

assert.equal(searchTools("word")[0].id, "reflow");
assert.equal(searchTools("merge")[0].id, "merge");
assert.ok(searchTools("excel table").some((c) => c.id === "tabulate"));
assert.equal(searchTools("zzz").length, 0);
assert.equal(searchTools("  ").length, TOOL_CARDS.length);
console.log("ok: the Toolbox covers every tool");
