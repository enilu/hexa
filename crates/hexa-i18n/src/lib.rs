//! UI-only translations. This crate never processes vault records or passwords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Chinese,
    Japanese,
}

impl Language {
    pub fn from_tag(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase();
        if tag.starts_with("zh") {
            Self::Chinese
        } else if tag.starts_with("ja") {
            Self::Japanese
        } else {
            Self::English
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Chinese => "zh-CN",
            Self::Japanese => "ja",
        }
    }
}
include!("catalog.rs");

pub fn text(language: Language, key: &str) -> &'static str {
    lookup(language, key)
        .or_else(|| lookup(Language::English, key))
        .unwrap_or("[missing translation]")
}

/// Substitute values in one pass so braces inside user text stay untouched.
pub fn format_text(language: Language, key: &str, arguments: &[(&str, String)]) -> String {
    let mut remaining = text(language, key);
    let mut result = String::new();
    while let Some(open) = remaining.find('{') {
        result.push_str(&remaining[..open]);
        let Some(close) = remaining[open..].find('}').map(|i| i + open) else {
            result.push_str(&remaining[open..]);
            return result;
        };
        let name = &remaining[open + 1..close];
        if let Some((_, value)) = arguments.iter().find(|(key, _)| *key == name) {
            result.push_str(value);
        } else {
            result.push_str(&remaining[open..=close]);
        }
        remaining = &remaining[close + 1..];
    }
    result.push_str(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_tags_and_catalogs_are_complete() {
        assert_eq!(Language::from_tag("ja-JP"), Language::Japanese);
        assert_eq!(Language::from_tag("zh-Hans-CN"), Language::Chinese);
        assert_eq!(Language::from_tag("fr-FR"), Language::English);
        for key in KEYS {
            for lang in [Language::English, Language::Chinese, Language::Japanese] {
                assert!(lookup(lang, key).is_some_and(|value| !value.is_empty()));
            }
        }
    }
    #[test]
    fn placeholder_values_are_never_translated_or_reprocessed() {
        let value = "設定 {name} 密码 🗝️".to_string();
        let output = format_text(
            Language::English,
            "ui_027_delete_name",
            &[("name", value.clone())],
        );
        assert_eq!(output, format!("Delete “{value}”?"));
    }
}
