//! Which kinds of signing certificates are on this Mac. It returns yes or no for
//! each kind. The names, which hold a person and a team, are dropped here.

use std::process::Command;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Certificates {
    pub developer_id: bool,
    pub apple_development: bool,
    pub other: bool,
}

pub fn present() -> Certificates {
    let listed = Command::new("/usr/bin/security")
        .args(["find-identity", "-v", "-p", "codesigning"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    kinds(&listed)
}

fn kinds(listed: &str) -> Certificates {
    let mut found = Certificates::default();
    // A line looks like: 1) FINGERPRINT "Apple Development: name (team)"
    for name in listed.lines().filter_map(|line| line.split('"').nth(1)) {
        if name.starts_with("Developer ID Application:") {
            found.developer_id = true;
        } else if name.starts_with("Apple Development:") {
            found.apple_development = true;
        } else {
            found.other = true;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_kinds_are_kept() {
        let listed =
            "  1) 00 \"Apple Development: Someone (AAAA)\"\n     1 valid identities found\n";
        let expected = Certificates {
            apple_development: true,
            ..Certificates::default()
        };
        assert_eq!(kinds(listed), expected);
        assert_eq!(
            kinds("     0 valid identities found\n"),
            Certificates::default()
        );
        assert!(kinds("1) 00 \"Developer ID Application: X (Y)\"\n").developer_id);
        assert!(kinds("1) 00 \"My own\"\n").other);
    }
}
