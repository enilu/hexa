//! Non-secret UI preferences, stored separately from the encrypted vault.
use hexa_i18n::Language;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Mutex,
    },
};

static CURRENT: AtomicU8 = AtomicU8::new(0);
static SELECTED: AtomicU8 = AtomicU8::new(0);
static PREFERENCE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn system_language() -> Language {
    let mut buffer = [0u16; 85];
    let length = unsafe {
        windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    if length > 1 {
        Language::from_tag(&String::from_utf16_lossy(&buffer[..length as usize - 1]))
    } else {
        Language::English
    }
}
fn language_for(code: &str) -> Language {
    if code == "system" {
        system_language()
    } else {
        Language::from_tag(code)
    }
}
fn apply(code: &str) {
    let language = language_for(code);
    CURRENT.store(
        match language {
            Language::English => 0,
            Language::Chinese => 1,
            Language::Japanese => 2,
        },
        Ordering::Relaxed,
    );
    SELECTED.store(
        match code {
            "en" => 1,
            "zh-CN" => 2,
            "ja" => 3,
            _ => 0,
        },
        Ordering::Relaxed,
    );
    gpui_kit::component::set_locale(language.tag());
}
pub fn init(directory: &Path) {
    let path = directory.join("ui-language");
    let code = std::fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= 16)
        .and_then(|_| std::fs::read_to_string(&path).ok())
        .filter(|c| valid(c))
        .unwrap_or_else(|| "system".into());
    *PREFERENCE.lock().unwrap() = Some(path);
    apply(&code);
}
pub fn valid(code: &str) -> bool {
    matches!(code, "system" | "en" | "zh-CN" | "ja")
}
pub fn selection() -> &'static str {
    match SELECTED.load(Ordering::Relaxed) {
        1 => "en",
        2 => "zh-CN",
        3 => "ja",
        _ => "system",
    }
}
pub fn set(code: &str) -> Result<(), &'static str> {
    if !valid(code) {
        return Err(tr("ui_language_saved_error"));
    }
    let guard = PREFERENCE.lock().unwrap();
    let path = guard
        .as_ref()
        .ok_or_else(|| tr("ui_language_saved_error"))?;
    std::fs::write(path, code).map_err(|_| tr("ui_language_saved_error"))?;
    apply(code);
    Ok(())
}
pub fn current() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::Chinese,
        2 => Language::Japanese,
        _ => Language::English,
    }
}
pub fn font_family() -> &'static str {
    match current() {
        Language::English => "Segoe UI",
        Language::Chinese => "Microsoft YaHei UI",
        Language::Japanese => "Yu Gothic UI",
    }
}
pub fn tr(key: &str) -> &'static str {
    hexa_i18n::text(current(), key)
}
pub fn tx(key: &str, args: &[(&str, String)]) -> String {
    hexa_i18n::format_text(current(), key, args)
}

/// Translate only operation messages, never saved record fields.
pub fn error(message: String) -> String {
    if let Some(detail) = message.strip_prefix("Invalid input: ") {
        return format!("{} {}", tr("ui_invalid_input_prefix"), error(detail.into()));
    }
    hexa_i18n::message_key(&message)
        .map(|key| tr(key).to_owned())
        .unwrap_or(message)
}
