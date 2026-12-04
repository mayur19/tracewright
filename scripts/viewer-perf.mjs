// Budget B11: frame time of the board viewer on the full board with all
// layers shown, while panning. Needs `tw serve` running and Playwright
// with Chrome installed.
//
//   tw serve &
//   node scripts/viewer-perf.mjs [--url http://127.0.0.1:8740] [--profile full]

import { chromium } from "playwright";

const arg = (k, d) => {
  const i = process.argv.indexOf(`--${k}`);
  return i > 0 ? process.argv[i + 1] : d;
};
const url = arg("url", "http://127.0.0.1:8740");
const profile = arg("profile", "full");
const LIMIT_MS = 16.7;

const browser = await chromium.launch({ channel: process.env.TW_CHROME_CHANNEL || undefined });
try {
  const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
  await page.goto(url);
  await page.selectOption("#profile", profile);
  await page.selectOption("#view", "solved");
  await page.click("#load");
  await page.waitForFunction(() => /·/.test(document.getElementById("status")?.textContent ?? ""), null, { timeout: 120000 });
  const frames = await page.evaluate(async () => {
    const c = document.getElementById("board");
    const r = c.getBoundingClientRect();
    const times = [];
    let x = r.left + r.width / 2;
    const y = r.top + r.height / 2;
    c.dispatchEvent(new MouseEvent("mousedown", { clientX: x, clientY: y, bubbles: true }));
    for (let i = 0; i < 120; i++) {
      const t = performance.now();
      x += i % 2 ? 3 : -2;
      window.dispatchEvent(new MouseEvent("mousemove", { clientX: x, clientY: y, bubbles: true }));
      times.push(performance.now() - t);
      await new Promise((res) => requestAnimationFrame(res));
    }
    window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    return times;
  });
  frames.sort((a, b) => a - b);
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const verdict = profile !== "full" ? "NOT ELIGIBLE" : p95 <= LIMIT_MS ? "under" : "over";
  console.log(`B11 viewer frame p95 ${p95.toFixed(1)} ms (limit ${LIMIT_MS} ms) on ${profile}: ${verdict}`);
} finally {
  await browser.close();
}
