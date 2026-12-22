use super::*;
use crate::hwpx::fixture::zip;

fn open(bytes: &[u8]) -> Result<Archive<'_>, Error> {
    Archive::open(bytes, &Limits::default(), &mut Budget::unlimited())
}

fn kind<T: std::fmt::Debug>(result: Result<T, Error>) -> ErrorKind {
    result.unwrap_err().kind()
}

fn position(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap()
}

#[test]
fn crc32_matches_the_known_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
}

fn crc32_bit_by_bit(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn crc32_of_every_length_matches_the_bit_by_bit_sum() {
    assert_eq!(
        crc32(b"The quick brown fox jumps over the lazy dog"),
        0x414F_A339
    );
    let data: Vec<u8> = (0..300u32).map(|n| (n * 151 + 7) as u8).collect();
    for length in 0..data.len() {
        let head = &data[..length];
        assert_eq!(crc32(head), crc32_bit_by_bit(head), "{length}");
    }
}

#[test]
fn reads_stored_and_deflated_entries() {
    let text = "deflate me ".repeat(500);
    for deflate in [false, true] {
        let bytes = zip(
            &[
                ("a.txt", b"alpha"),
                ("dir/b.txt", text.as_bytes()),
                ("e", b""),
            ],
            deflate,
        );
        let mut archive = open(&bytes).unwrap();
        assert_eq!(archive.read("a.txt").unwrap().unwrap(), b"alpha");
        assert_eq!(archive.read("dir/b.txt").unwrap().unwrap(), text.as_bytes());
        assert_eq!(archive.read("e").unwrap().unwrap(), b"");
    }
}

#[test]
fn names_match_ignoring_case_a_leading_slash_and_backslashes() {
    let bytes = zip(&[("/Contents\\Header.XML", b"x")], false);
    let mut archive = open(&bytes).unwrap();
    assert!(archive.contains("contents/header.xml"));
    assert!(archive.read("/CONTENTS/HEADER.xml").unwrap().is_some());
    assert_eq!(archive.read("other").unwrap(), None);
}

#[test]
fn the_first_duplicate_entry_wins() {
    let bytes = zip(&[("a.txt", b"first"), ("A.TXT", b"second")], false);
    let mut archive = open(&bytes).unwrap();
    assert_eq!(archive.read("a.txt").unwrap().unwrap(), b"first");
}

#[test]
fn a_flipped_data_byte_fails_the_crc_check() {
    let mut bytes = zip(&[("a.txt", b"hello world")], false);
    let at = position(&bytes, b"hello world");
    bytes[at] ^= 0xFF;
    let mut archive = open(&bytes).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::Damaged);
}

#[test]
fn bytes_that_are_not_a_zip_are_not_hwp() {
    for bytes in [&b"just some text"[..], b""] {
        assert_eq!(kind(open(bytes)), ErrorKind::NotHwp);
    }
}

#[test]
fn more_entries_than_the_record_budget_are_refused() {
    let bytes = zip(&[("a", b"1"), ("b", b"2"), ("c", b"3")], false);
    let few = |records: u64| {
        Budget::new(&Limits {
            max_records: records,
            ..Limits::default()
        })
    };
    let result = Archive::open(&bytes, &Limits::default(), &mut few(2));
    assert_eq!(kind(result), ErrorKind::LimitExceeded);
    Archive::open(&bytes, &Limits::default(), &mut few(3)).unwrap();
}

#[test]
fn the_entries_are_charged_to_the_memory_budget() {
    let bytes = zip(&[("a", b"1"), ("b", b"2"), ("c", b"3")], false);
    let mut small = Budget::new(&Limits {
        max_memory_bytes: 64,
        ..Limits::default()
    });
    let result = Archive::open(&bytes, &Limits::default(), &mut small);
    assert_eq!(kind(result), ErrorKind::LimitExceeded);
}

#[test]
fn an_entry_over_the_stream_limit_is_refused() {
    let bytes = zip(&[("a.txt", b"0123456789")], false);
    let limits = Limits {
        max_stream_bytes: 9,
        ..Limits::default()
    };
    let mut archive = Archive::open(&bytes, &limits, &mut Budget::unlimited()).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::LimitExceeded);
}

#[test]
fn the_total_limit_spans_reads() {
    let bytes = zip(&[("a", b"0123456789"), ("b", b"0123456789")], false);
    let limits = Limits {
        max_total_bytes: 15,
        ..Limits::default()
    };
    let mut archive = Archive::open(&bytes, &limits, &mut Budget::unlimited()).unwrap();
    assert!(archive.read("a").unwrap().is_some());
    assert_eq!(kind(archive.read("b")), ErrorKind::LimitExceeded);
}

#[test]
fn a_lying_uncompressed_size_never_inflates_past_the_declared_size() {
    let big = vec![0u8; 4 * 1024 * 1024];
    let mut bytes = zip(&[("a.txt", &big)], true);
    let header = position(&bytes, &CENTRAL_HEADER.to_le_bytes());
    bytes[header + 24..header + 28].copy_from_slice(&10u32.to_le_bytes());
    let mut archive = open(&bytes).unwrap();
    assert!(matches!(
        kind(archive.read("a.txt")),
        ErrorKind::Damaged | ErrorKind::LimitExceeded
    ));
}

#[test]
fn a_declared_size_no_deflate_data_of_that_length_can_reach_is_damage() {
    let mut bytes = zip(&[("a.txt", b"hello")], true);
    let header = position(&bytes, &CENTRAL_HEADER.to_le_bytes());
    bytes[header + 24..header + 28].copy_from_slice(&(1024u32 * 1024).to_le_bytes());
    let mut archive = open(&bytes).unwrap();
    let error = archive.read("a.txt").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Damaged);
    assert!(error.to_string().contains("decompresses to 5 bytes"));
}

#[test]
fn encrypted_and_unknown_methods_fail_only_when_read() {
    let mut bytes = zip(&[("a.txt", b"x"), ("b.txt", b"y")], false);
    let first = position(&bytes, &CENTRAL_HEADER.to_le_bytes());
    bytes[first + 8] = 1;
    let mut archive = open(&bytes).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::Damaged);
    assert!(archive.read("b.txt").unwrap().is_some());
    let mut exotic = zip(&[("a.txt", b"x")], false);
    let header = position(&exotic, &CENTRAL_HEADER.to_le_bytes());
    exotic[header + 10] = 12;
    let mut archive = open(&exotic).unwrap();
    assert_eq!(kind(archive.read("a.txt")), ErrorKind::Damaged);
}

#[test]
fn every_truncation_of_a_valid_archive_is_handled() {
    let bytes = zip(
        &[("a.txt", b"alpha alpha alpha"), ("b/c.txt", b"gamma")],
        true,
    );
    for length in 0..bytes.len() {
        let prefix = bytes.get(..length).unwrap();
        if let Ok(mut archive) = open(prefix) {
            let _ = archive.read("a.txt");
            let _ = archive.read("b/c.txt");
        }
    }
}

#[test]
fn every_single_byte_change_of_a_valid_archive_is_handled() {
    let bytes = zip(&[("a.txt", b"alpha alpha"), ("b.txt", b"gamma")], true);
    for at in 0..bytes.len() {
        let mut copy = bytes.clone();
        copy[at] ^= 0xA5;
        if let Ok(mut archive) = open(&copy) {
            let _ = archive.read("a.txt");
            let _ = archive.read("b.txt");
        }
    }
}
