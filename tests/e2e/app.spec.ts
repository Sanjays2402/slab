import { test, expect } from "@playwright/test";
import { PDFDocument } from "pdf-lib";
import { readFileSync } from "node:fs";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => { if (!localStorage.getItem("slab.ui.config.v1")) localStorage.setItem("slab.ui.config.v1", JSON.stringify({onboarded:true,theme:"dark",accent:"orange",density:"comfortable"})); });
});

test("every desktop navigation panel mounts without uncaught errors", async ({ page }) => {
  const errors: string[]=[]; page.on("pageerror",error=>errors.push(error.message));
  await page.goto("/");
  const buttons=page.locator('nav[aria-label="Primary"] .nav-item');
  await expect(buttons.first()).toBeVisible({timeout:20000});
  const count=await buttons.count(); expect(count).toBeGreaterThan(60);
  for(let i=0;i<count;i++) {
    await buttons.nth(i).click();
    await expect(buttons.nth(i)).toHaveAttribute("aria-current","page");
    await expect(page.locator("main.content")).not.toBeEmpty();
    // The Forms hub intentionally opens a first-visit tour.
    await page.keyboard.press("Escape");
  }
  expect(errors).toEqual([]);
});

test("Glass and accents persist, and Settings works on a narrow window", async ({ page }) => {
  await page.goto("/"); await page.getByRole("button",{name:"Settings",exact:true}).click();
  await page.getByRole("radio",{name:"Glass",exact:true}).click();
  await page.getByRole("radio",{name:"Teal",exact:true}).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme","glass");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-accent","teal");
  await page.getByRole("button",{name:"Settings",exact:true}).click();
  await page.setViewportSize({width:800,height:700});
  expect(await page.locator("main").evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
});

test("Merge rejects malformed ranges before opening the save dialog", async ({ page }) => {
  await page.addInitScript(() => {
    const state=window as unknown as {__TAURI_INTERNALS__: unknown; saveCalls: number};
    state.saveCalls=0;
    state.__TAURI_INTERNALS__={invoke:async (cmd:string) => {
      if(cmd==="plugin:dialog|open") return ["/tmp/first.pdf","/tmp/second.pdf"];
      if(cmd==="plugin:dialog|save") { state.saveCalls++; return null; }
      if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
      if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
      if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
      return null;
    },transformCallback:()=>0,unregisterCallback:()=>{}};
  });
  await page.goto("/"); await page.locator('nav[aria-label="Primary"]').getByRole("button",{name:"Merge",exact:true}).click();
  await page.getByRole("button",{name:/Choose PDFs to merge/}).click();
  for(const value of ["1oops-3","1.5-3",",,","4294967296"]) {
    await page.getByRole("textbox",{name:"Pages to take from first.pdf",exact:true}).fill(value);
    await page.getByRole("button",{name:"Merge 2 PDFs",exact:true}).click();
    await expect(page.locator(".status.err")).toContainText("bad page range");
  }
  expect(await page.evaluate(()=>(window as unknown as {saveCalls:number}).saveCalls)).toBe(0);
});

test("browser samples load, page edits download a valid PDF, and metadata round-trips", async ({ page }) => {
  const errors: string[]=[]; page.on("pageerror",error=>errors.push(error.message));
  await page.goto("/try/pages?sample=employment-offer");
  await expect(page.locator(".thumb img")).toHaveCount(2);
  await expect(page.getByRole("button",{name:"Save as PDF",exact:true})).toBeEnabled();
  await page.locator(".thumb").first().click();
  await page.getByRole("button",{name:"Rotate",exact:false}).click();
  await expect(page.locator(".toolbar .status")).toContainText("Rotated 1");
  const downloadPromise=page.waitForEvent("download");
  await page.getByRole("button",{name:"Save as PDF",exact:true}).click();
  const download=await downloadPromise;
  const doc=await PDFDocument.load(readFileSync((await download.path())!));
  expect(doc.getPageCount()).toBe(2); expect(doc.getPage(0).getRotation().angle).toBe(90);
  await page.goto("/try/metadata?sample=employment-offer");
  await expect(page.getByLabel("Author",{exact:true})).not.toHaveValue("");
  await page.getByLabel("Title",{exact:true}).fill("E2E updated title");
  const metaPromise=page.waitForEvent("download");
  await page.getByRole("button",{name:"Save as new PDF",exact:true}).click();
  const meta=await metaPromise;
  expect((await PDFDocument.load(readFileSync((await meta.path())!))).getTitle()).toBe("E2E updated title");
  expect(errors).toEqual([]);
});

