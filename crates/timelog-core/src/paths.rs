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

/// The directories gtimelog 0.12 uses.
///
/// If `$GTIMELOG_HOME` is set, it names the directory for both, and if it is
/// empty, the `gtimelog` directories below the XDG data and config homes are
/// used. If it is not set, `~/.gtimelog` is used for both if it is a directory,
/// else the XDG ones.
pub fn gtimelog_dirs(env: &Env) -> GtimelogDirs {
    // Even an empty `$GTIMELOG_HOME` keeps `~/.gtimelog` out of the lookup.
    let shared = if (env.var)("GTIMELOG_HOME").is_some() {
        gtimelog_home(env)
    } else {
        Some(old_dir(env)).filter(|dir| (env.is_dir)(dir))
    };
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
/// The first one is where gtimelog looks, see [`gtimelog_dirs`]. It is
/// followed by the log files in `$GTIMELOG_HOME` (unless empty), in
/// `~/.gtimelog` and in the XDG data directory. Each is listed once. Whether
/// they exist is not checked.
pub fn known_log_locations(env: &Env) -> Vec<PathBuf> {
    let dirs = [
        Some(gtimelog_dirs(env).data_dir),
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

/// Where to create a new log file: where gtimelog looks for it, so that it
/// finds the file, also if it is installed later.
///
/// The path is relative if the variable that names the directory is.
pub fn default_new_log_path(env: &Env) -> PathBuf {
    gtimelog_dirs(env).data_dir.join(LOG_FILE_NAME)
}

/// The directory `$GTIMELOG_HOME` names, if it is set and not empty.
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
        assert_eq!(
            with_env(&XDG, &["/h/.gtimelog"], gtimelog_dirs),
            dirs("/h/.gtimelog", "/h/.gtimelog")
        );
    }

    #[test]
    fn empty_gtimelog_home_gives_the_xdg_directories_despite_the_old_one() {
        let empty = ("GTIMELOG_HOME", "");
        assert_eq!(
            with_env(&[empty, XDG[0], XDG[1]], &["/h/.gtimelog"], gtimelog_dirs),
            dirs("/x/d/gtimelog", "/x/c/gtimelog")
        );
        assert_eq!(
            with_env(&[empty], &["/h/.gtimelog"], gtimelog_dirs),
            dirs("/h/.local/share/gtimelog", "/h/.config/gtimelog")
        );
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
        for existing in [&[][..], &["/h/.gtimelog"]] {
            assert_eq!(
                with_env(&[("GTIMELOG_HOME", "/g")], existing, known_log_locations),
                paths(&[
                    "/g/timelog.txt",
                    "/h/.gtimelog/timelog.txt",
                    "/h/.local/share/gtimelog/timelog.txt",
                ]),
                "{existing:?}"
            );
        }
    }

    #[test]
    fn known_locations_start_with_the_xdg_one_without_the_old_directory() {
        for vars in [&[XDG[0]][..], &[("GTIMELOG_HOME", ""), XDG[0]]] {
            assert_eq!(
                with_env(vars, &[], known_log_locations),
                paths(&["/x/d/gtimelog/timelog.txt", "/h/.gtimelog/timelog.txt"]),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn known_locations_start_with_the_old_directory_if_it_is_there() {
        assert_eq!(
            with_env(&[XDG[0]], &["/h/.gtimelog"], known_log_locations),
            paths(&["/h/.gtimelog/timelog.txt", "/x/d/gtimelog/timelog.txt"])
        );
    }

    #[test]
    fn known_locations_with_empty_gtimelog_home_start_with_the_xdg_one() {
        let vars = [("GTIMELOG_HOME", ""), XDG[0]];
        assert_eq!(
            with_env(&vars, &["/h/.gtimelog"], known_log_locations),
            paths(&["/x/d/gtimelog/timelog.txt", "/h/.gtimelog/timelog.txt"])
        );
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

    /// The variables, the existing directories and the expected new log file.
    type NewLogCase<'a> = (&'a [(&'a str, &'a str)], &'a [&'a str], &'a str);

    #[test]
    fn new_log_goes_to_the_data_directory_gtimelog_would_use() {
        let old: &[&str] = &["/h/.gtimelog"];
        let cases: [NewLogCase; 7] = [
            // Nothing set.
            (&[], &[], "/h/.local/share/gtimelog/timelog.txt"),
            (&XDG, &[], "/x/d/gtimelog/timelog.txt"),
            // The old directory is there.
            (&[], old, "/h/.gtimelog/timelog.txt"),
            (&XDG, old, "/h/.gtimelog/timelog.txt"),
            // `$GTIMELOG_HOME` wins, whether its directory is there or not.
            (
                &[("GTIMELOG_HOME", "~/tl"), XDG[0]],
                old,
                "/h/tl/timelog.txt",
            ),
            // Even a relative one: there is no other place to fall back to.
            (&[("GTIMELOG_HOME", "tl")], old, "tl/timelog.txt"),
            // Set but empty.
            (
                &[("GTIMELOG_HOME", ""), XDG[0]],
                old,
                "/x/d/gtimelog/timelog.txt",
            ),
        ];
        for (vars, existing, expected) in cases {
            assert_eq!(
                with_env(vars, existing, default_new_log_path),
                Path::new(expected),
                "{vars:?} {existing:?}"
            );
        }
    }
}
