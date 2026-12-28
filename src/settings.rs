//! The choices from the tray menu, in a small text file beside the program.

use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, w};

const FILE: &str = "aeri-wallpaper.ini";

pub struct Settings {
    pub show: bool,
    pub bars: bool,
    pub pulse: bool,
    /// The cover with title and artist.
    pub cover: bool,
    pub main_only: bool,
    /// Aeri's "Background brightness" and "Background speed".
    pub brightness: f32,
    pub speed: f32,
}

impl Settings {
    pub fn load() -> Self {
        Self::read(&std::fs::read_to_string(crate::beside(FILE)).unwrap_or_default())
    }

    fn read(text: &str) -> Self {
        let get = |key: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).and_then(|(_, v)| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
        let on = |key, usual| get(key).map_or(usual, |v| v != 0.0);
        Self { show: on("show", true), bars: on("bars", true), pulse: on("pulse", true), cover: on("cover", true), main_only: on("main_only", false), brightness: get("brightness").unwrap_or(1.1).clamp(0.1, 1.5), speed: get("speed").unwrap_or(1.25).clamp(0.0, 5.0) }
    }

    fn text(&self) -> String {
        format!("show={}\r\nbars={}\r\npulse={}\r\ncover={}\r\nmain_only={}\r\nbrightness={}\r\nspeed={}\r\n", self.show as u8, self.bars as u8, self.pulse as u8, self.cover as u8, self.main_only as u8, self.brightness, self.speed)
    }

    pub fn save(&self) {
        if let Err(e) = std::fs::write(crate::beside(FILE), self.text()) {
            crate::log(&format!("settings: {e}"));
        }
    }
}

const RUN: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: windows::core::PCWSTR = w!("AeriWallpaper");

pub fn autostart() -> bool {
    // SAFETY: only asks whether the value is there.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

pub fn set_autostart(on: bool) {
    // SAFETY: the string outlives the call, passed with its size including the end.
    let done = unsafe {
        if on {
            let line = HSTRING::from(format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(line.as_ptr() as _), (line.len() as u32 + 1) * 2)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
        }
    };
    if let Err(e) = done.ok() {
        crate::log(&format!("autostart: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn choices_come_back_and_nonsense_is_ignored() {
        let mut s = Settings::read("bars=x\nnonsense\nbrightness=NaN");
        assert!(s.bars && s.show && !s.main_only && s.brightness == 1.1);
        (s.bars, s.main_only, s.brightness) = (false, true, 0.5);
        let s = Settings::read(&s.text());
        assert!(!s.bars && s.main_only && s.brightness == 0.5 && s.speed == 1.25);
    }
}
