// Exports branding/logo/*.svg to branding/png/*.png (transparent, 1024px wide; symbols 1024x1024).
// With `--social <out.png>` it also renders the social preview SVG at 1280x640 (for comparing with the HTML render).
// Needs playwright with its chromium resolvable, e.g. NODE_PATH=/path/to/node_modules node branding/scripts/export-png.mjs
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "xhape-brand-"));
const b = await chromium.launch();

async function render(svg, out, w, h) {
  const page = await b.newPage({ viewport: { width: w, height: h } });
  const html = path.join(tmp, "p.html");
  fs.writeFileSync(html, `<style>html,body{margin:0;background:transparent}img{display:block;width:${w}px;height:${h}px}</style><img src="${pathToFileURL(svg)}">`);
  await page.goto(pathToFileURL(html).href);
  await page.screenshot({ path: out, omitBackground: true });
  await page.close();
}

const social = process.argv.indexOf("--social");
if (social > 0) {
  await render(path.join(root, "social-preview/xhape-social-preview.svg"), process.argv[social + 1], 1280, 640);
} else {
  fs.mkdirSync(path.join(root, "png"), { recursive: true });
  for (const f of fs.readdirSync(path.join(root, "logo")).filter((f) => f.endsWith(".svg"))) {
    const svg = path.join(root, "logo", f);
    const vb = fs.readFileSync(svg, "utf8").match(/viewBox="[-\d.]+ [-\d.]+ ([\d.]+) ([\d.]+)"/);
    const w = 1024, h = Math.round((1024 * Number(vb[2])) / Number(vb[1]));
    await render(svg, path.join(root, "png", f.replace(/\.svg$/, ".png")), w, h);
  }
}
await b.close();
fs.rmSync(tmp, { recursive: true });
