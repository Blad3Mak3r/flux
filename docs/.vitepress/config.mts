import { defineConfig } from "vitepress";

// The docs site is published next to the landing page: https://xhape.app/docs/
// The markdown stays in docs/ so the README and GitHub keep linking to the same files.
// A new user-facing guide needs a sidebar entry below.
export default defineConfig({
  title: "Xhape Docs",
  description: "Guides and reference for Xhape: setlists, remote control, OSC, audio routing, the project file and timecode signals.",
  lang: "en-US",
  base: "/docs/",
  cleanUrls: true,
  appearance: "force-dark", // dark only, as DESIGN.md requires
  vite: { build: { cssTarget: ["chrome111", "safari16"] } }, // lowers native CSS nesting for older browsers
  srcExclude: ["releasing.md", "landing-page.md", "superpowers/**", "README.md"],
  head: [
    ["link", { rel: "icon", type: "image/svg+xml", href: "/docs/xhape-symbol.svg" }],
    ["link", { rel: "preload", href: "/docs/fonts/archivo-latin-wdth-normal.woff2", as: "font", type: "font/woff2", crossorigin: "" }],
    ["meta", { name: "theme-color", content: "#1f2328" }],
  ],
  themeConfig: {
    logo: "/xhape-symbol.svg",
    siteTitle: "Xhape",
    nav: [
      { text: "Xhape website", link: "../", target: "_self" },
      { text: "Use Xhape", link: "/setlists", activeMatch: "/(timeline-editing|setlists|video-output|dmx-lighting|remote-control|audio-routing|voice-operator|diagnostics)" },
      { text: "VJ mode", link: "/vj-mode", activeMatch: "/vj-" },
      { text: "Integrate", link: "/osc-api", activeMatch: "/(osc-api|project-format|timecode-signals)" },
      { text: "Download", link: "https://github.com/Blad3Mak3r/xhape/releases/latest" },
    ],
    sidebar: [
      {
        text: "Use Xhape",
        items: [
          { text: "Editing the timeline", link: "/timeline-editing" },
          { text: "Setlists and show operation", link: "/setlists" },
          { text: "Video and projection mapping", link: "/video-output" },
          { text: "DMX lighting", link: "/dmx-lighting" },
          { text: "Remote control", link: "/remote-control" },
          { text: "Per-track audio outputs", link: "/audio-routing" },
          { text: "Voice operator", link: "/voice-operator" },
          { text: "Logging and diagnostics", link: "/diagnostics" },
          { text: "Privacy policy", link: "/privacy" },
        ],
      },
      {
        text: "VJ mode",
        items: [
          { text: "VJ mode guide", link: "/vj-mode" },
          { text: "Graph editor", link: "/vj-graph-editor" },
          { text: "Editor de grafos (español)", link: "/vj-graph-editor-es" },
          { text: "Effects", link: "/vj-effects" },
          { text: "Generators", link: "/vj-generators" },
          { text: "Blend modes", link: "/vj-blend-modes" },
        ],
      },
      {
        text: "Integrate",
        items: [
          { text: "OSC operation API", link: "/osc-api" },
          { text: "Project file format", link: "/project-format" },
          { text: "Timecode signals", link: "/timecode-signals" },
        ],
      },
    ],
    socialLinks: [{ icon: "github", link: "https://github.com/Blad3Mak3r/xhape" }],
    search: { provider: "local" },
    editLink: {
      pattern: "https://github.com/Blad3Mak3r/xhape/edit/main/docs/:path",
      text: "Edit this page on GitHub",
    },
    outline: { level: [2, 3], label: "On this page" },
    docFooter: { prev: "Previous", next: "Next" },
    footer: { message: "Xhape is in early development and licensed under the GNU General Public License v3.0 or later. Xhape™ and the Xhape logo are trademarks of Juan Luis Caro Benito." },
  },
});
