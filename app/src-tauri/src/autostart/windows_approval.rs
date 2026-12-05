//! Interpret the Explorer approval value for this app. Unknown binary records
//! are reported as unverified, since approval is separate from the Run value.
use std::io;

pub(super) fn enabled(approval: Option<&[u8]>) -> io::Result<bool> {
    match approval {
        None => Ok(true),
        Some(record) if record.len() == 12 && record[1..4] == [0; 3] => match record[0] {
            2 | 6 => Ok(true),
            3 | 7 => Ok(false),
            _ => Err(unsupported()),
        },
        Some(_) => Err(unsupported()),
    }
}

fn unsupported() -> io::Error {
    io::Error::other("The current user's startup approval record could not be verified")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_default_and_recognized_current_user_approvals() {
        assert!(enabled(None).unwrap());
        for (flag, expected) in [(2, true), (6, true), (3, false), (7, false)] {
            let mut record = [0; 12];
            record[0] = flag;
            assert_eq!(enabled(Some(&record)).unwrap(), expected);
        }
        assert!(enabled(Some(&[0; 12])).is_err());
        assert!(enabled(Some(&[2; 4])).is_err());
    }
}
