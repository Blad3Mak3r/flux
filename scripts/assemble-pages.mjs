// Astro owns /flux/; VitePress owns /flux/docs/. Ship one static Pages artifact.
import { cp, mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export async function assemblePages(projectRoot = root) {
  const landing = join(projectRoot, "site/dist");
  const docs = join(projectRoot, "docs/.vitepress/dist");
  // Validate both builds before replacing the previous artifact.
  await Promise.all([stat(join(landing, "index.html")), stat(join(docs, "index.html"))]);
  const output = resolve(projectRoot, "_site");
  if (dirname(output) !== resolve(projectRoot)) throw new Error("Pages output must stay inside the project");
  await rm(output, { recursive: true, force: true });
  await mkdir(output);
  await cp(landing, output, { recursive: true });
  await cp(docs, join(output, "docs"), { recursive: true });
  await writeFile(join(output, ".nojekyll"), "");
  const html = await readFile(join(output, "index.html"), "utf8");
  // A misplaced base or missing bundled resource otherwise passes both framework builds.
  for (const match of html.matchAll(/(?:src|href)="([^"#]+)"/g)) {
    const value = match[1];
    if (/^(?:https?:|data:|mailto:)/.test(value)) continue;
    const url = new URL(value, "https://example.test/flux/");
    if (!url.pathname.startsWith("/flux/")) throw new Error(`Resource escapes Pages base: ${value}`);
    let file = join(output, decodeURIComponent(url.pathname.slice("/flux/".length)));
    if (url.pathname.endsWith("/")) file = join(file, "index.html");
    try {
      await stat(file);
    } catch (error) {
      if (error.code !== "ENOENT" || extname(file)) throw error;
      await stat(`${file}.html`);
    }
  }
  return output;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await assemblePages();
  console.log("Assembled Astro and VitePress in _site/");
}
