//! One use of everything that clippy.toml refuses. Clippy has to complain about
//! each of them, because an `expect` without a complaint is an error in
//! `scripts/check.sh`. None of the uses ever runs.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

/// Clippy looks at the function itself, so it does not have to be called.
macro_rules! refused {
    ($list:ident: $($function:expr,)*) => {
        const $list: &[&str] = &[$(stringify!($function)),*];
        const _: fn() = || {
            $(
                #[expect(clippy::disallowed_methods)]
                let _ = $function;
            )*
        };
    };
}

macro_rules! refused_types {
    ($($name:ty,)*) => {
        const TYPES: &[&str] = &[$(stringify!($name)),*];
        const _: fn() = || {
            $(
                #[expect(clippy::disallowed_types)]
                let _: Option<$name> = None;
            )*
        };
    };
}

refused_types! {
    std::fs::File,
    std::fs::OpenOptions,
    std::fs::DirBuilder,
    std::process::Command,
    std::net::TcpStream,
    std::net::TcpListener,
    std::net::UdpSocket,
    std::hash::RandomState,
    rand::rngs::ThreadRng,
    rand::rngs::SysRng,
    getrandom::SysRng,
}

refused! { FILES:
    std::fs::canonicalize::<&str>,
    std::fs::copy::<&str, &str>,
    std::fs::create_dir::<&str>,
    std::fs::create_dir_all::<&str>,
    std::fs::exists::<&str>,
    std::fs::hard_link::<&str, &str>,
    std::fs::metadata::<&str>,
    std::fs::read::<&str>,
    std::fs::read_dir::<&str>,
    std::fs::read_link::<&str>,
    std::fs::read_to_string::<&str>,
    std::fs::remove_dir::<&str>,
    std::fs::remove_dir_all::<&str>,
    std::fs::remove_file::<&str>,
    std::fs::rename::<&str, &str>,
    std::fs::set_permissions::<&str>,
    std::fs::symlink_metadata::<&str>,
    std::fs::write::<&str, &str>,
    std::path::absolute::<&str>,
    std::path::is_separator,
    std::path::Path::canonicalize,
    std::path::Path::exists,
    std::path::Path::is_dir,
    std::path::Path::is_file,
    std::path::Path::is_symlink,
    std::path::Path::metadata,
    std::path::Path::read_dir,
    std::path::Path::read_link,
    std::path::Path::symlink_metadata,
    std::path::Path::try_exists,
}

refused! { LAUNCHER:
    std::process::abort,
    std::process::exit,
    std::env::args,
    std::env::args_os,
    std::env::current_dir,
    std::env::current_exe,
    std::env::home_dir,
    std::env::set_current_dir::<&str>,
    std::env::temp_dir,
    std::env::var::<&str>,
    std::env::var_os::<&str>,
    std::env::vars,
    std::env::vars_os,
}

refused! { TIME:
    std::thread::park_timeout,
    std::thread::sleep,
    std::time::Instant::now,
    std::time::Instant::elapsed,
    std::time::SystemTime::now,
    std::time::SystemTime::elapsed,
    jiff::Timestamp::now,
    jiff::ZonedDateTime::now,
    jiff::tz::TimeZone::system,
    jiff::tz::TimeZone::try_system,
    jiff::tz::TimeZone::try_system_with_tz_env,
    jiff::tz::db,
    jiff::tz::TimeZone::get,
    jiff::tz::TimeZoneDatabase::from_concatenated_path::<&str>,
    jiff::tz::TimeZoneDatabase::from_dir::<&str>,
    jiff::tz::TimeZoneDatabase::from_env,
    jiff::civil::Date::in_tz,
    jiff::civil::DateTime::in_tz,
    jiff::Timestamp::in_tz,
    jiff::ZonedDateTime::in_tz,
    jiff::ZonedDateTime::strptime("%F", "2026-12-24"),
    jiff::fmt::strtime::BrokenDownTime::to_zoned_datetime,
    jiff::fmt::temporal::DateTimeParser::parse_time_zone::<&str>,
    jiff::fmt::temporal::DateTimeParser::parse_zoned_datetime::<&str>,
    jiff::fmt::temporal::Pieces::to_time_zone,
    jiff::fmt::temporal::TimeZoneAnnotation::to_time_zone,
}

