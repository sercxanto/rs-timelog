//! Capture the user registration before changing it, including disabled entries.
use std::{
    fs, io,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

#[derive(PartialEq, Eq)]
pub(super) enum Snapshot {
    Missing,
    File { bytes: Vec<u8>, mode: u32 },
    Link(PathBuf),
}

impl Snapshot {
    pub(super) fn read(path: &Path) -> io::Result<Self> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::Missing),
            Err(error) => return Err(error),
        };
        if metadata.is_file() {
            Ok(Self::File {
                bytes: fs::read(path)?,
                mode: metadata.permissions().mode() & 0o7777,
            })
        } else if metadata.is_symlink() {
            Ok(Self::Link(fs::read_link(path)?))
        } else {
            Err(io::Error::other(
                "Login registration is not a regular file or link",
            ))
        }
    }

    pub(super) fn restore(self, path: &Path) -> io::Result<()> {
        if self == Self::read(path)? {
            return Ok(());
        }
        match &self {
            Self::Missing => remove(path)?,
            Self::File { bytes, mode } => write(path, bytes, *mode)?,
            Self::Link(target) => {
                let temp = tempfile::tempdir_in(parent(path))?;
                let link = temp.path().join("registration");
                symlink(target, &link)?;
                fs::rename(link, path)?;
            }
        }
        if self == Self::read(path)? {
            Ok(())
        } else {
            Err(io::Error::other(
                "Login registration contents could not be restored",
            ))
        }
    }
}

pub(super) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(super) fn write(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    let mut output = tempfile::NamedTempFile::new_in(dir)?;
    output.write_all(bytes)?;
    output
        .as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    output.as_file().sync_all()?;
    output.persist(path)?;
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .expect("login registration has a parent directory")
}
