// Renders social-preview.html to a 1280x640 PNG (default: site/public/img/og-image.png).
// Needs playwright (with its chromium) resolvable, e.g. NODE_PATH pointing at its node_modules.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
const here = path.dirname(fileURLToPath(import.meta.url));
const html = path.join(here, "social-preview.html");
const out = process.argv[2] || path.join(here, "../../site/public/img/og-image.png");
const b = await chromium.launch();
const p = await b.newPage({ viewport: { width: 1280, height: 640 }, deviceScaleFactor: 1 });
await p.goto("file://" + html);
await p.waitForTimeout(500);
await p.screenshot({ path: out });
await b.close();
