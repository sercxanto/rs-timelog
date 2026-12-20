//! Personal login entries on Linux and macOS.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
};

pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(link) if link.is_symlink() => fs::metadata(path)?,
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() {
        return Err(io::Error::other(
            "Login startup entry is not a regular file",
        ));
    }
    fs::read(path).map(Some)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_registration_and_broken_link_are_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rs-timelog.plist");
        assert!(read(&path).unwrap().is_none());
        std::os::unix::fs::symlink("missing", &path).unwrap();
        assert!(read(&path).is_err());
        assert_eq!(fs::read_link(&path).unwrap(), Path::new("missing"));
        assert!(read(dir.path()).is_err());
    }
}
