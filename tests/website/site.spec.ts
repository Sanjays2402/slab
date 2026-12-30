import { test, expect } from "@playwright/test";

const VERSION = "3.47.0";
const TOOLS = 74;

test("the tool list filters, searches and recovers from an empty result", async ({ page }) => {
  const errors: string[] = []; page.on("pageerror", (e) => errors.push(e.message));
  expect((await page.goto("./"))!.status()).toBe(200);
  const tools = page.locator("[data-tool]:visible");
  await expect(tools).toHaveCount(TOOLS);
  // Every category shows the number of tools its button promises.
  const filters = page.locator("[data-filter]:not([data-filter=all])");
  let sum = 0;
  for (let i = 0; i < await filters.count(); i++) {
    const filter = filters.nth(i); await filter.click();
    await expect(filter).toHaveAttribute("aria-pressed", "true");
    const promised = Number(await filter.locator("span").textContent());
    await expect(tools).toHaveCount(promised); sum += promised;
  }
  expect(sum).toBe(TOOLS);
  // Searching looks through every tool, not only the open category.
  const search = page.getByRole("searchbox", { name: "Find a tool", exact: true });
  await search.fill("OCR"); await expect(page.locator('[data-tool="ocr"]')).toBeVisible();
  await expect(page.locator("[data-filter=all]")).toHaveAttribute("aria-pressed", "true");
  await search.fill("PDF Word"); await expect(page.locator('[data-tool="reflow"]')).toBeVisible();
  await search.fill("zzzz"); await expect(tools).toHaveCount(0);
  await expect(page.locator("#featureEmpty")).toBeVisible();
  await page.getByRole("button", { name: "Show all tools", exact: true }).click();
  await expect(tools).toHaveCount(TOOLS); await expect(search).toHaveValue(""); await expect(search).toBeFocused();
  expect(errors).toEqual([]);
});

test("the before-and-after demos and the three steps work by mouse and keyboard", async ({ page }) => {
  await page.goto("./");
  const tabs = page.getByRole("tab");
  await expect(tabs).toHaveCount(4);
  for (let i = 0; i < 4; i++) {
    await tabs.nth(i).click();
    await expect(tabs.nth(i)).toHaveAttribute("aria-selected", "true");
    await expect(page.locator(".demo:visible")).toHaveCount(1);
  }
  await page.keyboard.press("Home"); await expect(tabs.first()).toBeFocused();
  await expect(tabs.first()).toHaveAttribute("aria-selected", "true");
  const slider = page.locator("#demo-redact input"); await slider.focus(); await page.keyboard.press("End");
  await expect(page.locator("#demo-redact .compare")).toHaveAttribute("style", /--pos:\s*100%/);
  await page.locator("[data-step='2']").click();
  await expect(page.locator(".shot.on")).toHaveAttribute("src", /saved/);
  await page.getByRole("button", { name: "Teal", exact: true }).click(); await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-accent", "teal");
});

test("mobile navigation, seven viewport sizes and JavaScript-disabled content work", async ({ page, browser }) => {
  await page.goto("./");
  for (const width of [1440, 1024, 1000, 900, 768, 390, 320]) {
    await page.setViewportSize({ width, height: 1000 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `overflow at ${width}`).toBe(true);
  }
  await page.setViewportSize({ width: 390, height: 1000 });
  const menu = page.locator("#menuBtn");
  await menu.click(); await expect(menu).toHaveAttribute("aria-expanded", "true");
  await page.locator("#mobileLinks").getByRole("link", { name: "Tools", exact: true }).click(); await expect(menu).toHaveAttribute("aria-expanded", "false");
  const nojs = await browser.newPage({ javaScriptEnabled: false, viewport: { width: 390, height: 1000 } });
  try {
    await nojs.goto(test.info().project.use.baseURL!);
    await expect(nojs.locator("[data-tool]:visible")).toHaveCount(TOOLS);
    await expect(nojs.locator("#featureControls")).toBeHidden();
    expect(await nojs.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  } finally { await nojs.close(); }
});

test("images, internal links, policy pages and download links resolve", async ({ page, request }) => {
  await page.goto("./");
  for (const src of new Set(await page.locator("img").evaluateAll((els) => els.map((el) => (el as HTMLImageElement).src)))) {
    const r = await request.get(src); expect(r.status(), src).toBe(200);
    expect((await r.body()).length, src).toBeGreaterThan(1000);
  }
  for (const href of await page.locator('a[href^="#"]').evaluateAll((els) => els.map((el) => el.getAttribute("href")!))) {
    await expect(page.locator(href)).toHaveCount(1);
  }
  await expect(page.locator("#download")).toContainText(`Get Slab ${VERSION}`);
  await expect(page.locator(`#download a[href*="/releases/download/v${VERSION}/"]`)).toHaveCount(7);
  for (const path of ["privacy.html", "terms.html", "fair-use.html"]) {
    expect((await request.get(path)).status(), path).toBe(200);
    await page.goto(path); await expect(page.locator("h1")).not.toBeEmpty();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  }
});
