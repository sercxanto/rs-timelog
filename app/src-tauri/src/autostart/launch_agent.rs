//! The app's launchd label, plist and external disable status.
use plist::{Dictionary, Value};
use std::{io, path::Path};

pub(super) const LABEL: &str = "rs-timelog";

pub(super) fn serialize(program: &str, bundle_id: &str) -> io::Result<Vec<u8>> {
    let mut agent = Dictionary::new();
    agent.insert("Label".into(), Value::String(LABEL.into()));
    agent.insert(
        "ProgramArguments".into(),
        Value::Array(vec![Value::String(program.into())]),
    );
    agent.insert(
        "AssociatedBundleIdentifiers".into(),
        Value::Array(vec![Value::String(bundle_id.into())]),
    );
    agent.insert("RunAtLoad".into(), Value::Boolean(true));
    let mut output = Vec::new();
    Value::Dictionary(agent)
        .to_writer_xml(&mut output)
        .map_err(io::Error::other)?;
    Ok(output)
}

/// Returns the launch target and plist disable default for our agent.
pub(super) fn registration(data: &[u8]) -> io::Result<Option<(String, bool)>> {
    let Ok(Value::Dictionary(agent)) = Value::from_reader(io::Cursor::new(data)) else {
        return Ok(None);
    };
    if agent.get("Label").and_then(Value::as_string) != Some(LABEL)
        || agent.get("RunAtLoad").and_then(Value::as_boolean) != Some(true)
    {
        return Ok(None);
    }
    let arguments = agent.get("ProgramArguments").and_then(Value::as_array);
    let program = match agent.get("Program") {
        Some(value) => value.as_string(),
        None => arguments
            .and_then(|arguments| arguments.first())
            .and_then(Value::as_string),
    };
    let Some(program) = program.filter(|program| Path::new(program).is_absolute()) else {
        return Ok(None);
    };
    if arguments.is_some_and(|arguments| arguments.iter().any(|arg| arg.as_string().is_none())) {
        return Ok(None);
    }
    if agent.contains_key("LimitLoadToSessionType") || agent.contains_key("LimitLoadToHosts") {
        return Err(io::Error::other(
            "Cannot verify the launch agent's session or host restriction",
        ));
    }
    let disabled = match agent.get("Disabled") {
        Some(Value::Boolean(disabled)) => *disabled,
        None => false,
        _ => return Ok(None),
    };
    Ok(Some((program.to_owned(), disabled)))
}

pub(super) fn disabled_override(output: &str) -> io::Result<Option<bool>> {
    let output = output.trim();
    let body = output
        .strip_prefix("disabled services = {")
        .and_then(|output| output.strip_suffix('}'))
        .ok_or_else(unknown_status)?;
    for line in body.lines().map(str::trim) {
        let Some(status) = line.strip_prefix("\"rs-timelog\"") else {
            continue;
        };
        return match status.strip_prefix(" => ") {
            Some("disabled" | "true") => Ok(Some(true)),
            Some("enabled" | "false") => Ok(Some(false)),
            _ => Err(unknown_status()),
        };
    }
    Ok(None)
}

fn unknown_status() -> io::Error {
    io::Error::other("The launchd disable status could not be verified")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_executable_paths_with_xml_special_characters() {
        let path = "/Applications/Time & Reports <2026>.app/Contents/MacOS/rs-timelog";
        let data = serialize(path, "io.github.sercxanto.rs-timelog").unwrap();
        assert_eq!(registration(&data).unwrap(), Some((path.into(), false)));
        let xml = String::from_utf8(data).unwrap();
        assert!(xml.contains("Time &amp; Reports &lt;2026&gt;.app"));
        assert!(
            registration(xml.replace("&amp;", "&").as_bytes())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn distinguishes_external_overrides_and_an_unknown_launchctl_format() {
        for (value, expected) in [
            ("disabled", true),
            ("true", true),
            ("enabled", false),
            ("false", false),
        ] {
            let output = format!("disabled services = {{\n \"rs-timelog\" => {value}\n}}\n");
            assert_eq!(disabled_override(&output).unwrap(), Some(expected));
        }
        assert_eq!(
            disabled_override("disabled services = {\n \"unrelated\" => disabled\n}").unwrap(),
            None
        );
        assert!(disabled_override("unknown output").is_err());
        assert!(disabled_override("disabled services = {\n \"rs-timelog\" => pending\n}").is_err());
    }
}
