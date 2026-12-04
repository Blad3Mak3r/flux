//! Hardware acceleration and graphics API preferences of the app's webview.
//!
//! Xhape draws nothing with a graphics API of its own: the system's webview does (WebView2 on
//! Windows, WebKitGTK on Linux, WKWebView on macOS). What can be chosen is how that engine starts,
//! and it is fixed when the first window is created, so a change needs a restart. The choice is the
//! app's, not the project's, and lives in `graphics.json` in the app data folder. A file that is
//! missing or unreadable means the defaults, never an error: a show must not fail to start because
//! of it. `--safe-graphics` (or `XHAPE_SAFE_GRAPHICS=1`) ignores the file for one run, for a driver
//! that leaves the window blank. On Linux two more choices exist: whether WebKitGTK's DMA-BUF
//! renderer is used (`Auto` detects the GPU and turns it off where it is known to misbehave) and the
//! graphics backend of the video output. A variable already set in the environment always wins.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

const FILE_NAME: &str = "graphics.json";
/// The app's identifier (`tauri.conf.json`), which names its folder in the system's app data.
pub(crate) const IDENTIFIER: &str = "app.xhape.desktop";

/// The graphics API the webview draws through, on the systems that let one be chosen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GraphicsApi {
    /// The system's choice.
    #[default]
    Auto,
    /// Direct3D 11.
    D3d11,
    /// Direct3D 12 (through Direct3D 11 on 12).
    D3d12,
    OpenGl,
    /// Experimental, and only as good as the driver.
    Vulkan,
}

/// A setting that can be forced either way or left to the app.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Switch {
    #[default]
    Auto,
    On,
    Off,
}

/// The graphics backend of the video output (wgpu), on Linux.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputBackend {
    #[default]
    Auto,
    Vulkan,
    OpenGl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GraphicsPrefs {
    /// Off draws on the processor, which is slower but works with any driver.
    pub hardware_acceleration: bool,
    pub api: GraphicsApi,
    /// Whether WebKitGTK's DMA-BUF renderer is used (Linux).
    pub dmabuf: Switch,
    /// The backend of the video output (Linux).
    pub output_backend: OutputBackend,
}

impl Default for GraphicsPrefs {
    fn default() -> Self {
        Self {
            hardware_acceleration: true,
            api: GraphicsApi::Auto,
            dmabuf: Switch::Auto,
            output_backend: OutputBackend::Auto,
        }
    }
}

/// What the system's webview lets the app choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Other
        }
    }

    /// Whether acceleration can be switched off. macOS always draws with Metal.
    pub fn acceleration_configurable(self) -> bool {
        self != Self::Other
    }

    /// Whether the DMA-BUF renderer of the webview can be chosen: only WebKitGTK has one.
    pub fn dmabuf_configurable(self) -> bool {
        self == Self::Linux
    }

    /// The backends the video output can be told to use.
    pub fn output_backends(self) -> &'static [OutputBackend] {
        match self {
            Self::Linux => &[
                OutputBackend::Auto,
                OutputBackend::Vulkan,
                OutputBackend::OpenGl,
            ],
            Self::Windows | Self::Other => &[OutputBackend::Auto],
        }
    }

    /// The APIs that can be picked. Only WebView2 takes one; the rest follow the system.
    pub fn apis(self) -> &'static [GraphicsApi] {
        match self {
            Self::Windows => &[
                GraphicsApi::Auto,
                GraphicsApi::D3d11,
                GraphicsApi::D3d12,
                GraphicsApi::OpenGl,
                GraphicsApi::Vulkan,
            ],
            Self::Linux | Self::Other => &[GraphicsApi::Auto],
        }
    }
}

/// `prefs` as this system can honour them: what it cannot choose goes back to the default.
pub fn normalize(prefs: GraphicsPrefs, platform: Platform) -> GraphicsPrefs {
    GraphicsPrefs {
        hardware_acceleration: prefs.hardware_acceleration || !platform.acceleration_configurable(),
        api: if platform.apis().contains(&prefs.api) {
            prefs.api
        } else {
            GraphicsApi::Auto
        },
        dmabuf: if platform.dmabuf_configurable() {
            prefs.dmabuf
        } else {
            Switch::Auto
        },
        output_backend: if platform.output_backends().contains(&prefs.output_backend) {
            prefs.output_backend
        } else {
            OutputBackend::Auto
        },
    }
}

