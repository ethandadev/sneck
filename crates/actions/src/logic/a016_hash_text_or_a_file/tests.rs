use std::time::Duration;

use proptest::prelude::*;

use super::*;

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

fn keep_going(_: Progress) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

fn text(text: &str) -> Hashes {
    hash_text(text, None, &mut keep_going).unwrap().hashes
}

fn file_of(size: u64) -> FileFacts {
    FileFacts {
        kind: FileKind::Regular,
        size,
        modified: Some(NOW),
        online_only: false,
    }
}

/// Hashes a file that does not change, in chunks of the given size.
fn file(content: &[u8], chunk: usize) -> Hashes {
    let facts = file_of(content.len() as u64);
    hash_file(
        &facts,
        content.chunks(chunk).map(Ok),
        || Ok(facts),
        &mut keep_going,
    )
    .unwrap()
}

/// A source of chunks that must not be touched.
fn unread() -> impl Iterator<Item = Result<Vec<u8>, HashError>> {
    std::iter::from_fn(|| panic!("the file was read"))
}

#[test]
fn text_and_a_file_holding_abc_have_the_published_hashes() {
    for hashes in [text("abc"), file(b"abc", 3), file(b"abc", 1)] {
        assert_eq!(hashes.bytes, 3);
        for (algorithm, expected) in [
            (
                Algorithm::Sha256,
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                Algorithm::Sha512,
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ),
            (Algorithm::Sha1, "a9993e364706816aba3e25717850c26c9cd0d89d"),
            (Algorithm::Md5, "900150983cd24fb0d6963f7d28e17f72"),
        ] {
            assert_eq!(hashes.get(algorithm), expected, "{}", algorithm.name());
        }
    }
    let marked: Vec<&str> = Algorithm::ALL
        .into_iter()
        .filter(|algorithm| algorithm.warning() == Some("Unsafe for security"))
        .map(Algorithm::name)
        .collect();
    assert_eq!(marked, ["SHA-1", "MD5"]);
}

/// RFC 1321, appendix A.5.
#[test]
fn md5_matches_rfc_1321() {
    for (input, expected) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ] {
        assert_eq!(text(input).get(Algorithm::Md5), expected, "{input}");
    }
}

/// The short message files of the NIST Cryptographic Algorithm Validation
/// Program, from shabytetestvectors.zip. Only the line endings were changed.
#[test]
fn sha_matches_the_nist_files() {
    for (algorithm, vectors, count) in [
        (Algorithm::Sha1, include_str!("SHA1ShortMsg.rsp"), 65),
        (Algorithm::Sha256, include_str!("SHA256ShortMsg.rsp"), 65),
        (Algorithm::Sha512, include_str!("SHA512ShortMsg.rsp"), 129),
    ] {
        let field = |block: &str, name: &str| {
            block
                .lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix(" = "))
                .map(str::to_owned)
        };
        let mut checked = 0;
        for block in vectors.split("\n\n") {
            let Some(bits) = field(block, "Len") else {
                continue;
            };
            let bytes = bits.parse::<usize>().unwrap() / 8;
            let mut message = unhex(&field(block, "Msg").unwrap());
            // The files write the empty message as 00.
            message.truncate(bytes);
            assert_eq!(message.len(), bytes);
            for chunk in [1, 7, 64, 1000] {
                assert_eq!(
                    file(&message, chunk).get(algorithm),
                    field(block, "MD").unwrap(),
                    "{} of {bits} bits",
                    algorithm.name()
                );
            }
            checked += 1;
        }
        assert_eq!(checked, count);
    }
}

