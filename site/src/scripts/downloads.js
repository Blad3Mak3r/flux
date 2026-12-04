import { detectPlatform } from "../platform.js";

const translations = {
  es: {
    skip: "Saltar al contenido", menu: "Menú", home: "Inicio", docs: "Documentación", title: "Descargar Xhape",
    intro: "Elige tu plataforma y prepárate para crear, actuar y dirigir tu espectáculo.",
    release: "Última versión", notes: "Notas de la versión", windows_detail: "64 bits · Instalador",
    windows_button: "Descargar para Windows (x64)", linux_detail: "64 bits · Elige un paquete para tu sistema",
    appimage_detail: "Aplicación portable", deb_detail: "Debian, Ubuntu y derivados",
    rpm_detail: "Fedora y distribuciones compatibles", download: "Descargar", your_system: "Tu sistema",
    mac_detail: "Todavía no hay una versión para macOS.", coming: "Próximamente",
    help: "¿No encuentras tu descarga?", all_releases: "Ver versiones en GitHub", privacy: "Política de privacidad",
  },
};
const original = new Map([...document.querySelectorAll("[data-text]")].map((element) => [element, element.textContent]));
let language;
function text(key, fallback) { return translations[language]?.[key] || fallback; }
function setLanguage(next, persist = false) {
  language = next === "es" ? "es" : "en";
  document.documentElement.lang = language;
  for (const [element, initial] of original) element.textContent = text(element.dataset.text, initial);
  for (const button of document.querySelectorAll("[data-lang]")) button.setAttribute("aria-pressed", String(button.dataset.lang === language));
  if (persist) { try { localStorage.setItem("xhape-site-lang", language); } catch { /* Storage is optional. */ } }
}
for (const button of document.querySelectorAll("[data-lang]")) button.addEventListener("click", () => setLanguage(button.dataset.lang, true));
let savedLanguage;
try { savedLanguage = localStorage.getItem("xhape-site-lang"); } catch { /* Storage is optional. */ }
setLanguage(savedLanguage || (navigator.language.toLowerCase().startsWith("es") ? "es" : "en"));

// deb, rpm and linux all show the Linux section.
const detected = detectPlatform();
const key = ["windows", "mac"].includes(detected) ? detected : detected === "other" ? "" : "linux";
const mine = document.querySelector(`[data-platform="${key}"] .you`);
if (mine) mine.hidden = false;