/// Why the DMA-BUF renderer is off by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DmabufReason {
    OldIntel,
    Nvidia,
    Virtual,
    NoRenderNode,
}

/// What `Switch::Auto` resolves to for the DMA-BUF renderer on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DmabufAuto {
    pub enabled: bool,
    /// Set when `enabled` is false.
    pub reason: Option<DmabufReason>,
}

/// One graphics device as the kernel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Gpu {
    vendor: u32,
    device: u32,
    driver: String,
}

/// The graphics hardware of this machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Detection {
    gpus: Vec<Gpu>,
    render_node: bool,
}

const VIRTUAL_DRIVERS: [&str; 8] = [
    "virtio_gpu",
    "vmwgfx",
    "qxl",
    "vboxvideo",
    "bochs-drm",
    "bochs",
    "cirrus",
    "cirrus-qemu",
];

/// Whether the DMA-BUF renderer is worth using on `detection`'s hardware.
fn dmabuf_auto(detection: &Detection) -> DmabufAuto {
    let gpus = &detection.gpus;
    let off = |reason| DmabufAuto {
        enabled: false,
        reason: Some(reason),
    };
    if !detection.render_node {
        off(DmabufReason::NoRenderNode)
    } else if gpus.iter().any(|gpu| gpu.driver == "nvidia") {
        off(DmabufReason::Nvidia)
    } else if gpus
        .iter()
        .any(|gpu| VIRTUAL_DRIVERS.contains(&gpu.driver.as_str()))
    {
        off(DmabufReason::Virtual)
    } else if gpus.iter().any(|gpu| {
        gpu.vendor == 0x8086
            && (xhape_render::intel_gen7(gpu.vendor, gpu.device) || gpu.device >> 8 == 0x01)
    }) {
        off(DmabufReason::OldIntel)
    } else {
        DmabufAuto {
            enabled: true,
            reason: None,
        }
    }
}

/// What `OutputBackend::Auto` picks: OpenGL when every GPU is an Intel Gen7, as `xhape-render` does.
fn output_auto(detection: &Detection) -> OutputBackend {
    let gen7 = !detection.gpus.is_empty()
        && detection
            .gpus
            .iter()
            .all(|gpu| xhape_render::intel_gen7(gpu.vendor, gpu.device));
    if gen7 {
        OutputBackend::OpenGl
    } else {
        OutputBackend::Vulkan
    }
}

fn read_hex(path: &Path) -> Option<u32> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim();
    u32::from_str_radix(text.strip_prefix("0x").unwrap_or(text), 16).ok()
}

/// Reads the graphics devices from sysfs. What cannot be read is left out.
fn read_detection() -> Detection {
    let mut gpus = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let digits = name.strip_prefix("card").unwrap_or("");
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let device = entry.path().join("device");
            let (Some(vendor), Some(id)) = (
                read_hex(&device.join("vendor")),
                read_hex(&device.join("device")),
            ) else {
                continue;
            };
            let driver = fs::read_link(device.join("driver"))
                .ok()
                .and_then(|link| link.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            gpus.push(Gpu {
                vendor,
                device: id,
                driver,
            });
        }
    }
    let render_node = fs::read_dir("/dev/dri").is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("renderD"))
    });
    Detection { gpus, render_node }
}

fn detection() -> &'static Detection {
    static DETECTION: OnceLock<Detection> = OnceLock::new();
    DETECTION.get_or_init(read_detection)
}

/// The arguments WebView2 (Chromium) is started with.
fn webview2_arguments(prefs: GraphicsPrefs) -> String {
    let mut args = Vec::new();
    if !prefs.hardware_acceleration {
        args.push("--disable-gpu");
    } else if let Some(angle) = match prefs.api {
        GraphicsApi::Auto => None,
        GraphicsApi::D3d11 => Some("--use-angle=d3d11"),
        GraphicsApi::D3d12 => Some("--use-angle=d3d11on12"),
        GraphicsApi::OpenGl => Some("--use-angle=gl"),
        GraphicsApi::Vulkan => Some("--use-angle=vulkan"),
    } {
        args.push(angle);
    }
    args.join(" ")
}

