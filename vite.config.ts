import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react()],

  // Native nesting, range media queries and logical properties are lowered for the oldest webview we ship on
  // (Safari 16 / Chrome 111, i.e. older WebKitGTK and WKWebView), in dev and in the build alike.
  css: {
    transformer: "lightningcss",
    lightningcss: { targets: { safari: 16 << 16, chrome: 111 << 16 } },
  },
  build: { cssTarget: ["safari16", "chrome111"] },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
