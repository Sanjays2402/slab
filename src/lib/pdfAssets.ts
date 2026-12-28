// Options every pdf.js `getDocument` call needs.
//
// pdf.js loads its decoders for fax (CCITT), JBIG2 and JPEG 2000 images at run
// time. Without this address it draws those images as blank space, which is how
// many black-and-white scans are stored. vite.config.js copies the files there.

import { base } from "$app/paths";

export const pdfAssets = { wasmUrl: `${base}/pdfjs-wasm/` };