/// The environment variables that set `prefs` up for `platform`, as `(name, value)`.
/// `dmabuf_auto` is whether the DMA-BUF renderer is wanted when the preference is `Auto`.
pub fn environment(
    prefs: GraphicsPrefs,
    platform: Platform,
    dmabuf_auto: bool,
) -> Vec<(&'static str, String)> {
    let mut vars = match platform {
        Platform::Windows => {
            let args = webview2_arguments(prefs);
            if args.is_empty() {
                Vec::new()
            } else {
                vec![("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", args)]
            }
        }
        Platform::Linux if !prefs.hardware_acceleration => vec![
            ("WEBKIT_DISABLE_COMPOSITING_MODE", "1".to_owned()),
            ("WEBKIT_DISABLE_DMABUF_RENDERER", "1".to_owned()),
            ("LIBGL_ALWAYS_SOFTWARE", "1".to_owned()),
        ],
        // WebKitGTK's DMA-BUF renderer glitches or blanks the window on some drivers. `merged` leaves
        // a variable the user set alone, so `WEBKIT_DISABLE_DMABUF_RENDERER=0` still opts in.
        Platform::Linux => {
            let wanted = match prefs.dmabuf {
                Switch::Auto => dmabuf_auto,
                Switch::On => true,
                Switch::Off => false,
            };
            if wanted {
                Vec::new()
            } else {
                vec![("WEBKIT_DISABLE_DMABUF_RENDERER", "1".to_owned())]
            }
        }
        Platform::Other => Vec::new(),
    };
    match prefs.output_backend {
        OutputBackend::Auto => {}
        OutputBackend::Vulkan => vars.push(("WGPU_BACKEND", "vulkan".to_owned())),
        OutputBackend::OpenGl => vars.push(("WGPU_BACKEND", "gl".to_owned())),
    }
    vars
}

/// What to set `name` to given what it is already, or `None` to leave it. Arguments for WebView2
/// are added to those a user already set; any other variable the user set is theirs.
fn merged(existing: Option<&str>, name: &str, value: &str) -> Option<String> {
    match existing.filter(|existing| !existing.trim().is_empty()) {
        None => Some(value.to_owned()),
        Some(existing) if name == "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS" => {
            Some(format!("{existing} {value}"))
        }
        Some(_) => None,
    }
}

/// Where the preferences are kept. It is computed from the system's app data folder and the app's
/// identifier, because it is needed before Tauri has an `AppHandle`.
fn prefs_file() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join(IDENTIFIER).join(FILE_NAME))
}

/// The preferences in `file`, or the defaults when there are none or they cannot be read.
fn load(file: &Path) -> GraphicsPrefs {
    fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes through a temporary file, so a failed write leaves the old preferences as they were.
fn save(file: &Path, prefs: &GraphicsPrefs) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let tmp = file.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(prefs).map_err(io::Error::other)?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, file).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// Whether this run ignores the saved preferences.
fn safe_mode(args: impl IntoIterator<Item = OsString>, env: Option<OsString>) -> bool {
    env.is_some_and(|value| !value.is_empty() && value != "0")
        || args.into_iter().any(|arg| arg == "--safe-graphics")
}

/// What this run started the webview with.
#[derive(Debug, Clone, Copy)]
struct Effective {
    prefs: GraphicsPrefs,
    safe_mode: bool,
}

static EFFECTIVE: OnceLock<Effective> = OnceLock::new();

