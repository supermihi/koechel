// Screenshot the web app after a few clicks, to see a change in a real
// browser: `deno task shot <url> <out.png> [selector …]`. Selectors are
// Playwright's, e.g. 'role=button[name="Settings"]' or 'text=Settings…'.
// The browser reaches nothing but the local machine: everything else goes
// to a dead proxy.
import { chromium } from "@playwright/test";

const [url, out, ...clicks] = Deno.args;
if (!url || !out) {
  console.error("usage: shot <url> <out.png> [selector …]");
  Deno.exit(2);
}

const browser = await chromium.launch({ proxy: { server: "http://127.0.0.1:1", bypass: "127.0.0.1,localhost" } });
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 1000 } });
  await page.goto(url, { waitUntil: "networkidle" });
  for (const c of clicks) {
    await page.locator(c).first().click();
    await page.waitForTimeout(300);
  }
  await page.screenshot({ path: out });
} finally {
  await browser.close();
}
