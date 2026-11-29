use std::fs;
use std::path::Path;

use crate::Gpu;

pub(super) fn sample(gpus: &[Gpu]) -> Option<f32> {
    let cards = fs::read_dir("/sys/class/drm").ok()?;
    cards
        .filter_map(Result::ok)
        .filter(|entry| is_card(&entry.file_name().to_string_lossy()))
        .filter_map(|entry| sample_card(&entry.path(), gpus))
        .reduce(f32::max)
}

fn is_card(name: &str) -> bool {
    name.strip_prefix("card").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn sample_card(card: &Path, gpus: &[Gpu]) -> Option<f32> {
    let device = card.join("device");
    let vendor = hexadecimal(&fs::read_to_string(device.join("vendor")).ok()?)?;
    let model = hexadecimal(&fs::read_to_string(device.join("device")).ok()?)?;
    if !gpus
        .iter()
        .any(|gpu| gpu.vendor == vendor && gpu.device == model)
    {
        return None;
    }
    fs::read_to_string(device.join("gpu_busy_percent"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn hexadecimal(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_names_should_not_include_connectors() {
        assert!(is_card("card0"));
        assert!(is_card("card12"));
        assert!(!is_card("card0-HDMI-A-1"));
        assert!(!is_card("renderD128"));
    }

    #[test]
    fn hexadecimal_should_accept_the_sysfs_prefix() {
        assert_eq!(hexadecimal("0x10de\n"), Some(0x10de));
        assert_eq!(hexadecimal("1002"), Some(0x1002));
    }
}