/// Sets the webview up from the saved preferences. Call it first thing in `run`, before any thread
/// or window exists: the environment can only be changed safely then, and the webview reads it
/// once, when it is created.
pub fn apply_early() {
    let platform = Platform::current();
    let safe = safe_mode(
        std::env::args_os().skip(1),
        std::env::var_os("XHAPE_SAFE_GRAPHICS"),
    );
    let saved = if safe {
        GraphicsPrefs::default()
    } else {
        prefs_file().map_or_else(GraphicsPrefs::default, |file| load(&file))
    };
    let prefs = normalize(saved, platform);
    let auto_enabled = platform != Platform::Linux || dmabuf_auto(detection()).enabled;
    for (name, value) in environment(prefs, platform, auto_enabled) {
        let existing = std::env::var(name).ok();
        if let Some(next) = merged(existing.as_deref(), name, &value) {
            // SAFETY: called first thing in `run`, before any thread exists.
            unsafe { std::env::set_var(name, next) };
        }
    }
    let _ = EFFECTIVE.set(Effective {
        prefs,
        safe_mode: safe,
    });
}

/// One line for the log: what the webview was started with.
pub fn describe() -> String {
    let effective = EFFECTIVE.get().copied().unwrap_or(Effective {
        prefs: GraphicsPrefs::default(),
        safe_mode: false,
    });
    let linux = if Platform::current() == Platform::Linux {
        let auto = dmabuf_auto(detection());
        let resolved = match auto.reason {
            None => "on".to_owned(),
            Some(reason) => format!("off, {reason:?}"),
        };
        format!(
            ", dmabuf {:?} (auto: {resolved}), output backend {:?} (auto: {:?})",
            effective.prefs.dmabuf,
            effective.prefs.output_backend,
            output_auto(detection()),
        )
    } else {
        String::new()
    };
    format!(
        "graphics: acceleration {}, api {:?}{linux}{}",
        if effective.prefs.hardware_acceleration {
            "on"
        } else {
            "off"
        },
        effective.prefs.api,
        if effective.safe_mode {
            " (safe mode)"
        } else {
            ""
        }
    )
}

/// The preferences as the window shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsState {
    /// What is saved, which starts the webview the next time.
    pub saved: GraphicsPrefs,
    /// What this run started it with.
    pub effective: GraphicsPrefs,
    /// This run ignored the saved preferences.
    pub safe_mode: bool,
    pub acceleration_configurable: bool,
    pub apis: Vec<GraphicsApi>,
    pub dmabuf_configurable: bool,
    /// The backends the video output can be told to use; `auto` alone means there is no choice.
    pub output_backends: Vec<OutputBackend>,
    /// What `auto` means for the DMA-BUF renderer here; `None` where it cannot be chosen.
    pub dmabuf_auto: Option<DmabufAuto>,
    /// What `auto` picks for the video output here; `None` where it cannot be chosen.
    pub output_auto: Option<OutputBackend>,
    /// Saved and running differ: a restart is needed to see the change.
    pub restart_needed: bool,
}

fn state_for(
    saved: GraphicsPrefs,
    effective: Effective,
    platform: Platform,
    detection: &Detection,
) -> GraphicsState {
    let saved = normalize(saved, platform);
    let linux = platform == Platform::Linux;
    GraphicsState {
        saved,
        effective: effective.prefs,
        safe_mode: effective.safe_mode,
        acceleration_configurable: platform.acceleration_configurable(),
        apis: platform.apis().to_vec(),
        dmabuf_configurable: platform.dmabuf_configurable(),
        output_backends: platform.output_backends().to_vec(),
        dmabuf_auto: linux.then(|| dmabuf_auto(detection)),
        output_auto: linux.then(|| output_auto(detection)),
        restart_needed: saved != effective.prefs,
    }
}

pub fn state() -> GraphicsState {
    let platform = Platform::current();
    let effective = EFFECTIVE.get().copied().unwrap_or(Effective {
        prefs: GraphicsPrefs::default(),
        safe_mode: false,
    });
    let saved = prefs_file().map_or_else(GraphicsPrefs::default, |file| load(&file));
    let detection = if platform == Platform::Linux {
        detection()
    } else {
        &Detection::default()
    };
    state_for(saved, effective, platform, detection)
}

#[tauri::command]
pub fn graphics_get() -> GraphicsState {
    state()
}

/// Saves the preferences. They take effect when the app is restarted.
#[tauri::command]
pub fn graphics_set(prefs: GraphicsPrefs) -> Result<GraphicsState, String> {
    let file = prefs_file().ok_or("the app data folder is not known")?;
    save(&file, &normalize(prefs, Platform::current())).map_err(|err| err.to_string())?;
    log::info!("graphics: preferences saved, they apply after a restart");
    Ok(state())
}

