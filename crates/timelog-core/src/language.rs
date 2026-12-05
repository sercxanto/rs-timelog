//! Supported languages and resolution of the current language.

/// Language of app-provided text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    De,
}

impl Language {
    pub fn resolve(saved: Option<&str>, locale: Option<&str>) -> Self {
        match saved {
            Some("de") => Self::De,
            Some(_) => Self::En,
            None => {
                let code = locale.and_then(|locale| locale.split(['-', '_', '.', '@']).next());
                if code.is_some_and(|code| code.eq_ignore_ascii_case("de")) {
                    Self::De
                } else {
                    Self::En
                }
            }
        }
    }

    pub fn category_label(self, category: Option<&str>) -> &str {
        category.unwrap_or(match self {
            Self::En => "No category",
            Self::De => "Ohne Kategorie",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn explicit_language_overrides_system_and_unknown_values_use_english() {
        for (saved, system, expected) in [
            (None, Some("de-AT"), Language::De),
            (None, Some("de_DE.UTF-8"), Language::De),
            (None, Some("en-GB"), Language::En),
            (None, Some("fr-FR"), Language::En),
            (None, None, Language::En),
            (Some("de"), Some("en-GB"), Language::De),
            (Some("en"), Some("de-AT"), Language::En),
            (Some("legacy"), Some("de-AT"), Language::En),
        ] {
            assert_eq!(Language::resolve(saved, system), expected);
        }
    }
}
