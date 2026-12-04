// The shared bar: scrolled state, current section, OS icon on Download and the mobile menu.
import { detectPlatform } from "../platform.js";

const bar = document.querySelector(".bar");
const toggle = bar.querySelector(".menu-toggle");

const onScroll = () => bar.toggleAttribute("data-compact", window.scrollY > 24);
window.addEventListener("scroll", onScroll, { passive: true });
onScroll();

const system = detectPlatform();
const icon = { windows: "windows", mac: "apple", deb: "linux", rpm: "linux", linux: "linux" }[system];
const dl = bar.querySelector(".bar-dl .ico");
if (dl && icon) {
  dl.querySelector("use").setAttribute("href", `#icon-${icon}`);
  dl.removeAttribute("hidden");
}

// The section crossing the middle of the viewport marks its link as the current one.
const sections = ["cue", "vj"].map((id) => document.getElementById(id)).filter(Boolean);
if (sections.length && "IntersectionObserver" in window) {
  const inView = new Set();
  const observer = new IntersectionObserver((entries) => {
    for (const e of entries) e.isIntersecting ? inView.add(e.target.id) : inView.delete(e.target.id);
    const current = sections.map((s) => s.id).filter((id) => inView.has(id)).pop();
    for (const a of bar.querySelectorAll(".links a[href^='#']")) {
      if (a.getAttribute("href") === `#${current}`) a.setAttribute("aria-current", "true");
      else a.removeAttribute("aria-current");
    }
  }, { rootMargin: "-45% 0px -45% 0px" });
  for (const s of sections) observer.observe(s);
}

function setOpen(open, refocus) {
  bar.toggleAttribute("data-open", open);
  toggle.setAttribute("aria-expanded", String(open));
  if (!open && refocus) toggle.focus();
}
toggle.addEventListener("click", () => setOpen(!bar.hasAttribute("data-open")));
bar.querySelector(".bar-menu").addEventListener("click", (e) => { if (e.target.closest("a")) setOpen(false); });
bar.addEventListener("keydown", (e) => { if (e.key === "Escape" && bar.hasAttribute("data-open")) setOpen(false, true); });
matchMedia("(width > 760px)").addEventListener("change", (e) => { if (e.matches) setOpen(false); });
