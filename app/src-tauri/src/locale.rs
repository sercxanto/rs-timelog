//! The language selected by the desktop session.

#[cfg(target_os = "macos")]
pub(crate) fn desktop_locale() -> Option<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .firstObject()
        .map(|language| language.to_string())
}

#[cfg(target_os = "windows")]
pub(crate) fn desktop_locale() -> Option<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    let (mut count, mut size) = (0, 0);
    // Passing a null buffer asks Win32 for the necessary size, including terminators.
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, null_mut(), &mut size) }
        == 0
    {
        return None;
    }
    let mut locales = vec![0; size as usize];
    // The destination has the requested capacity. Win32 writes a list of nul-terminated names.
    if unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            locales.as_mut_ptr(),
            &mut size,
        )
    } == 0
    {
        return None;
    }
    let locale = locales.split(|&unit| unit == 0).next()?;
    String::from_utf16(locale)
        .ok()
        .filter(|locale| !locale.is_empty())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn desktop_locale() -> Option<String> {
    // These are set by the login session, including when a desktop launcher starts the app.
    unix_locale(|key| std::env::var(key).ok())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn unix_locale(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let base = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| var(key).filter(|value| !value.is_empty()));
    if matches!(base.as_deref(), Some("C" | "POSIX")) {
        return base;
    }
    var("LANGUAGE")
        .and_then(|value| {
            value
                .split(':')
                .find(|locale| !locale.is_empty())
                .map(str::to_owned)
        })
        .or(base)
}

#[cfg(all(test, not(any(target_os = "macos", target_os = "windows"))))]
mod tests {
    use super::unix_locale;

    #[test]
    fn uses_the_desktop_message_locale_before_other_regional_settings() {
        for (vars, expected) in [
            (
                vec![("LC_MESSAGES", "de_AT.UTF-8"), ("LANG", "en_GB.UTF-8")],
                "de_AT.UTF-8",
            ),
            (vec![("LANGUAGE", "de:en"), ("LANG", "en_GB.UTF-8")], "de"),
            (vec![("LC_ALL", "C"), ("LANGUAGE", "de:en")], "C"),
        ] {
            assert_eq!(
                unix_locale(|key| vars
                    .iter()
                    .find(|(name, _)| key == *name)
                    .map(|(_, value)| value.to_string()))
                .as_deref(),
                Some(expected)
            );
        }
    }
}