test("Markdown creates a downloadable PDF and every browser navigation link resolves", async ({ page,request }) => {
  await page.goto("/try/markdown");
  await page.getByRole("textbox",{name:"Markdown editor",exact:true}).fill("# End to end\n\nA real PDF, created in the browser.");
  await expect(page.getByRole("button",{name:"Download PDF",exact:false})).toBeEnabled();
  const promise=page.waitForEvent("download"); await page.getByRole("button",{name:"Download PDF",exact:false}).click();
  const download=await promise; expect((await PDFDocument.load(readFileSync((await download.path())!))).getPageCount()).toBeGreaterThan(0);
  for(const link of await page.locator(".try-nav a[href^='/']").evaluateAll(els=>els.map(el=>el.getAttribute("href")!))) {
    expect((await request.get(link)).status(),link).toBe(200);
  }
});


test("OCR validates language and handles save cancellation, success and backend errors", async ({ page }) => {
  await page.addInitScript(() => {
    const state=window as unknown as {__TAURI_INTERNALS__:unknown; ocrCalls:unknown[]; output:string|null; ocrError:boolean};
    state.ocrCalls=[]; state.output=null; state.ocrError=false;
    state.__TAURI_INTERNALS__={invoke:async (cmd:string,args:unknown) => {
      if(cmd==="plugin:dialog|open") return "/tmp/scan.pdf";
      if(cmd==="plugin:dialog|save") return state.output;
      if(cmd==="slab_ocr") { state.ocrCalls.push(args); return state.ocrError ? {kind:"err",message:"Tesseract language not installed"} : {kind:"ok",value:{pages:2}}; }
      if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
      if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
      if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
      return null;
    },transformCallback:()=>0,unregisterCallback:()=>{}};
  });
  await page.goto("/"); await page.locator('nav[aria-label="Primary"]').getByRole("button",{name:"OCR",exact:true}).click();
  await page.getByRole("button",{name:/Choose a scanned PDF/}).click();
  const run=page.getByRole("button",{name:"Create searchable PDF",exact:true});
  await page.getByLabel("OCR language",{exact:true}).fill("../eng"); await expect(run).toBeDisabled();
  await page.getByLabel("OCR language",{exact:true}).fill("eng+fra");
  await run.click(); await expect(run).toBeEnabled();
  expect(await page.evaluate(()=>(window as unknown as {ocrCalls:unknown[]}).ocrCalls)).toEqual([]);
  await page.evaluate(()=>{(window as unknown as {output:string}).output="/tmp/scan.pdf";});
  await run.click(); await expect(page.locator(".status.err")).toContainText("Choose a new output file");
  await page.evaluate(()=>{(window as unknown as {output:string}).output="/tmp/scan-ocr.pdf";});
  await run.click(); await expect(page.locator(".saved-files")).toContainText("1 PDF saved");
  expect(await page.evaluate(()=>(window as unknown as {ocrCalls:unknown[]}).ocrCalls)).toEqual([{input:"/tmp/scan.pdf",output:"/tmp/scan-ocr.pdf",opts:{lang:"eng+fra",dpi:300}}]);
  await page.evaluate(()=>{(window as unknown as {ocrError:boolean}).ocrError=true;});
  await run.click(); await expect(page.locator(".status.err")).toContainText("Tesseract language not installed");
  await expect(page.locator(".saved-files")).toHaveCount(0); await expect(run).toBeEnabled();
});

