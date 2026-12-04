// Download links and system detection, shared by the landing and the downloads page.
// Every release carries these stable aliases, so the links never need the GitHub API.
const LATEST = "https://github.com/Blad3Mak3r/xhape/releases/latest/download/";
export const DOWNLOADS = {
  windows: LATEST + "Xhape-Windows-x64-setup.exe",
  appimage: LATEST + "Xhape-Linux-x86_64.AppImage",
  deb: LATEST + "Xhape-Linux-amd64.deb",
  rpm: LATEST + "Xhape-Linux-x86_64.rpm",
};

// Returns "windows", "mac", "deb", "rpm" or "linux" (a distribution we cannot tell), else "other".
// The user agent decides; userAgentData only helps when the user agent names no system.
export function detectPlatform(ua = navigator.userAgent, hint = navigator.userAgentData?.platform ?? "") {
  if (/Android|iPhone|iPad|iPod|CrOS|Mobile/i.test(ua)) return "other";
  if (/Windows/i.test(ua)) return "windows";
  if (/Macintosh|Mac OS X/i.test(ua)) return "mac";
  if (/Linux|X11/i.test(ua)) {
    if (/aarch64|arm/i.test(ua)) return "other";
    if (/Ubuntu|Debian|Mint|Pop!?_OS|elementary|Kali|Raspbian/i.test(ua)) return "deb";
    if (/Fedora|Red Hat|CentOS|Rocky|Alma|openSUSE|SUSE|Mageia/i.test(ua)) return "rpm";
    return "linux";
  }
  if (/^Windows/i.test(hint)) return "windows";
  if (/^macOS/i.test(hint)) return "mac";
  if (/^Linux/i.test(hint)) return "linux";
  return "other";
}
