//! Where gtimelog keeps its files, so that rs-timelog finds the same ones.
//!
//! The search order is the same on every system. Nothing here touches the file
//! system or the process environment: both are passed in as an [`Env`].

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// File name of the time log.
pub const LOG_FILE_NAME: &str = "timelog.txt";

/// File name of gtimelog's old settings file.
pub const RC_FILE_NAME: &str = "gtimelogrc";

/// What the lookup needs to know about the system.
pub struct Env<'a> {
    /// The value of an environment variable.
    pub var: &'a dyn Fn(&str) -> Option<OsString>,
    /// The home directory of the user.
    pub home: &'a Path,
    /// Whether there is a directory at a path.
    pub is_dir: &'a dyn Fn(&Path) -> bool,
}

/// The directories of gtimelog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GtimelogDirs {
    /// The directory of the time log.
    pub data_dir: PathBuf,
    /// The directory of the settings file.
    pub config_dir: PathBuf,
}

/// The directories gtimelog uses: `$GTIMELOG_HOME` for both, else
/// `~/.gtimelog` for both if it is a directory, else the `gtimelog`
/// directories below the XDG data and config homes.
pub fn gtimelog_dirs(env: &Env) -> GtimelogDirs {
    let shared = gtimelog_home(env).or_else(|| Some(old_dir(env)).filter(|dir| (env.is_dir)(dir)));
    match shared {
        Some(dir) => GtimelogDirs {
            data_dir: dir.clone(),
            config_dir: dir,
        },
        None => GtimelogDirs {
            data_dir: xdg_data_dir(env),
            config_dir: xdg_config_dir(env),
        },
    }
}

/// The places where an existing log file may be, in the order of preference.
///
/// These are the log files in `$GTIMELOG_HOME`, in `~/.gtimelog` and in the
/// XDG data directory, each listed once. Whether they exist is not checked.
pub fn known_log_locations(env: &Env) -> Vec<PathBuf> {
    let dirs = [
        gtimelog_home(env),
        Some(old_dir(env)),
        Some(xdg_data_dir(env)),
    ];
    let mut locations = Vec::new();
    for dir in dirs.into_iter().flatten() {
        let location = dir.join(LOG_FILE_NAME);
        if !locations.contains(&location) {
            locations.push(location);
        }
    }
    locations
}

/// Where to create a new log file: in the XDG data directory, which comes last
/// in gtimelog's search order. A gtimelog installed later finds the file there
/// unless `$GTIMELOG_HOME` or `~/.gtimelog` direct it elsewhere.
pub fn default_new_log_path(env: &Env) -> PathBuf {
    xdg_data_dir(env).join(LOG_FILE_NAME)
}

/// `$GTIMELOG_HOME`, if set.
fn gtimelog_home(env: &Env) -> Option<PathBuf> {
    dir_from_var(env, "GTIMELOG_HOME")
}

/// `~/.gtimelog`, whether it exists or not.
fn old_dir(env: &Env) -> PathBuf {
    env.home.join(".gtimelog")
}

fn xdg_data_dir(env: &Env) -> PathBuf {
    dir_from_var(env, "XDG_DATA_HOME")
        .unwrap_or_else(|| env.home.join(".local").join("share"))
        .join("gtimelog")
}

fn xdg_config_dir(env: &Env) -> PathBuf {
    dir_from_var(env, "XDG_CONFIG_HOME")
        .unwrap_or_else(|| env.home.join(".config"))
        .join("gtimelog")
}

/// The directory named by a variable. An empty variable counts as unset.
fn dir_from_var(env: &Env, name: &str) -> Option<PathBuf> {
    (env.var)(name)
        .filter(|value| !value.is_empty())
        .map(|value| expand_tilde(Path::new(&value), env.home))
}