test("balanced Split previews and submits every page once, with recoverable save cancellation", async ({ page }) => {
  await page.addInitScript(() => {
    const state=window as unknown as {__TAURI_INTERNALS__:unknown; splitCalls:unknown[]; folder:string|null};
    state.splitCalls=[]; state.folder=null;
    state.__TAURI_INTERNALS__={invoke:async (cmd:string,args:any) => {
      if(cmd==="plugin:dialog|open") return args.options.directory ? state.folder : "/tmp/report.pdf";
      if(cmd==="slab_page_count") return {kind:"ok",value:7};
      if(cmd==="slab_split_ranges") { state.splitCalls.push(args); return {kind:"ok",value:["/tmp/output/report-1-1-3.pdf","/tmp/output/report-2-4-5.pdf","/tmp/output/report-3-6-7.pdf"]}; }
      if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
      if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
      if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
      return null;
    },transformCallback:()=>0,unregisterCallback:()=>{}};
  });
  await page.goto("/"); await page.locator('nav[aria-label="Primary"]').getByRole("button",{name:"Split",exact:true}).click();
  await page.getByRole("button",{name:/Choose a PDF/}).click();
  await page.getByLabel("Number of output files",{exact:true}).fill("3");
  await expect(page.locator(".split-preview ol li")).toHaveCount(3);
  await expect(page.locator(".preview-summary")).toContainText("7 of 7 pages");
  const run=page.getByRole("button",{name:"Create 3 PDFs",exact:true});
  await run.click(); await expect(run).toBeEnabled();
  expect(await page.evaluate(()=>(window as unknown as {splitCalls:unknown[]}).splitCalls)).toEqual([]);
  await page.evaluate(()=>{(window as unknown as {folder:string}).folder="/tmp/output";});
  await run.click(); await expect(page.locator(".saved-files")).toContainText("3 PDFs saved");
  expect(await page.evaluate(()=>(window as unknown as {splitCalls:unknown[]}).splitCalls)).toEqual([{input:"/tmp/report.pdf",outDir:"/tmp/output",ranges:[{start:1,end:3},{start:4,end:5},{start:6,end:7}]}]);
  await page.getByLabel("Number of output files",{exact:true}).fill("8");
  await expect(page.getByRole("button",{name:"Split PDF",exact:true})).toBeDisabled();
});

test("browser demo navigation fits mobile screens", async ({ page }) => {
  for(const width of [390,320]) {
    await page.setViewportSize({width,height:800}); await page.goto("/try");
    await expect(page.locator(".try-nav")).toBeVisible();
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),`overflow at ${width}`).toBe(true);
  }
});

