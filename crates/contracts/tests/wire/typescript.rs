use std::env;
use std::fs;
use std::path::PathBuf;

use sneck_contracts::typescript::definitions;

use crate::samples::Samples;

/// Compares with the checked-in file, or writes it if `SNECK_WRITE` is set.
fn check(name: &str, fresh: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/contracts/src")
        .join(name);
    if env::var_os("SNECK_WRITE").is_some() {
        fs::write(&path, fresh).unwrap();
        return;
    }
    let found = fs::read_to_string(&path).unwrap_or_default();
    let line = (1..)
        .zip(found.lines().map(Some).chain([None]))
        .zip(fresh.lines().map(Some).chain([None]))
        .find(|((_, old), new)| old != new);
    assert!(
        found == fresh,
        "packages/contracts/src/{name} is stale, first at {line:?}. Write it again:\n\
         SNECK_WRITE=1 scripts/with-compile-lock.sh cargo test -p sneck-contracts --test wire"
    );
}

#[test]
fn the_definitions_are_up_to_date() {
    check("index.ts", &definitions());
}

/// `tsc` checks these against the definitions, which proves that the types say
/// what serde writes.
#[test]
fn the_samples_are_up_to_date() {
    check("samples.ts", &Samples::all().to_typescript());
}
