// Run with: pnpm test:unit
import assert from "node:assert/strict";
import { unwrapCmd } from "./invoke";

assert.equal(unwrapCmd<number>({ kind: "ok", value: 3 }), 3);
assert.equal(unwrapCmd({ kind: "ok", value: null }), null);
assert.throws(
  () => unwrapCmd({ kind: "err", message: "wrong password" }),
  (e) => e === "wrong password",
);
// Not an envelope: returned as-is.
assert.equal(unwrapCmd("plain"), "plain");
assert.deepEqual(unwrapCmd({ kind: "always" }), { kind: "always" });
console.log("invoke: ok");
