//! Atomic private writes and idempotent removal of personal login entries.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
};

pub(super) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    let mut output = tempfile::NamedTempFile::new_in(dir)?;
    output.write_all(bytes)?;
    output
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))?;
    output.as_file().sync_all()?;
    output.persist(path)?;
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .expect("login registration has a parent directory")
}
