// Packs the Windows build as an unsigned MSIX for the Microsoft Store (see plans/microsoft-store.md).
//
//   node scripts/msix.mjs [--target-dir src-tauri/target/release] [--out src-tauri/target/msix] [--dry-run]
//                         [--webview2-cab <path>]
//
// It renders src-tauri/msix/AppxManifest.xml.in, stages xhape.exe, the bundle.resources of
// tauri.windows.conf.json and the logos, then runs makeappx (MAKEAPPX, else the newest Windows SDK's).
// --dry-run stops after staging, so it runs on any OS. It also stages the WebView2 Fixed Version runtime
// into WebView2/ when src-tauri/msix/webview2.json has a url (or --webview2-cab gives a local cab); with
// no url the package relies on the system WebView2. A dry run never downloads.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tauriDir = join(root, "src-tauri");
const LOGOS = ["Square44x44Logo.png", "Square150x150Logo.png", "StoreLogo.png"];

/** `1.2.3` as the MSIX version `1.2.3.0` (the Store requires the fourth part to be 0). */
export function msixVersion(version) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    throw new Error(`"${version}" is not a version Xhape can package. Use X.Y.Z.`);
  }
  return `${version}.0`;
}

export function escapeXml(text) {
  return String(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

/** Replaces every `{{key}}` with the XML-escaped value; an unknown key is an error. */
export function renderTemplate(template, values) {
  return template.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!(key in values)) throw new Error(`The manifest template uses {{${key}}}, which has no value.`);
    return escapeXml(values[key]);
  });
}

/** Whether `name` matches `pattern`, where `*` stands for any run of characters. */
export function globMatch(pattern, name) {
  const source = pattern
    .split("*")
    .map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&"))
    .join(".*");
  return new RegExp(`^${source}$`).test(name);
}

/**
 * Where each resource goes, from the `bundle.resources` map. `list(dir)` gives the file names of a
 * folder. A source with `*` goes into the destination folder; a plain one is the destination path.
 * Returns `{ from, to, pattern }` for each match, and the patterns that matched nothing in `missing`.
 */
