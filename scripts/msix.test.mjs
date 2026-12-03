import assert from "node:assert/strict";
import test from "node:test";
import { checkSha256, escapeXml, globMatch, msixVersion, planResources, renderTemplate, sha256Hex, webview2Config } from "./msix.mjs";

test("msixVersion adds the fourth part and refuses anything but X.Y.Z", () => {
  assert.equal(msixVersion("0.5.0"), "0.5.0.0");
  for (const bad of ["1.2", "1.2.3.4", "1.2.3-beta.1", "v1.2.3", ""]) assert.throws(() => msixVersion(bad), /not a version/, bad);
});

test("renderTemplate escapes values and rejects unknown keys", () => {
  assert.equal(renderTemplate('<a b="{{x}}"/>', { x: 'A&B "q" <c>' }), '<a b="A&amp;B &quot;q&quot; &lt;c&gt;"/>');
  assert.throws(() => renderTemplate("{{missing}}", {}), /missing/);
  assert.equal(escapeXml("it's"), "it&apos;s");
});

test("globMatch handles * and treats dots literally", () => {
  assert.ok(globMatch("avcodec-*.dll", "avcodec-61.dll"));
  assert.ok(!globMatch("avcodec-*.dll", "avcodec-61xdll"));
  assert.ok(!globMatch("avcodec-*.dll", "avformat-61.dll"));
  assert.ok(globMatch("LICENSE.txt", "LICENSE.txt"));
});

test("planResources maps globs into the folder and reports patterns with no match", () => {
  const list = (dir) => (dir === "ffmpeg/bin" ? ["avcodec-61.dll", "avutil-59.dll"] : dir === "ffmpeg" ? ["LICENSE.txt"] : []);
  const { files, missing } = planResources(
    { "ffmpeg/bin/avcodec-*.dll": "./", "ffmpeg/bin/swscale-*.dll": "./", "ffmpeg/LICENSE.txt": "ffmpeg/LICENSE.txt" },
    list,
  );
  assert.deepEqual(files.map(({ from, to }) => ({ from, to })), [
    { from: "ffmpeg/bin/avcodec-61.dll", to: "avcodec-61.dll" },
    { from: "ffmpeg/LICENSE.txt", to: "ffmpeg/LICENSE.txt" },
  ]);
  assert.deepEqual(missing, ["ffmpeg/bin/swscale-*.dll"]);
});

test("webview2Config accepts the unpinned file and checks a pinned one", () => {
  const empty = { version: "", url: "", sha256: "" };
  assert.equal(webview2Config(empty), empty);
  const hash = "a".repeat(64);
  const pinned = { version: "1.2.3.4", url: "https://example.com/w.cab", sha256: hash };
  assert.equal(webview2Config(pinned), pinned);
  assert.throws(() => webview2Config({ url: "" }), /"version"/);
  assert.throws(() => webview2Config({ ...pinned, url: "http://x/w.cab" }), /https/);
  assert.throws(() => webview2Config({ ...pinned, version: "" }), /no version/);
  assert.throws(() => webview2Config({ ...pinned, sha256: "abc" }), /64 hex/);
});

test("checkSha256 passes on a match in any case and fails on a mismatch", () => {
  const bytes = Buffer.from("cab");
  const hash = sha256Hex(bytes);
  checkSha256(bytes, hash, "x");
  checkSha256(bytes, hash.toUpperCase(), "x");
  assert.throws(() => checkSha256(bytes, "0".repeat(64), "x"), /SHA-256/);
});
