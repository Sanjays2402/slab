import assert from "node:assert/strict";
import { keys } from "./platform";

assert.equal(keys("⌘K", false), "Ctrl+K");
assert.equal(keys("Search (⇧⌘F)", false), "Search (Ctrl+Shift+F)");
assert.equal(keys("⌘⇧F", false), "Ctrl+Shift+F");
assert.equal(keys("⌘", false), "Ctrl");
assert.equal(keys("Zoom in (⌘+)", false), "Zoom in (Ctrl++)");
assert.equal(keys("Search (⇧⌘F)", true), "Search (⇧⌘F)");
assert.equal(keys("No shortcut", false), "No shortcut");
console.log("ok: shortcut labels");
