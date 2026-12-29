// Drag to reorder on Windows.
//
// To receive files dropped from the desktop, Tauri replaces the webview's own
// drag handling, and on Windows that also switches off HTML drag and drop
// inside the page. This follows the pointer instead and sends the same events
// to `draggable` elements, so lists written against the HTML API keep working.

const THRESHOLD = 6;

export function installDragShim(doc: Document = document): () => void {
  let source: Element | null = null;
  let over: Element | null = null;
  let data: DataTransfer | null = null;
  let droppable = false;
  let startX = 0;
  let startY = 0;

  const send = (el: Element, type: string, at: PointerEvent, related: Element | null = null) =>
    // dispatchEvent returns false when a handler called preventDefault().
    !el.dispatchEvent(
      new DragEvent(type, {
        bubbles: true,
        cancelable: true,
        composed: true,
        clientX: at.clientX,
        clientY: at.clientY,
        altKey: at.altKey,
        ctrlKey: at.ctrlKey,
        shiftKey: at.shiftKey,
        relatedTarget: related,
        dataTransfer: data,
      }),
    );

  const reset = () => {
    source = over = data = null;
    droppable = false;
    doc.documentElement.classList.remove("dragging-item");
  };

  const down = (e: PointerEvent) => {
    reset();
    const target = e.target as Element | null;
    if (e.button !== 0 || !target?.closest || target.closest("input, textarea, select")) return;
    source = target.closest('[draggable="true"]');
    startX = e.clientX;
    startY = e.clientY;
  };

  const move = (e: PointerEvent) => {
    if (!source) return;
    if (!data) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) < THRESHOLD) return;
      data = new DataTransfer();
      if (send(source, "dragstart", e)) return reset();
      doc.documentElement.classList.add("dragging-item");
    }
    const el = doc.elementFromPoint(e.clientX, e.clientY);
    if (el !== over) {
      const left = over;
      over = el;
      if (el) send(el, "dragenter", e, left);
      if (left) send(left, "dragleave", e, el);
    }
    droppable = el ? send(el, "dragover", e) : false;
  };

  const end = (e: PointerEvent) => {
    if (!source || !data) return reset();
    const [from, to] = [source, over];
    if (e.type === "pointerup" && droppable && to) send(to, "drop", e);
    send(from, "dragend", e);
    reset();
    // The mouse button was held for a drag, so its release is not a click.
    const swallow = (c: Event) => {
      c.preventDefault();
      c.stopImmediatePropagation();
    };
    doc.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => doc.removeEventListener("click", swallow, { capture: true }), 0);
  };

  const native = (e: DragEvent) => {
    if (e.isTrusted) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  };

  const o = { capture: true };
  doc.addEventListener("pointerdown", down, o);
  doc.addEventListener("pointermove", move, o);
  doc.addEventListener("pointerup", end, o);
  doc.addEventListener("pointercancel", end, o);
  doc.addEventListener("dragstart", native, o);
  return () => {
    doc.removeEventListener("pointerdown", down, o);
    doc.removeEventListener("pointermove", move, o);
    doc.removeEventListener("pointerup", end, o);
    doc.removeEventListener("pointercancel", end, o);
    doc.removeEventListener("dragstart", native, o);
  };
}
