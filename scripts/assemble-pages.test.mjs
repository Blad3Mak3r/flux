import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { assemblePages } from "./assemble-pages.mjs";

test("Pages combines both builds, keeps assets and removes stale output", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "xhape-pages-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "site/dist/_astro"), { recursive: true });
  await mkdir(join(root, "docs/.vitepress/dist"), { recursive: true });
  await mkdir(join(root, "_site"));
  await writeFile(join(root, "_site/stale.html"), "old");
  await writeFile(join(root, "site/dist/index.html"), '<script src="/flux/_astro/site.js"></script><a href="/flux/docs/">Docs</a><a href="/flux/docs/setlists">Setlists</a>');
  await writeFile(join(root, "site/dist/_astro/site.js"), "bundled");
  await writeFile(join(root, "docs/.vitepress/dist/index.html"), "docs");
  await writeFile(join(root, "docs/.vitepress/dist/setlists.html"), "deep guide");
  const output = await assemblePages(root);
  assert.equal(await readFile(join(output, "docs/setlists.html"), "utf8"), "deep guide");
  assert.equal(await readFile(join(output, "_astro/site.js"), "utf8"), "bundled");
  await stat(join(output, ".nojekyll"));
  await assert.rejects(stat(join(output, "stale.html")), { code: "ENOENT" });
  await writeFile(join(root, "site/dist/index.html"), '<img src="/wrong-base.jpg">');
  await assert.rejects(assemblePages(root), /escapes Pages base/);
});

test("a missing build leaves the previous Pages artifact untouched", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "xhape-pages-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "_site"));
  await writeFile(join(root, "_site/index.html"), "previous");
  await assert.rejects(assemblePages(root), { code: "ENOENT" });
  assert.equal(await readFile(join(root, "_site/index.html"), "utf8"), "previous");
});