refused! { CHANCE:
    getrandom::fill,
    getrandom::fill_uninit,
    getrandom::u32,
    getrandom::u64,
    rand::fill::<u8>,
    rand::make_rng::<rand::rngs::StdRng>,
    rand::random::<u8>,
    rand::random_bool,
    rand::random_iter::<u8>,
    rand::random_range::<u8, std::ops::Range<u8>>,
    rand::random_ratio,
    rand::rng,
    uuid::Uuid::new_v4,
    uuid::Uuid::new_v7,
    uuid::Uuid::now_v7,
    uuid::NonNilUuid::new_v4,
    uuid::NonNilUuid::new_v7,
    uuid::NonNilUuid::now_v7,
    uuid::Timestamp::now(uuid::NoContext),
}

/// What a search for names in the text would miss.
#[expect(dead_code, clippy::disallowed_types)]
mod under_another_name {
    use std::fs::{self as disk, File as Paper};
    use std::net::ToSocketAddrs;
    use std::path::Path;
    use std::time::SystemTime;

    fn a_method(path: &Path) -> bool {
        #[expect(clippy::disallowed_methods)]
        path.exists()
    }

    fn a_name_on_the_internet(host: &str) -> bool {
        #[expect(clippy::disallowed_methods)]
        host.to_socket_addrs().is_ok()
    }

    fn a_module(path: &Path) -> bool {
        #[expect(clippy::disallowed_methods)]
        disk::remove_file(path).is_ok()
    }

    fn a_type(path: &Path) -> bool {
        Paper::create(path).is_ok()
    }

    fn a_function_that_is_called_later() -> fn() -> SystemTime {
        #[expect(clippy::disallowed_methods)]
        let now = SystemTime::now;
        now
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Refused {
    disallowed_types: Vec<Entry>,
    disallowed_methods: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    #[serde(rename = "reason")]
    _reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Manifest {
    dependencies: BTreeMap<String, toml::Value>,
    dev_dependencies: BTreeMap<String, toml::Value>,
}

fn manifest() -> Manifest {
    toml::from_str(include_str!("../Cargo.toml")).unwrap()
}

/// `std::fs::read::<&str>` without its types, and a call without its values.
fn name(example: &str) -> String {
    let function = example.split('(').next().unwrap();
    let mut depth = 0;
    let mut name = String::new();
    for character in function.chars() {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ if depth == 0 => name.push(character),
            _ => {}
        }
    }
    name.replace("::::", "::").trim_end_matches("::").to_owned()
}

/// So an entry with a wrong path cannot stay. Clippy only warns about one, and
/// says nothing if the crate is not used here.
#[test]
fn everything_that_is_refused_has_an_example() {
    let refused: Refused = toml::from_str(include_str!("../clippy.toml")).unwrap();
    let entries = refused
        .disallowed_types
        .into_iter()
        .chain(refused.disallowed_methods);
    let manifest = manifest();
    let is_used = |path: &String| {
        let name = path.split("::").next().unwrap();
        name == "std"
            || manifest.dependencies.contains_key(name)
            || manifest.dev_dependencies.contains_key(name)
    };
    let paths = entries.map(|entry| entry.path);
    let paths: BTreeSet<_> = paths.filter(is_used).collect();

    let above = [TYPES, FILES, LAUNCHER, TIME, CHANCE].concat();
    let above = above.iter().map(|example| name(example));
    let elsewhere = [
        "std::net::ToSocketAddrs",
        "std::net::ToSocketAddrs::to_socket_addrs",
    ];
    let examples: BTreeSet<_> = above.chain(elsewhere.map(str::to_owned)).collect();
    let nothing = BTreeSet::new();
    assert_eq!(&paths - &examples, nothing, "they have no example here");
    assert_eq!(
        &examples - &paths,
        nothing,
        "clippy.toml does not have them"
    );
}

/// Clippy refuses only what it is told about. Before a crate is added here,
/// somebody has to look for what in it opens files, uses the network, reads the
/// clock or gives random numbers, and add that to clippy.toml.
#[test]
fn every_crate_of_the_shipped_code_was_looked_at() {
    let looked_at = [
        "base64",
        "deunicode",
        "icu_casemap",
        "icu_collator",
        "icu_locale_core",
        "icu_segmenter",
        "idna",
        "jiff",
        "linkify",
        "md-5",
        "num-bigint",
        "qrcodegen",
        "regex",
        "rust_decimal",
        "saphyr",
        "serde",
        "serde_json",
        "sha1",
        "sha2",
        "sneck-contracts",
        "thiserror",
        "toml",
        "unicode-normalization",
        "unicode-segmentation",
        "uuid",
    ];
    let names: Vec<_> = manifest().dependencies.into_keys().collect();
    assert_eq!(names, looked_at);
}