for (const total of [7, 6, 1]) {
  test(`odd/even Split previews ${total} pages and handles cancellation, saving and failure`, async ({ page }) => {
    const errors: string[]=[]; page.on("pageerror", error=>errors.push(error.message));
    await page.addInitScript(({ total }) => {
      const state=window as unknown as {__TAURI_INTERNALS__:unknown; parityCalls:unknown[]; folder:string|null; fail:boolean};
      state.parityCalls=[]; state.folder=null; state.fail=false;
      state.__TAURI_INTERNALS__={invoke:async (cmd:string,args:any) => {
        if(cmd==="plugin:dialog|open") return args.options.directory ? state.folder : "/tmp/report.pdf";
        if(cmd==="slab_page_count") return {kind:"ok",value:total};
        if(cmd==="slab_split_odd_even") {
          state.parityCalls.push(args);
          return state.fail ? {kind:"err",message:"Output folder is read-only"} : {kind:"ok",value:total===1 ? ["/tmp/output/report-odd.pdf"] : ["/tmp/output/report-odd.pdf","/tmp/output/report-even.pdf"]};
        }
        if(cmd==="slab_split_ranges") throw new Error("Odd/even mode must use the grouped split command");
        if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
        if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
        if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
        return null;
      },transformCallback:()=>0,unregisterCallback:()=>{}};
    }, { total });
    await page.goto("/");
    await page.locator('nav[aria-label="Primary"]').getByRole("button",{name:"Split",exact:true}).click();
    await page.getByRole("button",{name:/Choose a PDF/}).click();
    const tab=page.getByRole("button",{name:"Odd / even",exact:true});
    await tab.click(); await expect(tab).toHaveAttribute("aria-pressed","true");
    const count=total===1 ? 1 : 2;
    await expect(page.locator(".split-preview ol li")).toHaveCount(count);
    await expect(page.locator(".preview-summary")).toContainText(`${total} of ${total} pages`);
    await expect(page.locator(".split-preview ol li").first()).toContainText(`report-odd.pdf`);
    await expect(page.locator(".split-preview ol li").first()).toContainText(`${Math.ceil(total/2)} page`);
    if(total===7) await expect(page.locator(".split-preview ol li").first()).toContainText("1, 3, …, 7");
    if(total>1) await expect(page.locator(".split-preview ol li").last()).toContainText(`report-even.pdf`);
    const run=page.getByRole("button",{name:`Create ${count} PDF${count===1 ? "" : "s"}`,exact:true});
    await run.click(); await expect(run).toBeEnabled();
    expect(await page.evaluate(()=>(window as unknown as {parityCalls:unknown[]}).parityCalls)).toEqual([]);
    await page.evaluate(()=>{(window as unknown as {folder:string}).folder="/tmp/output";});
    await run.click(); await expect(page.locator(".saved-files")).toContainText(`${count} PDF${count===1 ? "" : "s"} saved`);
    expect(await page.evaluate(()=>(window as unknown as {parityCalls:unknown[]}).parityCalls)).toEqual([{input:"/tmp/report.pdf",outDir:"/tmp/output"}]);
    await page.evaluate(()=>{(window as unknown as {fail:boolean}).fail=true;});
    await run.click(); await expect(page.locator(".status.err")).toContainText("read-only");
    await expect(page.locator(".saved-files")).toHaveCount(0); await expect(run).toBeEnabled();
    await page.setViewportSize({width:800,height:700});
    expect(await page.locator("main.content").evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    expect(errors).toEqual([]);
  });
}

test("the image decoders pdf.js needs are served", async ({ request }) => {
  for (const name of ["jbig2.wasm", "openjpeg.wasm"]) {
    const response = await request.get(`/pdfjs-wasm/${name}`);
    expect((await response.body()).subarray(0, 4), name).toEqual(Buffer.from("\0asm"));
  }
});

test("Toolbox search opens a tool, unfolding its sidebar section", async ({ page }) => {
  await page.goto("/");
  const nav=page.locator('nav[aria-label="Primary"]');
  const section=nav.locator(".nav-group-label").filter({hasText:"Assemble"});
  await expect(section).toHaveAttribute("aria-expanded","true");
  await section.click(); await expect(section).toHaveAttribute("aria-expanded","false");
  await expect(nav.getByRole("button",{name:"Merge",exact:true})).toHaveCount(0);
  await page.reload();
  await expect(section).toHaveAttribute("aria-expanded","false");
  await page.getByRole("searchbox",{name:"Search tools"}).fill("merge");
  await page.keyboard.press("Enter");
  await expect(page.locator("main.content h1")).toHaveText("Merge PDFs");
  await expect(nav.getByRole("button",{name:"Merge",exact:true})).toHaveAttribute("aria-current","page");
});

for(const theme of ["dark","oled","light","white","glass"]) test(`text on every tool screen is readable in the ${theme} theme`, async ({ page }) => {
  test.setTimeout(90000);
  await page.addInitScript(theme=>{
    localStorage.setItem("slab.ui.config.v1",JSON.stringify({onboarded:true,theme,accent:"orange",density:"comfortable"}));
    localStorage.setItem("slab.quill.tour.completed.v1","1");
  },theme);
  await page.emulateMedia({reducedMotion:"reduce"});
  await page.goto("/"); await expect(page.locator("html")).toHaveAttribute("data-theme",theme);
  const buttons=page.locator('nav[aria-label="Primary"] .nav-item'); const problems: string[]=[];
  for(let i=0;i<await buttons.count();i++) {
    await buttons.nth(i).click();
    problems.push(...await page.evaluate(()=>{
      type Rgba=[number,number,number,number];
      const canvas=document.createElement("canvas"); canvas.width=canvas.height=1;
      const ctx=canvas.getContext("2d",{willReadFrequently:true})!;
      const rgba=(css:string):Rgba=>{ ctx.clearRect(0,0,1,1); ctx.fillStyle=css; ctx.fillRect(0,0,1,1); const d=ctx.getImageData(0,0,1,1).data; return [d[0],d[1],d[2],d[3]/255]; };
      const over=(a:Rgba,b:Rgba):Rgba=>[0,1,2].map(k=>a[k]*a[3]+b[k]*(1-a[3])).concat(1) as Rgba;
      const lum=(c:Rgba)=>{ const [r,g,b]=c.slice(0,3).map(v=>{v/=255; return v<=.03928?v/12.92:((v+.055)/1.055)**2.4;}); return .2126*r+.7152*g+.0722*b; };
      const page=rgba(getComputedStyle(document.documentElement).getPropertyValue("--bg"));
      const heading=document.querySelector("main.content h1")?.textContent?.trim() ?? "?";
      const out:string[]=[];
      for(const el of document.querySelectorAll<HTMLElement>("main.content *")) {
        const text=[...el.childNodes].filter(n=>n.nodeType===3).map(n=>n.textContent!.trim()).join(" ").trim();
        if(!text || !el.checkVisibility({opacityProperty:true,visibilityProperty:true}) || el.closest(":disabled,[aria-hidden=true],option,svg")) continue;
        const layers:Rgba[]=[]; let picture=false; let faded=false;
        for(let p:HTMLElement|null=el;p;p=p.parentElement) {
          const s=getComputedStyle(p); if(+s.opacity<.99) faded=true;
          if(s.backgroundImage!=="none" && p.tagName!=="BODY" && p.tagName!=="SELECT") picture=true;
          layers.push(rgba(s.backgroundColor)); if(layers.at(-1)![3]===1) break;
        }
        if(picture || faded) continue;
        const back=layers.reverse().reduce((b,l)=>over(l,b),page);
        const front=over(rgba(getComputedStyle(el).color),back);
        const [hi,lo]=[lum(front),lum(back)].sort((a,b)=>b-a); const ratio=(hi+.05)/(lo+.05);
        if(ratio<4) out.push(`${heading}: "${text.slice(0,40)}" ${ratio.toFixed(2)}`);
      }
      return out;
    }));
  }
  expect([...new Set(problems)]).toEqual([]);
});

test("files dropped from the desktop go to the tool, and rows reorder by dragging on Windows", async ({ page }) => {
  await page.addInitScript(() => {
    const state=window as unknown as {__TAURI_INTERNALS__:unknown; fire:(event:string,payload:unknown)=>void; pickers:number};
    const callbacks=new Map<number,(e:unknown)=>void>(); const events=new Map<string,number>(); let next=1;
    Object.defineProperty(navigator,"platform",{get:()=>"Win32"});
    state.pickers=0;
    state.fire=(event,payload)=>callbacks.get(events.get(event)!)!({event,id:1,payload});
    state.__TAURI_INTERNALS__={
      metadata:{currentWindow:{label:"main"},currentWebview:{label:"main",windowLabel:"main"}},
      transformCallback:(fn:(e:unknown)=>void)=>{ callbacks.set(next,fn); return next++; }, unregisterCallback:()=>{},
      invoke:async (cmd:string,args:{event:string;handler:number}) => {
        if(cmd==="plugin:event|listen") { events.set(args.event,args.handler); return 1; }
        if(cmd==="plugin:dialog|open") { state.pickers++; return null; }
        if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
        if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
        if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
        return null;
      }};
  });
  const drop=(paths:string[])=>page.evaluate(paths=>(window as unknown as {fire:(e:string,p:unknown)=>void}).fire("tauri://drag-drop",{paths,position:{x:600,y:300}}),paths);
  await page.goto("/"); const nav=page.locator('nav[aria-label="Primary"]');
  await nav.getByRole("button",{name:"Merge",exact:true}).click();
  await expect(page.getByRole("button",{name:/Choose PDFs to merge/})).toBeVisible();
  await drop(["C:\\in\\one.pdf","C:\\in\\notes.txt","C:\\in\\two.pdf"]);
  const names=page.locator(".file-row .row-name"); await expect(names).toHaveText(["one.pdf","two.pdf"]);
  await drop(["C:\\in\\three.pdf"]); await expect(names).toHaveText(["one.pdf","two.pdf","three.pdf"]);

  const rows=page.locator(".file-row"); const from=(await rows.nth(0).boundingBox())!; const to=(await rows.nth(2).boundingBox())!;
  await page.mouse.move(from.x+14,from.y+from.height/2); await page.mouse.down();
  await page.mouse.move(from.x+14,to.y+to.height/2,{steps:8}); await page.mouse.up();
  await expect(names).toHaveText(["two.pdf","three.pdf","one.pdf"]);

  await nav.getByRole("button",{name:"Compress",exact:true}).click();
  await drop(["C:\\in\\picture.png"]); await expect(page.getByText("This tool can't open that type of file.").first()).toBeVisible();
  expect(await page.evaluate(()=>(window as unknown as {pickers:number}).pickers)).toBe(0);
  await page.waitForTimeout(600); await page.getByRole("button",{name:/Choose a PDF/}).click();
  expect(await page.evaluate(()=>(window as unknown as {pickers:number}).pickers)).toBe(1);
});

test("favorites stay at the top of the Toolbox and the sidebar", async ({ page }) => {
  await page.goto("/"); const main=page.locator("main.content"); const nav=page.locator('nav[aria-label="Primary"]');
  await expect(main.locator("h2").first()).toHaveText("Organize",{timeout:20000});
  const star=main.getByRole("button",{name:"Keep Encrypt & unlock in favorites"});
  await star.click(); await expect(star.first()).toHaveAttribute("aria-pressed","true");
  await expect(main.locator("h2").first()).toHaveText("Favorites");
  await expect(nav.locator(".nav-group-label").first()).toContainText("Favorites");
  await nav.getByRole("button",{name:"Encrypt",exact:true}).first().click();
  await expect(main.locator("h1")).toHaveText("Encrypt & Unlock");
  await nav.getByRole("button",{name:"Merge",exact:true}).click();
  await page.reload();
  await expect(main.locator("h2")).toContainText(["Favorites","Recently used","Organize"]);
  await expect(main.getByRole("region",{name:"Recently used"}).locator(".name")).toHaveText(["Merge"]);
  await star.first().click(); await expect(main.locator("h2").first()).toHaveText("Recently used");
});

test("a saved PDF can be carried on to every tool offered next", async ({ page }) => {
  await page.addInitScript(() => {
    const state=window as unknown as {__TAURI_INTERNALS__:unknown; calls:{cmd:string;args:unknown}[]; pickers:number};
    state.calls=[]; state.pickers=0; localStorage.setItem("slab.quill.tour.completed.v1","1");
    state.__TAURI_INTERNALS__={
      metadata:{currentWindow:{label:"main"},currentWebview:{label:"main",windowLabel:"main"}},
      transformCallback:()=>0, unregisterCallback:()=>{},
      invoke:async (cmd:string,args:unknown) => {
        state.calls.push({cmd,args});
        if(cmd==="plugin:dialog|open") { state.pickers++; return state.pickers===1 ? "/in/book.pdf" : null; }
        if(cmd==="plugin:dialog|save") return "/out/handed.pdf";
        if(cmd==="slab_split_spreads") return {kind:"ok",value:{pages_in:3,pages_out:5,split:2}};
        if(cmd==="slab_page_count") return {kind:"ok",value:5};
        if(cmd==="slab_ui_config_read") return {kind:"ok",value:{onboarded:true}};
        if(cmd==="slab_first_launch_probe") return {kind:"ok",value:{should_prompt:false}};
        if(cmd.startsWith("slab_plugins_active_") || cmd.includes("list")) return [];
        return null;
      }};
  });
  await page.goto("/"); const main=page.locator("main.content");
  await page.locator('nav[aria-label="Primary"]').getByRole("button",{name:"Split Spreads",exact:true}).click();
  await main.getByRole("button",{name:"Choose PDF"}).click(); await expect(main.locator(".file-meta")).toHaveText("book.pdf");
  await main.getByLabel("Keep page 1 whole, as a cover").check();
  await main.getByRole("button",{name:"Split spreads"}).click();
  await expect(main.locator(".saved-files")).toContainText("Split 2 spreads: 3 pages became 5.");
  expect(await page.evaluate(()=>(window as unknown as {calls:{cmd:string;args:unknown}[]}).calls.find(c=>c.cmd==="slab_split_spreads")!.args))
    .toEqual({input:"/in/book.pdf",output:"/out/handed.pdf",opts:{keep_first:true,right_first:false,all_pages:false}});
  const tools=await main.getByLabel("Use the saved PDF in another tool").locator("option").evaluateAll(o=>o.map(x=>(x as HTMLOptionElement).value).filter(Boolean));
  expect(tools.length).toBeGreaterThan(20);
  await main.getByLabel("Use the saved PDF in another tool").selectOption("compress");
  await expect(main.locator("h1")).toHaveText("Compress PDF"); await expect(main.locator(".file-name").first()).toHaveText("handed.pdf");
  const missed:string[]=[];
  for(const tool of tools) {
    await page.evaluate(tool=>{
      (window as unknown as {calls:unknown[]}).calls.length=0;
      window.dispatchEvent(new CustomEvent("slab:use-file",{detail:{path:`/out/handed.pdf`,tool}}));
    },tool);
    const arrived=async () => {
      const seen=await main.evaluate(el=>(el.textContent ?? "")+[...el.querySelectorAll("[title]")].map(e=>e.getAttribute("title")).join(" "));
      // Tools that draw the pages read the file straight away; there is none here.
      const asked=await page.evaluate(()=>JSON.stringify((window as unknown as {calls:unknown[]}).calls).includes("/out/handed.pdf"));
      return seen.includes("handed") || asked;
    };
    if(!await expect.poll(arrived,{timeout:6000}).toBe(true).then(()=>true,()=>false)) missed.push(tool);
  }
  expect(missed).toEqual([]);
  expect(await page.evaluate(()=>(window as unknown as {pickers:number}).pickers)).toBe(1);
});
