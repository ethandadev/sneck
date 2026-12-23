//! Checks the SQLCipher build itself. A build that silently fell back to plain
//! SQLite would still open files, but would write them unencrypted.

use rusqlite::Connection;

const KEY: &str = "x'000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f'";
const OTHER_KEY: &str = "x'ff0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f'";
const PLANTED: &str = "planted-text-for-the-encryption-check";

fn open(path: &std::path::Path, key: &str) -> Connection {
    let db = Connection::open(path).expect("open");
    db.pragma_update(None, "key", key).expect("set key");
    db
}

#[test]
fn database_is_encrypted_and_needs_the_right_key() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("check.db");

    let db = open(&path, KEY);
    let version: String = db
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .expect("SQLCipher is not linked");
    assert!(!version.is_empty());
    db.execute_batch("CREATE TABLE item (body TEXT)")
        .expect("create");
    db.execute("INSERT INTO item VALUES (?1)", [PLANTED])
        .expect("insert");
    db.close().expect("close");

    let bytes = std::fs::read(&path).expect("read file");
    assert!(bytes.len() >= 4096);
    assert!(!bytes.starts_with(b"SQLite format 3"));
    assert!(
        !bytes
            .windows(PLANTED.len())
            .any(|w| w == PLANTED.as_bytes())
    );

    let count = |key| {
        open(&path, key).query_row("SELECT count(*) FROM item", [], |row| row.get::<_, i64>(0))
    };
    assert_eq!(count(KEY).expect("right key"), 1);
    assert!(count(OTHER_KEY).is_err());
}

#[test]
fn trigram_search_is_available() {
    let db = Connection::open_in_memory().expect("open");
    db.execute_batch(
        "CREATE VIRTUAL TABLE clip USING fts5(body, tokenize = 'trigram');
         INSERT INTO clip VALUES ('a door latch'), ('a window');",
    )
    .expect("FTS5 with the trigram tokenizer");
    let found: String = db
        .query_row("SELECT body FROM clip WHERE clip MATCH 'atc'", [], |row| {
            row.get(0)
        })
        .expect("match inside a word");
    assert_eq!(found, "a door latch");
}
