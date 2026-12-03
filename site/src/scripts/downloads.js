const translations = {
  es: {
    skip: "Saltar al contenido", home: "Inicio", docs: "Documentación", title: "Descargar Xhape",
    intro: "Elige tu plataforma y prepárate para crear, actuar y dirigir tu espectáculo.",
    release: "Última versión", notes: "Notas de la versión", windows_detail: "64 bits · Instalador",
    windows_button: "Descargar para Windows", linux_detail: "64 bits · Elige un paquete para tu sistema",
    appimage_detail: "Aplicación portable", deb_detail: "Debian, Ubuntu y derivados",
    rpm_detail: "Fedora y distribuciones compatibles", download: "Descargar", checking: "Buscando descargas…",
    unavailable: "No disponible en esta versión", failed: "No se ha podido consultar la versión. Usa el enlace a GitHub.",
    mac_detail: "Todavía no hay una versión para macOS.", coming: "Próximamente",
    help: "¿No encuentras tu descarga?", all_releases: "Ver versiones en GitHub", privacy: "Política de privacidad",
  },
};
const original = new Map([...document.querySelectorAll("[data-text]")].map((element) => [element, element.textContent]));
let language;
let status = "checking";
function text(key, fallback) { return translations[language]?.[key] || fallback; }
function setLanguage(next, persist = false) {
  language = next === "es" ? "es" : "en";
  document.documentElement.lang = language;
  for (const [element, initial] of original) element.textContent = text(element.dataset.text, initial);
  for (const button of document.querySelectorAll("[data-lang]")) button.setAttribute("aria-pressed", String(button.dataset.lang === language));
  for (const element of document.querySelectorAll(".asset-status")) {
    if (!element.hidden) element.textContent = text(status, status === "failed" ? "Could not check the release. Use the GitHub link below." : status === "unavailable" ? "Not available in this release" : "Checking downloads…");
  }
  if (persist) { try { localStorage.setItem("xhape-site-lang", language); } catch { /* Storage is optional. */ } }
}
for (const button of document.querySelectorAll("[data-lang]")) button.addEventListener("click", () => setLanguage(button.dataset.lang, true));
let savedLanguage;
try { savedLanguage = localStorage.getItem("xhape-site-lang"); } catch { /* Storage is optional. */ }
setLanguage(savedLanguage || (navigator.language.toLowerCase().startsWith("es") ? "es" : "en"));

const patterns = {
  windows: /^(?:Xhape-Windows-x64-setup|Xhape_.+_x64-setup)\.exe$/i,
  appimage: /^(?:Xhape-Linux-x86_64|Xhape_.+_amd64)\.AppImage$/i,
  deb: /^(?:Xhape-Linux-amd64|Xhape_.+_amd64)\.deb$/i,
  rpm: /^(?:Xhape-Linux-x86_64|Xhape-.+-1\.x86_64)\.rpm$/i,
};
try {
  const response = await fetch("https://api.github.com/repos/Blad3Mak3r/xhape/releases/latest", { signal: AbortSignal.timeout(10000) });
  if (!response.ok) throw new Error("Release unavailable");
  const release = await response.json();
  if (!Array.isArray(release.assets)) throw new Error("Invalid release");
  document.querySelector("#release-version").textContent = typeof release.tag_name === "string" ? release.tag_name : "";
  status = "unavailable";
  for (const [platform, pattern] of Object.entries(patterns)) {
    const asset = release.assets.find((item) => typeof item.name === "string" && pattern.test(item.name));
    if (!asset) continue;
    const link = document.querySelector(`[data-asset="${platform}"]`);
    link.href = `https://github.com/Blad3Mak3r/xhape/releases/latest/download/${encodeURIComponent(asset.name)}`;
    link.hidden = false;
    document.querySelector(`[data-for="${platform}"]`).hidden = true;
  }
} catch {
  status = "failed";
}
setLanguage(language);