fn unhex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// One million times the letter a, from appendix A.3, B.3 and C.3 of FIPS 180-2.
#[test]
fn a_long_stream_matches_fips_180_2() {
    let hashes = file(&vec![b'a'; 1_000_000], 300_001);
    assert_eq!(
        hashes.get(Algorithm::Sha1),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );
    assert_eq!(
        hashes.get(Algorithm::Sha256),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    assert_eq!(
        hashes.get(Algorithm::Sha512),
        "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973eb\
         de0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"
    );
}

#[test]
fn an_empty_file_and_an_empty_text_have_a_hash() {
    for hashes in [text(""), file(b"", 1)] {
        assert_eq!(hashes.bytes, 0);
        assert_eq!(
            hashes.get(Algorithm::Sha256),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}

#[test]
fn only_regular_files_on_this_computer_are_read() {
    for (kind, online_only, expected) in [
        (FileKind::Folder, false, HashError::Folder),
        (FileKind::MacApp, false, HashError::MacApp),
        (FileKind::Other, false, HashError::NotARegularFile),
        (FileKind::Regular, true, HashError::OnlineOnly),
    ] {
        let facts = FileFacts {
            kind,
            online_only,
            ..file_of(3)
        };
        let result = hash_file(&facts, unread(), || Ok(facts), &mut keep_going);
        assert_eq!(result, Err(expected));
    }
    assert!(
        HashError::OnlineOnly
            .to_string()
            .starts_with("Download this file first")
    );
    assert!(HashError::MacApp.to_string().contains("app is a folder"));
}

#[test]
fn a_file_that_changes_gives_no_hash() {
    let before = file_of(3);
    let hash = |chunks: &[&[u8]], after: FileFacts| {
        hash_file(
            &before,
            chunks.iter().map(Ok),
            || Ok(after),
            &mut keep_going,
        )
    };
    assert!(hash(&[b"abc"], before).is_ok());
    for (chunks, after) in [
        (&[&b"abc"[..]][..], file_of(4)),
        (&[b"ab"], before),
        (&[b"ab", b"cd"], before),
        (&[b"abcd"], before),
        (
            &[b"abc"],
            FileFacts {
                modified: Some(NOW + Duration::from_nanos(100)),
                ..before
            },
        ),
        (
            &[b"abc"],
            FileFacts {
                kind: FileKind::Folder,
                ..before
            },
        ),
    ] {
        assert_eq!(hash(chunks, after), Err(HashError::Changed), "{chunks:?}");
    }
}

#[test]
fn a_file_that_never_ends_is_not_read_forever() {
    let facts = file_of(1_000);
    let endless = std::iter::repeat_with(|| Ok([0; 100]));
    let result = hash_file(&facts, endless, || Ok(facts), &mut keep_going);
    assert_eq!(result, Err(HashError::Changed));

    let empty = std::iter::repeat_with(|| Ok([0; 0]));
    let result = hash_file(&facts, empty, || Ok(facts), &mut keep_going);
    assert_eq!(result, Err(HashError::Changed));
}

#[test]
fn problems_while_reading_are_passed_on() {
    let facts = file_of(6);
    for problem in [
        HashError::OnlineOnly,
        HashError::InUse,
        HashError::AccessDenied,
        HashError::Missing,
        HashError::ReadFailed,
    ] {
        let chunks = [Ok(b"abc"), Err(problem)];
        let result = hash_file(&facts, chunks, || Ok(facts), &mut keep_going);
        assert_eq!(result, Err(problem));

        let chunks = [Ok(b"abcdef")];
        let result = hash_file(&facts, chunks, || Err(problem), &mut keep_going);
        assert_eq!(result, Err(problem));
    }
}

#[test]
fn progress_is_shown_often_and_can_stop_the_work() {
    let content = vec![7; PIECE * 3 + 1];
    let facts = file_of(content.len() as u64);
    let mut seen = Vec::new();
    let result = hash_file(
        &facts,
        [Ok(&content)],
        || Ok(facts),
        &mut |progress: Progress| {
            seen.push(progress.done);
            assert_eq!(progress.total, facts.size);
            ControlFlow::Continue(())
        },
    );
    assert!(result.is_ok());
    let piece = PIECE as u64;
    assert_eq!(seen, [0, piece, piece * 2, piece * 3, piece * 3 + 1]);

    let mut read = 0;
    let chunks = std::iter::repeat_with(|| {
        read += 1;
        Ok([0; 100])
    });
    let mut stop_after_two = |progress: Progress| {
        if progress.done >= 200 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let result = hash_file(&facts, chunks, || Ok(facts), &mut stop_after_two);
    assert_eq!(result, Err(HashError::Stopped));
    assert_eq!(read, 2);

    let result = hash_file(&facts, unread(), || Ok(facts), &mut |_| {
        ControlFlow::Break(())
    });
    assert_eq!(result, Err(HashError::Stopped));

    let result = hash_text("abc", None, &mut |_| ControlFlow::Break(()));
    assert_eq!(result, Err(HashError::Stopped));
}

#[test]
fn text_is_never_trimmed_and_is_hashed_as_utf_8() {
    assert_ne!(text("abc"), text(" abc"));
    assert_ne!(text("abc"), text("abc\n"));
    assert_eq!(text("é").bytes, 2);
    assert_eq!(text("é"), file(&[0xC3, 0xA9], 1));
    assert_ne!(text("é"), text("e\u{301}"));
}

#[test]
fn line_endings_are_named_and_can_be_changed() {
    for (input, endings, lf, crlf) in [
        ("a", LineEndings::None, "a", "a"),
        ("a\nb\n", LineEndings::Lf, "a\nb\n", "a\r\nb\r\n"),
        ("a\r\nb", LineEndings::CrLf, "a\nb", "a\r\nb"),
        ("a\rb\r", LineEndings::Cr, "a\nb\n", "a\r\nb\r\n"),
        ("a\n\r\nb", LineEndings::Mixed, "a\n\nb", "a\r\n\r\nb"),
        ("\r\r\n", LineEndings::Mixed, "\n\n", "\r\n\r\n"),
    ] {
        let hash = |ending| hash_text(input, ending, &mut keep_going).unwrap();
        assert_eq!(hash(None).line_endings, endings, "{input:?}");
        assert_eq!(hash(None).hashes, file(input.as_bytes(), 2), "{input:?}");
        assert_eq!(hash(Some(LineEnding::Lf)).hashes, text(lf), "{input:?}");
        assert_eq!(hash(Some(LineEnding::CrLf)).hashes, text(crlf), "{input:?}");
        assert_eq!(hash(Some(LineEnding::CrLf)).line_endings, endings);
    }
}

#[test]
fn a_copied_file_wins_over_its_name() {
    assert_eq!(
        choose_subject(&["notes.txt"], Some("notes.txt")),
        Ok(Subject::File(&"notes.txt"))
    );
    assert_eq!(choose_subject::<&str>(&[], Some("")), Ok(Subject::Text("")));
    assert_eq!(choose_subject::<&str>(&[], None), Err(HashError::Nothing));
    assert_eq!(
        choose_subject(&["a", "b"], None),
        Err(HashError::SeveralFiles)
    );
}

#[test]
fn the_compare_field_ignores_case_and_outside_spaces() {
    let hashes = text("abc");
    let compare = |expected: &str| hashes.compare(expected);
    assert_eq!(compare(""), None);
    assert_eq!(compare(" \n"), None);
    assert_eq!(
        compare(" A9993E364706816ABA3E25717850C26C9CD0D89D\r\n"),
        Some(Comparison::Same(Algorithm::Sha1))
    );
    assert_eq!(
        compare("d41d8cd98f00b204e9800998ecf8427e"),
        Some(Comparison::Different(Algorithm::Md5))
    );
    // Marks that come along when a hash is copied from some windows and web pages.
    for mark in [
        '\u{200B}', '\u{200E}', '\u{202A}', '\u{202C}', '\u{2066}', '\u{2069}', '\u{FEFF}',
    ] {
        for (hash, expected) in [
            (
                "900150983cd24fb0d6963f7d28e17f72",
                Comparison::Same(Algorithm::Md5),
            ),
            (
                "d41d8cd98f00b204e9800998ecf8427e",
                Comparison::Different(Algorithm::Md5),
            ),
        ] {
            assert_eq!(
                compare(&format!("{mark} {hash}{mark}\n")),
                Some(expected),
                "{mark:?}"
            );
        }
        assert_eq!(compare(&format!("{mark}\n")), None);
        assert_eq!(
            compare(&format!("900150983cd24fb0{mark}d6963f7d28e17f72")),
            Some(Comparison::NotAHash)
        );
    }
    for not_a_hash in [
        "abc",
        "900150983cd24fb0d6963f7d28e17f7",
        "900150983cd24fb0 d6963f7d28e17f7",
        "g00150983cd24fb0d6963f7d28e17f72",
        "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
    ] {
        assert_eq!(
            compare(not_a_hash),
            Some(Comparison::NotAHash),
            "{not_a_hash}"
        );
    }
}

proptest! {
    #[test]
    fn the_size_of_the_chunks_does_not_matter(
        content in prop::collection::vec(any::<u8>(), 0..2_000),
        chunk in 1_usize..500,
    ) {
        prop_assert_eq!(file(&content, chunk), file(&content, 2_000));
    }

    #[test]
    fn a_hash_always_matches_itself(content in ".*") {
        let hashes = text(&content);
        prop_assert_eq!(hashes.bytes, content.len() as u64);
        for algorithm in Algorithm::ALL {
            let typed = format!("  {}\n", hashes.get(algorithm).to_uppercase());
            prop_assert_eq!(hashes.compare(&typed), Some(Comparison::Same(algorithm)));
        }
    }

    #[test]
    fn converting_line_endings_gives_only_that_kind(content in "[a\r\n]{0,12}") {
        for (ending, only) in [
            (LineEnding::Lf, LineEndings::Lf),
            (LineEnding::CrLf, LineEndings::CrLf),
        ] {
            let converted = convert(&content, LineEndings::of(&content), ending);
            let found = LineEndings::of(&converted);
            prop_assert!(found == only || found == LineEndings::None);
            let again = convert(&converted, found, ending);
            prop_assert_eq!(&again, &converted);
        }
    }

    #[test]
    fn comparing_never_panics(content in ".*", expected in ".*") {
        let _ = text(&content).compare(&expected);
    }
}