/// Restarts the app, so the webview starts with the saved preferences.
#[tauri::command]
pub async fn graphics_restart(
    app: AppHandle,
    session: tauri::State<'_, crate::commands::SharedSession>,
    store: tauri::State<'_, crate::recovery::SharedRecoveries>,
    voice: tauri::State<'_, std::sync::Arc<crate::voice_commands::VoiceState>>,
) -> Result<(), String> {
    let _voice_transition = voice.begin_transition().map_err(|e| e.to_string())?;
    crate::recovery::transition(&session, &store, |s| {
        s.clear();
        Ok(())
    })
    .await
    .map_err(|err| err.to_string())?;
    log::info!("graphics: restarting to apply the preferences");
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs(hardware_acceleration: bool, api: GraphicsApi) -> GraphicsPrefs {
        GraphicsPrefs {
            hardware_acceleration,
            api,
            ..GraphicsPrefs::default()
        }
    }

    fn gpu(vendor: u32, device: u32, driver: &str) -> Detection {
        Detection {
            gpus: vec![Gpu {
                vendor,
                device,
                driver: driver.to_owned(),
            }],
            render_node: true,
        }
    }

    fn reason(detection: &Detection) -> Option<DmabufReason> {
        dmabuf_auto(detection).reason
    }

    #[test]
    fn defaults_should_be_accelerated_and_automatic_and_linux_skips_the_dmabuf_renderer() {
        assert_eq!(GraphicsPrefs::default(), prefs(true, GraphicsApi::Auto));
        assert!(environment(GraphicsPrefs::default(), Platform::Windows, true).is_empty());
        assert_eq!(
            environment(GraphicsPrefs::default(), Platform::Linux, false),
            [("WEBKIT_DISABLE_DMABUF_RENDERER", "1".to_owned())]
        );
    }

    #[test]
    fn windows_should_pass_the_api_to_webview2() {
        let args = |api| environment(prefs(true, api), Platform::Windows, true);
        assert!(args(GraphicsApi::Auto).is_empty());
        let one = |api| args(api).remove(0).1;
        assert_eq!(one(GraphicsApi::D3d11), "--use-angle=d3d11");
        assert_eq!(one(GraphicsApi::D3d12), "--use-angle=d3d11on12");
        assert_eq!(one(GraphicsApi::OpenGl), "--use-angle=gl");
        assert_eq!(one(GraphicsApi::Vulkan), "--use-angle=vulkan");
        assert_eq!(
            args(GraphicsApi::D3d11)[0].0,
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"
        );
    }

    #[test]
    fn windows_should_turn_the_gpu_off_and_ignore_the_api_then() {
        let set = environment(prefs(false, GraphicsApi::Vulkan), Platform::Windows, true);
        assert_eq!(
            set,
            [(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--disable-gpu".to_owned()
            )]
        );
    }

    #[test]
    fn linux_should_switch_acceleration_off_on_top_of_the_dmabuf_default() {
        let off = environment(prefs(false, GraphicsApi::Auto), Platform::Linux, true);
        let names: Vec<_> = off.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "WEBKIT_DISABLE_COMPOSITING_MODE",
                "WEBKIT_DISABLE_DMABUF_RENDERER",
                "LIBGL_ALWAYS_SOFTWARE"
            ]
        );
    }

    #[test]
    fn linux_should_follow_the_dmabuf_choice_and_resolve_auto_by_detection() {
        let with = |dmabuf, auto| {
            let chosen = GraphicsPrefs {
                dmabuf,
                ..GraphicsPrefs::default()
            };
            environment(chosen, Platform::Linux, auto)
        };
        let off = [("WEBKIT_DISABLE_DMABUF_RENDERER", "1".to_owned())];
        assert!(with(Switch::Auto, true).is_empty());
        assert_eq!(with(Switch::Auto, false), off);
        assert!(with(Switch::On, false).is_empty());
        assert_eq!(with(Switch::Off, true), off);
    }

    #[test]
    fn linux_should_pass_the_output_backend_even_without_acceleration() {
        let with = |hardware_acceleration, output_backend| GraphicsPrefs {
            hardware_acceleration,
            output_backend,
            ..GraphicsPrefs::default()
        };
        let wgpu = |chosen| environment(chosen, Platform::Linux, true);
        assert!(wgpu(with(true, OutputBackend::Auto)).is_empty());
        assert_eq!(
            wgpu(with(true, OutputBackend::Vulkan)),
            [("WGPU_BACKEND", "vulkan".to_owned())]
        );
        assert_eq!(
            wgpu(with(true, OutputBackend::OpenGl)),
            [("WGPU_BACKEND", "gl".to_owned())]
        );
        let software = wgpu(with(false, OutputBackend::OpenGl));
        assert_eq!(software.len(), 4);
        assert_eq!(software[3], ("WGPU_BACKEND", "gl".to_owned()));
    }

    #[test]
    fn detection_should_turn_the_dmabuf_renderer_off_where_it_misbehaves() {
        assert_eq!(
            reason(&gpu(0x10de, 0x2204, "nvidia")),
            Some(DmabufReason::Nvidia)
        );
        assert_eq!(
            reason(&gpu(0x1af4, 0x1050, "virtio_gpu")),
            Some(DmabufReason::Virtual)
        );
        assert_eq!(
            reason(&gpu(0x8086, 0x0A26, "i915")),
            Some(DmabufReason::OldIntel)
        );
        assert_eq!(
            reason(&gpu(0x8086, 0x0116, "i915")),
            Some(DmabufReason::OldIntel)
        );
        assert_eq!(
            reason(&Detection {
                render_node: false,
                ..gpu(0x1002, 0x73bf, "amdgpu")
            }),
            Some(DmabufReason::NoRenderNode)
        );
        assert!(dmabuf_auto(&gpu(0x8086, 0x9A49, "i915")).enabled);
        assert!(dmabuf_auto(&gpu(0x1002, 0x73bf, "amdgpu")).enabled);
        let unknown = Detection {
            gpus: Vec::new(),
            render_node: true,
        };
        assert!(dmabuf_auto(&unknown).enabled);
    }

    #[test]
    fn output_auto_should_pick_opengl_only_when_every_gpu_is_intel_gen7() {
        assert_eq!(
            output_auto(&gpu(0x8086, 0x0A26, "i915")),
            OutputBackend::OpenGl
        );
        assert_eq!(
            output_auto(&gpu(0x8086, 0x9A49, "i915")),
            OutputBackend::Vulkan
        );
        assert_eq!(output_auto(&Detection::default()), OutputBackend::Vulkan);
    }

    #[test]
    fn old_files_should_load_with_automatic_linux_choices() {
        let old: GraphicsPrefs =
            serde_json::from_str(r#"{"hardwareAcceleration":false,"api":"auto"}"#).unwrap();
        assert_eq!(
            (old.dmabuf, old.output_backend),
            (Switch::Auto, OutputBackend::Auto)
        );
        let json = serde_json::to_value(GraphicsPrefs {
            dmabuf: Switch::Off,
            output_backend: OutputBackend::OpenGl,
            ..GraphicsPrefs::default()
        })
        .unwrap();
        assert_eq!(json["dmabuf"], "off");
        assert_eq!(json["outputBackend"], "openGl");
    }

    #[test]
    fn macos_should_set_nothing() {
        assert!(environment(prefs(false, GraphicsApi::D3d11), Platform::Other, true).is_empty());
    }

    #[test]
    fn normalize_should_drop_what_the_system_cannot_choose() {
        assert_eq!(
            normalize(prefs(false, GraphicsApi::Vulkan), Platform::Linux),
            prefs(false, GraphicsApi::Auto)
        );
        assert_eq!(
            normalize(prefs(false, GraphicsApi::D3d11), Platform::Other),
            prefs(true, GraphicsApi::Auto)
        );
        assert_eq!(
            normalize(prefs(true, GraphicsApi::Vulkan), Platform::Windows),
            prefs(true, GraphicsApi::Vulkan)
        );
        let linux_only = GraphicsPrefs {
            dmabuf: Switch::Off,
            output_backend: OutputBackend::Vulkan,
            ..GraphicsPrefs::default()
        };
        assert_eq!(normalize(linux_only, Platform::Linux), linux_only);
        assert_eq!(
            normalize(linux_only, Platform::Windows),
            GraphicsPrefs::default()
        );
        assert_eq!(
            normalize(linux_only, Platform::Other),
            GraphicsPrefs::default()
        );
    }

    #[test]
    fn webview2_arguments_should_add_to_a_users_and_other_variables_should_be_left_alone() {
        let name = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        assert_eq!(
            merged(None, name, "--disable-gpu"),
            Some("--disable-gpu".into())
        );
        assert_eq!(
            merged(Some("  "), name, "--disable-gpu"),
            Some("--disable-gpu".into())
        );
        assert_eq!(
            merged(Some("--foo"), name, "--disable-gpu"),
            Some("--foo --disable-gpu".into())
        );
        assert_eq!(merged(None, "LIBGL_ALWAYS_SOFTWARE", "1"), Some("1".into()));
        assert_eq!(merged(Some("0"), "LIBGL_ALWAYS_SOFTWARE", "1"), None);
    }

    #[test]
    fn preferences_should_round_trip_in_camel_case_and_fill_what_is_missing() {
        let json = serde_json::to_value(prefs(false, GraphicsApi::D3d12)).unwrap();
        assert_eq!(json["hardwareAcceleration"], false);
        assert_eq!(json["api"], "d3d12");
        assert_eq!(
            serde_json::from_value::<GraphicsPrefs>(json).unwrap(),
            prefs(false, GraphicsApi::D3d12)
        );
        let partial: GraphicsPrefs = serde_json::from_str(r#"{"api":"openGl"}"#).unwrap();
        assert_eq!(partial, prefs(true, GraphicsApi::OpenGl));
    }

    #[test]
    fn load_should_give_the_defaults_for_a_missing_or_unreadable_file() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load(&dir.path().join("nothing.json")),
            GraphicsPrefs::default()
        );
        let broken = dir.path().join("broken.json");
        fs::write(&broken, "{ not json").unwrap();
        assert_eq!(load(&broken), GraphicsPrefs::default());
        let unknown = dir.path().join("unknown.json");
        fs::write(&unknown, r#"{"api":"metal"}"#).unwrap();
        assert_eq!(load(&unknown), GraphicsPrefs::default());
    }

    #[test]
    fn save_should_write_what_load_reads_and_create_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app").join(FILE_NAME);
        save(&file, &prefs(false, GraphicsApi::OpenGl)).unwrap();
        assert_eq!(load(&file), prefs(false, GraphicsApi::OpenGl));
        assert!(!file.with_extension("json.tmp").exists());
    }

    #[test]
    fn safe_mode_should_come_from_the_flag_or_the_variable() {
        let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(!safe_mode(args(&["show.xhape"]), None));
        assert!(safe_mode(args(&["--safe-graphics"]), None));
        assert!(safe_mode(args(&[]), Some("1".into())));
        assert!(!safe_mode(args(&[]), Some("0".into())));
        assert!(!safe_mode(args(&[]), Some("".into())));
    }

    #[test]
    fn state_should_ask_for_a_restart_only_when_saved_and_running_differ() {
        let running = Effective {
            prefs: prefs(true, GraphicsApi::Auto),
            safe_mode: false,
        };
        assert!(
            !state_for(
                prefs(true, GraphicsApi::Auto),
                running,
                Platform::Windows,
                &Detection::default()
            )
            .restart_needed
        );
        assert!(
            state_for(
                prefs(false, GraphicsApi::Auto),
                running,
                Platform::Windows,
                &Detection::default()
            )
            .restart_needed
        );
        // What the system cannot choose is not a difference.
        assert!(
            !state_for(
                prefs(true, GraphicsApi::Vulkan),
                running,
                Platform::Linux,
                &Detection::default()
            )
            .restart_needed
        );
    }

    #[test]
    fn prefs_file_should_be_in_a_folder_named_after_the_app() {
        if let Some(file) = prefs_file() {
            assert!(file.ends_with(Path::new(IDENTIFIER).join(FILE_NAME)));
        }
    }
}