/// Replaces a leading `~` component with the home directory, like Python's
/// `expanduser`. Anything else, including `~user`, stays as it is.
pub fn expand_tilde(path: &Path, home: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        // Joining an empty path would add a trailing separator.
        Ok(rest) if rest.as_os_str().is_empty() => home.to_path_buf(),
        Ok(rest) => home.join(rest),
        Err(_) => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;

    /// Calls `f` with a home directory `/h`, the variables `vars` and existing
    /// directories `dirs`.
    fn with_env<T>(vars: &[(&str, &str)], dirs: &[&str], f: impl FnOnce(&Env) -> T) -> T {
        let vars: HashMap<&str, &str> = vars.iter().copied().collect();
        let dirs: HashSet<PathBuf> = dirs.iter().map(PathBuf::from).collect();
        f(&Env {
            var: &|name| vars.get(name).map(OsString::from),
            home: Path::new("/h"),
            is_dir: &|path| dirs.contains(path),
        })
    }

    fn dirs(data_dir: &str, config_dir: &str) -> GtimelogDirs {
        GtimelogDirs {
            data_dir: data_dir.into(),
            config_dir: config_dir.into(),
        }
    }

    fn paths(expected: &[&str]) -> Vec<PathBuf> {
        expected.iter().map(PathBuf::from).collect()
    }

    const XDG: [(&str, &str); 2] = [("XDG_DATA_HOME", "/x/d"), ("XDG_CONFIG_HOME", "/x/c")];

    #[test]
    fn gtimelog_home_is_used_for_both_directories() {
        for (value, expected) in [("~/tl", "/h/tl"), ("/g", "/g"), ("~", "/h")] {
            // It wins over the old directory and the XDG variables.
            let vars = [("GTIMELOG_HOME", value), XDG[0], XDG[1]];
            assert_eq!(
                with_env(&vars, &["/h/.gtimelog"], gtimelog_dirs),
                dirs(expected, expected),
                "{value}"
            );
        }
    }

    #[test]
    fn only_a_leading_tilde_component_is_expanded() {
        for value in ["~user/tl", "~tl", "/g/~", "/g/~/tl", "tl/~"] {
            assert_eq!(
                with_env(&[("GTIMELOG_HOME", value)], &[], gtimelog_dirs),
                dirs(value, value),
                "{value}"
            );
        }
    }

    #[test]
    fn old_directory_is_used_without_gtimelog_home() {
        for vars in [&XDG[..], &[("GTIMELOG_HOME", ""), XDG[0], XDG[1]]] {
            assert_eq!(
                with_env(vars, &["/h/.gtimelog"], gtimelog_dirs),
                dirs("/h/.gtimelog", "/h/.gtimelog"),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn xdg_variables_name_the_parent_directories() {
        assert_eq!(
            with_env(&XDG, &[], gtimelog_dirs),
            dirs("/x/d/gtimelog", "/x/c/gtimelog")
        );
    }

    #[test]
    fn tilde_is_expanded_in_xdg_variables() {
        let vars = [("XDG_DATA_HOME", "~/d"), ("XDG_CONFIG_HOME", "~/c")];
        assert_eq!(
            with_env(&vars, &[], gtimelog_dirs),
            dirs("/h/d/gtimelog", "/h/c/gtimelog")
        );
    }

    #[test]
    fn unset_or_empty_variables_give_the_default_directories() {
        let empty = [
            ("GTIMELOG_HOME", ""),
            ("XDG_DATA_HOME", ""),
            ("XDG_CONFIG_HOME", ""),
        ];
        for vars in [&[][..], &empty] {
            assert_eq!(
                with_env(vars, &[], gtimelog_dirs),
                dirs("/h/.local/share/gtimelog", "/h/.config/gtimelog"),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn known_locations_are_listed_in_search_order_whether_they_exist_or_not() {
        assert_eq!(
            with_env(&[("GTIMELOG_HOME", "/g")], &[], known_log_locations),
            paths(&[
                "/g/timelog.txt",
                "/h/.gtimelog/timelog.txt",
                "/h/.local/share/gtimelog/timelog.txt",
            ])
        );
    }

    #[test]
    fn known_locations_without_gtimelog_home() {
        for vars in [&[XDG[0]][..], &[("GTIMELOG_HOME", ""), XDG[0]]] {
            assert_eq!(
                with_env(vars, &[], known_log_locations),
                paths(&["/h/.gtimelog/timelog.txt", "/x/d/gtimelog/timelog.txt"]),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn known_locations_have_no_duplicates() {
        assert_eq!(
            with_env(
                &[("GTIMELOG_HOME", "~/.gtimelog")],
                &[],
                known_log_locations
            ),
            paths(&[
                "/h/.gtimelog/timelog.txt",
                "/h/.local/share/gtimelog/timelog.txt",
            ])
        );
        // The first occurrence keeps its place.
        assert_eq!(
            with_env(
                &[("GTIMELOG_HOME", "~/.local/share/gtimelog")],
                &[],
                known_log_locations
            ),
            paths(&[
                "/h/.local/share/gtimelog/timelog.txt",
                "/h/.gtimelog/timelog.txt",
            ])
        );
    }

    #[test]
    fn new_log_goes_to_the_xdg_data_directory_despite_the_old_one() {
        assert_eq!(
            with_env(&[], &["/h/.gtimelog"], default_new_log_path),
            Path::new("/h/.local/share/gtimelog/timelog.txt")
        );
        assert_eq!(
            with_env(&XDG, &["/h/.gtimelog"], default_new_log_path),
            Path::new("/x/d/gtimelog/timelog.txt")
        );
    }
}
