import assert from "node:assert/strict";
import { RECENT_LIMIT, readList, toggled, used } from "./toolPrefs";

assert.deepEqual(toggled(["merge"], "split"), ["merge", "split"]);
assert.deepEqual(toggled(["merge", "split"], "merge"), ["split"]);
assert.deepEqual(used(["a", "b", "c"], "b"), ["b", "a", "c"], "used again moves to the front");
const many = Array.from({ length: 12 }, (_, i) => `t${i}`).reduce<string[]>((l, id) => used(l, id), []);
assert.equal(many.length, RECENT_LIMIT);
assert.equal(many[0], "t11");
const known = new Set(["merge", "split"]);
assert.deepEqual(readList('["split","gone","split",3,"merge"]', known), ["split", "merge"]);
assert.deepEqual(readList("{broken", known), []);
assert.deepEqual(readList('{"a":1}', known), []);
assert.deepEqual(readList(null, known), []);
console.log("ok: favorite and recent tools");
