//! The app's launchd label, plist and external disable status.
use plist::{Dictionary, Value};
use serde::Deserialize;
use std::{
    io,
    path::{Path, PathBuf},
};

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

/// Read the Disabled default without probing the registered executable.
pub(super) fn registration(data: &[u8]) -> io::Result<bool> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid login launch agent");
    let agent = Value::from_reader(io::Cursor::new(data)).map_err(|_| invalid())?;
    let agent = agent.as_dictionary().ok_or_else(invalid)?;
    if agent.get("Label").and_then(Value::as_string) != Some(LABEL)
        || agent.get("RunAtLoad").and_then(Value::as_boolean) != Some(true)
    {
        return Err(invalid());
    }
    let arguments = agent
        .get("ProgramArguments")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    // These are macOS paths even when tests run on Windows.
    if !arguments
        .first()
        .and_then(Value::as_string)
        .is_some_and(|path| path.starts_with('/'))
        || arguments.iter().any(|arg| arg.as_string().is_none())
    {
        return Err(invalid());
    }
    match agent.get("Disabled") {
        Some(Value::Boolean(disabled)) => Ok(*disabled),
        None => Ok(false),
        _ => Err(invalid()),
    }
}

#[derive(Debug)]
pub(super) struct ApprovalBlocked;

impl std::fmt::Display for ApprovalBlocked {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("macOS has disabled this launch agent")
    }
}

impl std::error::Error for ApprovalBlocked {}

pub(super) fn ensure_allowed(disabled: Option<bool>) -> io::Result<()> {
    if disabled == Some(true) {
        return Err(io::Error::other(ApprovalBlocked));
    }
    Ok(())
}

pub(super) fn durable_location(program: &Path, image_mounts: &[PathBuf]) -> bool {
    const TEMPORARY: &[&str] = &[
        "/private/var/folders",
        "/var/folders",
        "/private/tmp",
        "/tmp",
        "/private/var/tmp",
        "/var/tmp",
    ];
    !TEMPORARY.iter().any(|root| program.starts_with(root))
        && !image_mounts.iter().any(|mount| program.starts_with(mount))
}

/// The `hdiutil info -plist` inventory includes mounted filesystems and
/// unmounted entities, such as a disk-image partition map.
pub(super) fn image_mount_points(data: &[u8]) -> io::Result<Vec<PathBuf>> {
    #[derive(Deserialize)]
    struct Inventory {
        images: Vec<Image>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Image {
        system_entities: Vec<Entity>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Entity {
        mount_point: Option<String>,
    }

    let inventory: Inventory = plist::from_bytes(data).map_err(io::Error::other)?;
    inventory
        .images
        .into_iter()
        .flat_map(|image| image.system_entities)
        .filter_map(|entity| entity.mount_point)
        .map(|mount| {
            if mount.starts_with('/') {
                Ok(mount.into())
            } else {
                Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "A disk image reported a relative mount point",
                ))
            }
        })
        .collect()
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
    fn rejects_temporary_paths_but_accepts_installed_locations_and_permanent_volumes() {
        let app = "rs-timelog.app/Contents/MacOS/rs-timelog";
        let mounts = [
            std::path::PathBuf::from("/Volumes/Time Installer"),
            std::path::PathBuf::from("/Users/someone/CustomMount"),
        ];
        for (root, durable) in [
            (
                "/private/var/folders/ab/cdef/T/AppTranslocation/UUID/d",
                false,
            ),
            ("/var/folders/ab/cdef/T/AppTranslocation/UUID/d", false),
            ("/Volumes/Time Installer", false),
            ("/Users/someone/CustomMount", false),
            ("/private/tmp/synthetic", false),
            ("/Applications", true),
            ("/Users/someone/Applications", true),
            ("/Volumes/Permanent Disk/Applications", true),
            ("/Volumes/Time Installer Backup", true),
        ] {
            let program = Path::new(root).join(app);
            assert_eq!(durable_location(&program, &mounts), durable, "{root}");
        }
    }

    #[test]
    fn reads_standard_and_custom_image_mounts_while_ignoring_unmounted_entities() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>images</key><array><dict>
<key>system-entities</key><array>
<dict><key>dev-entry</key><string>/dev/disk4</string></dict>
<dict><key>mount-point</key><string>/Volumes/A &amp; B</string></dict>
<dict><key>mount-point</key><string>/Users/example/CustomMount</string></dict>
</array></dict></array></dict></plist>"#;
        assert_eq!(
            image_mount_points(xml).unwrap(),
            [
                PathBuf::from("/Volumes/A & B"),
                PathBuf::from("/Users/example/CustomMount")
            ]
        );
        assert!(image_mount_points(b"Invalid inventory").is_err());
    }

    #[test]
    fn round_trips_executable_paths_with_xml_special_characters() {
        let path = "/Applications/Time & Reports <2026>.app/Contents/MacOS/rs-timelog";
        let data = serialize(path, "io.github.sercxanto.rs-timelog").unwrap();
        assert!(!registration(&data).unwrap());
        let xml = String::from_utf8(data).unwrap();
        assert!(xml.contains("Time &amp; Reports &lt;2026&gt;.app"));
        assert!(registration(xml.replace("&amp;", "&").as_bytes()).is_err());
    }

    #[test]
    fn moved_target_is_registered() {
        let data = serialize("/missing/rs-timelog", "io.github.sercxanto.rs-timelog").unwrap();
        assert!(!registration(&data).unwrap());
        let mut agent: Dictionary = plist::from_bytes(&data).unwrap();
        agent.insert("Disabled".into(), true.into());
        agent.insert("LimitLoadToSessionType".into(), "Aqua".into());
        agent.insert(
            "LimitLoadToHosts".into(),
            Value::Array(vec!["example".into()]),
        );
        let mut bytes = vec![];
        Value::Dictionary(agent)
            .to_writer_binary(&mut bytes)
            .unwrap();
        assert!(registration(&bytes).unwrap());
    }

    #[test]
    fn rejects_malformed_agents_and_program_without_arguments() {
        assert!(registration(b"broken").is_err());
        let data = serialize("/app", "io.github.sercxanto.rs-timelog").unwrap();
        let original: Dictionary = plist::from_bytes(&data).unwrap();
        for (key, value) in [
            ("Program", Value::from("/app")),
            ("ProgramArguments", Value::Array(vec!["relative".into()])),
            (
                "ProgramArguments",
                Value::Array(vec!["/app".into(), true.into()]),
            ),
            ("Label", "other".into()),
            ("RunAtLoad", false.into()),
            ("Disabled", "true".into()),
        ] {
            let mut agent = original.clone();
            if key == "Program" {
                agent.remove("ProgramArguments");
            }
            agent.insert(key.into(), value);
            let mut bytes = vec![];
            Value::Dictionary(agent).to_writer_xml(&mut bytes).unwrap();
            assert!(registration(&bytes).is_err(), "{key}");
        }
    }

    #[test]
    fn veto_prevents_creation() {
        let error = ensure_allowed(Some(true)).unwrap_err();
        assert!(matches!(
            super::super::change_message(&error).code,
            crate::dto::MessageCode::AutostartApprovalMac
        ));
        assert!(ensure_allowed(Some(false)).is_ok());
        assert!(ensure_allowed(None).is_ok());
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
