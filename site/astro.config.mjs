import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://xhape.app",
  base: "/",
  output: "static",
  compressHTML: true,
  // Lower native CSS nesting and range media queries for browsers older than the syntax.
  vite: { build: { cssTarget: ["chrome111", "safari16"] } },
});
