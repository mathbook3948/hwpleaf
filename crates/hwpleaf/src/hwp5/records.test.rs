use super::*;
use crate::error::ErrorKind;
use crate::fixture::record;
use crate::limits::Limits;

fn all(bytes: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
    let mut budget = Budget::unlimited();
    let mut cursor = Cursor::new(bytes);
    let mut found = Vec::new();
    while let Some(record) = cursor.take(&mut budget) {
        found.push((record.tag, record.level, record.data.to_vec()));
    }
    found
}

#[test]
fn a_record_has_a_tag_a_level_and_its_bytes() {
    let bytes = record(0x42, 3, &[1, 2, 3]);
    assert_eq!(all(&bytes), [(0x42, 3, vec![1, 2, 3])]);
}

#[test]
fn a_long_record_carries_its_size_after_the_header() {
    let data = vec![7u8; 5000];
    let mut bytes = record(0x43, 1, &data);
    bytes.extend(record(0x44, 1, &[9]));
    let found = all(&bytes);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].2.len(), 5000);
    assert_eq!(found[1].2, [9]);
}

#[test]
fn a_size_that_passes_the_bytes_left_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    let lie = (0x43u32 | (0xFFEu32 << 20)).to_le_bytes();
    bytes.extend(lie);
    bytes.extend([1, 2, 3]);
    assert_eq!(all(&bytes).len(), 1);
}

#[test]
fn a_long_size_that_passes_the_bytes_left_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    bytes.extend((0x43u32 | (0xFFFu32 << 20)).to_le_bytes());
    bytes.extend(u32::MAX.to_le_bytes());
    bytes.extend([0; 8]);
    assert_eq!(all(&bytes).len(), 1);
}

#[test]
fn a_cut_header_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    bytes.extend([0x43, 0]);
    assert_eq!(all(&bytes).len(), 1);
    let mut long = record(0x42, 0, &[]);
    long.extend((0x43u32 | (0xFFFu32 << 20)).to_le_bytes());
    long.extend([1, 0]);
    assert_eq!(all(&long).len(), 1);
}

#[test]
fn peeking_reads_nothing_and_taking_counts_a_record() {
    let bytes = [record(1, 0, &[]), record(2, 1, &[])].concat();
    let mut budget = Budget::new(&Limits {
        max_records: 1,
        ..Limits::default()
    });
    let mut cursor = Cursor::new(&bytes);
    assert_eq!(cursor.peek().map(|record| record.tag), Some(1));
    assert_eq!(cursor.peek().map(|record| record.tag), Some(1));
    assert_eq!(cursor.take(&mut budget).map(|record| record.tag), Some(1));
    assert!(cursor.take(&mut budget).is_none());
    assert!(!budget.alive());
    assert_eq!(budget.check().unwrap_err().kind(), ErrorKind::LimitExceeded);
}

#[test]
fn a_cursor_costs_no_memory_in_proportion_to_the_records() {
    let bytes = vec![0u8; 4_000_000];
    let mut budget = Budget::unlimited();
    let mut cursor = Cursor::new(&bytes);
    let mut count = 0usize;
    while cursor.take(&mut budget).is_some() {
        count += 1;
    }
    assert_eq!(count, 1_000_000);
    assert_eq!(
        std::mem::size_of::<Cursor<'_>>(),
        3 * std::mem::size_of::<usize>()
    );
}

#[test]
fn fields_read_zero_past_the_end() {
    let mut fields = Fields::new(&[1, 2, 3]);
    assert_eq!(fields.u16(), 0x0201);
    assert_eq!(fields.u32(), 3);
    assert_eq!(fields.u8(), 0);
    assert_eq!(fields.left(), 0);
}

#[test]
fn a_string_is_cut_to_the_bytes_left() {
    let mut data = 100u16.to_le_bytes().to_vec();
    data.extend("ab".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(Fields::new(&data).counted_utf16(), "ab");
}

#[test]
fn a_lone_surrogate_is_replaced() {
    let data = [0x00, 0xD8, b'a', 0];
    assert_eq!(decode_utf16(&data), "\u{FFFD}a");
}
