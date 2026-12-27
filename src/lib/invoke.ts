// Call a Slab command and get its value.
//
// Most commands answer with a `CmdResult` envelope:
//   { kind: "ok", value }  |  { kind: "err", message }
// Tauri's `invoke` resolves for both, so reading its result directly treats a
// failure as success. `invokeCmd` returns the value and throws the message.
// Commands that don't use the envelope pass through unchanged.

import { invoke, type InvokeArgs } from "@tauri-apps/api/core";

export function unwrapCmd<T>(result: unknown): T {
  if (result !== null && typeof result === "object" && "kind" in result) {
    const r = result as { kind: unknown; value?: unknown; message?: unknown };
    if (r.kind === "ok" && "value" in r) return r.value as T;
    // Thrown as a plain string, matching how Tauri rejects.
    if (r.kind === "err" && typeof r.message === "string") throw r.message;
  }
  return result as T;
}

export async function invokeCmd<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  return unwrapCmd<T>(await invoke<unknown>(cmd, args));
}