export function planResources(resources, list) {
  const files = [];
  const missing = [];
  for (const [source, dest] of Object.entries(resources)) {
    const slash = source.lastIndexOf("/");
    const dir = slash < 0 ? "" : source.slice(0, slash);
    const pattern = source.slice(slash + 1);
    const names = source.includes("*") ? list(dir).filter((name) => globMatch(pattern, name)) : list(dir).filter((n) => n === pattern);
    if (names.length === 0) missing.push(source);
    for (const name of names) {
      const folder = dest.replace(/^\.\//, "");
      const to = source.includes("*") ? join(folder, name) : folder;
      files.push({ from: join(dir, name), to, pattern: source });
    }
  }
  return { files, missing };
}

/** The checked `webview2.json`: `{ version, url, sha256 }`, all strings; `url` empty means no bundled runtime. */
export function webview2Config(config) {
  for (const key of ["version", "url", "sha256"]) {
    if (typeof config?.[key] !== "string") throw new Error(`webview2.json needs a string "${key}".`);
  }
  if (config.url && !/^https:\/\//.test(config.url)) throw new Error("webview2.json url must be https.");
  if (config.url && !config.version) throw new Error("webview2.json has a url but no version.");
  if (config.url && !/^[0-9a-f]{64}$/i.test(config.sha256)) throw new Error("webview2.json sha256 must be 64 hex digits.");
  return config;
}

export function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/** Fails unless `bytes` hash to `expected` (case-insensitive). */
export function checkSha256(bytes, expected, what) {
  const actual = sha256Hex(bytes);
  if (actual !== expected.toLowerCase()) throw new Error(`${what}: SHA-256 is ${actual}, expected ${expected}.`);
}

/** The cab to expand: a local one, else the cached download, else a fresh one. */
async function webview2Cab(config, localCab, out) {
  const cab = localCab ?? join(out, "cache", basename(new URL(config.url).pathname));
  if (!localCab && !existsSync(cab)) {
    console.log(`Downloading ${config.url}`);
    const response = await fetch(config.url);
    if (!response.ok) throw new Error(`Downloading WebView2 failed: HTTP ${response.status}.`);
    mkdirSync(dirname(cab), { recursive: true });
    writeFileSync(cab, Buffer.from(await response.arrayBuffer()));
  }
  try {
    if (config.sha256) checkSha256(readFileSync(cab), config.sha256, cab);
  } catch (err) {
    if (!localCab) rmSync(cab, { force: true });
    throw err;
  }
  return cab;
}

/** Stages the WebView2 Fixed Version runtime as `<stage>/WebView2/`. */
async function stageWebview2(config, { localCab, dryRun, out, stage }) {
  if (!config.url && !localCab) {
    console.warn("warning: webview2.json has no url: the package relies on the system WebView2.");
    return;
  }
  if (dryRun) {
    console.log(`Would stage WebView2 ${config.version || "(local cab)"} from ${localCab ?? config.url} (dry run, nothing downloaded).`);
    return;
  }
  if (process.platform !== "win32") throw new Error("Expanding the WebView2 cab needs expand.exe (Windows).");
  const cab = await webview2Cab(config, localCab, out);
  const raw = join(out, "webview2-expanded");
  rmSync(raw, { recursive: true, force: true });
  mkdirSync(raw, { recursive: true });
  const result = spawnSync("expand.exe", [cab, "-F:*", raw], { stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`expand.exe failed with status ${result.status}.`);
  const folders = readdirSync(raw, { withFileTypes: true }).filter((entry) => entry.isDirectory());
  const top = folders.length === 1 && !existsSync(join(raw, "msedgewebview2.exe")) ? join(raw, folders[0].name) : raw;
  if (!existsSync(join(top, "msedgewebview2.exe"))) throw new Error("The WebView2 cab holds no msedgewebview2.exe.");
  const dest = join(stage, "WebView2");
  cpSync(top, dest, { recursive: true });
  rmSync(raw, { recursive: true, force: true });
  console.log(`Staged WebView2 ${config.version} in ${dest}.`);
}

function newestMakeappx() {
  if (process.env.MAKEAPPX) return process.env.MAKEAPPX;
  const bin = "C:\\Program Files (x86)\\Windows Kits\\10\\bin";
  if (!existsSync(bin)) throw new Error("makeappx.exe not found: install the Windows SDK or set MAKEAPPX.");
  const versions = readdirSync(bin)
    .filter((name) => /^\d+\.\d+\.\d+\.\d+$/.test(name) && existsSync(join(bin, name, "x64", "makeappx.exe")))
    .sort((a, b) => {
      const [x, y] = [a, b].map((v) => v.split(".").map(Number));
      for (let i = 0; i < 4; i++) if (x[i] !== y[i]) return y[i] - x[i];
      return 0;
    });
  if (versions.length === 0) throw new Error("makeappx.exe not found in the Windows SDK; set MAKEAPPX.");
  return join(bin, versions[0], "x64", "makeappx.exe");
}

function parseArgs(argv) {
  const options = { targetDir: join(tauriDir, "target", "release"), out: join(tauriDir, "target", "msix"), dryRun: false, webview2Cab: undefined };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--dry-run") options.dryRun = true;
    else if (argv[i] === "--target-dir") options.targetDir = resolve(argv[++i]);
    else if (argv[i] === "--webview2-cab") options.webview2Cab = resolve(argv[++i]);
    else if (argv[i] === "--out") options.out = resolve(argv[++i]);
    else throw new Error(`Unknown option ${argv[i]}. Use --target-dir, --out, --dry-run, --webview2-cab.`);
  }
  return options;
}

async function main(argv) {
  const { targetDir, out, dryRun, webview2Cab: localCab } = parseArgs(argv);
  const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
  const { version } = readJson(join(tauriDir, "tauri.conf.json"));
  const identity = readJson(join(tauriDir, "msix", "identity.json"));
  const { resources } = readJson(join(tauriDir, "tauri.windows.conf.json")).bundle;

  const stage = join(out, "stage");
  rmSync(stage, { recursive: true, force: true });
  mkdirSync(join(stage, "Assets"), { recursive: true });

  const manifest = renderTemplate(readFileSync(join(tauriDir, "msix", "AppxManifest.xml.in"), "utf8"), {
    ...identity,
    version: msixVersion(version),
  });
  writeFileSync(join(stage, "AppxManifest.xml"), manifest);

  const problems = [];
  const put = (from, to) => {
    if (!existsSync(from)) return problems.push(from);
    mkdirSync(dirname(join(stage, to)), { recursive: true });
    copyFileSync(from, join(stage, to));
  };
  put(join(targetDir, "xhape.exe"), "xhape.exe");
  const { files, missing } = planResources(resources, (dir) => {
    const path = join(tauriDir, dir);
    return existsSync(path) ? readdirSync(path) : [];
  });
  for (const file of files) put(join(tauriDir, file.from), file.to);
  problems.push(...missing);
  for (const logo of LOGOS) put(join(tauriDir, "icons", logo), join("Assets", basename(logo)));

  if (problems.length > 0) {
    const message = `Nothing found for: ${problems.join(", ")}`;
    if (!dryRun) throw new Error(message);
    console.warn(`warning: ${message}`);
  }

  const webview2 = webview2Config(readJson(join(tauriDir, "msix", "webview2.json")));
  await stageWebview2(webview2, { localCab, dryRun, out, stage });

  const msix = join(out, `Xhape_${version}_x64.msix`);
  if (dryRun) {
    console.log(`Staged ${stage} (dry run, no package made).`);
    return;
  }
  const result = spawnSync(newestMakeappx(), ["pack", "/d", stage, "/p", msix, "/o"], { stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`makeappx failed with status ${result.status}.`);
  console.log(msix);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv.slice(2)).catch((err) => {
    console.error(err.message);
    process.exit(1);
  });
}
