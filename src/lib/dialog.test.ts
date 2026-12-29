import assert from "node:assert/strict";
import { acceptDropped } from "./dialog";

const pdf = { filters: [{ name: "PDF", extensions: ["pdf"] }] };
assert.equal(acceptDropped(["C:\\in\\a.PDF"], pdf), "C:\\in\\a.PDF", "extension case is ignored");
assert.equal(acceptDropped(["/in/a.txt"], pdf), null, "other file types are refused");
assert.equal(acceptDropped(["/in/a.txt", "/in/b.pdf"], pdf), "/in/b.pdf", "the first match wins");
assert.deepEqual(
  acceptDropped(["/in/a.pdf", "/in/x.txt", "/in/b.pdf"], { ...pdf, multiple: true }),
  ["/in/a.pdf", "/in/b.pdf"],
  "multi-file pickers get every match in order",
);
assert.equal(acceptDropped(["/in.pdf/readme"], pdf), null, "a folder name is not an extension");
assert.equal(acceptDropped(["/in/anything"]), "/in/anything", "no filter accepts all files");
console.log("ok: dropped files are matched to the picker");
