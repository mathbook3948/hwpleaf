use super::*;
use crate::fixture::record;

fn parse(bytes: &[u8]) -> Records<'_> {
    let mut budget = u64::MAX;
    Records::parse(bytes, &mut budget).unwrap()
}

#[test]
fn a_record_has_a_tag_a_level_and_its_bytes() {
    let bytes = record(0x42, 3, &[1, 2, 3]);
    let records = parse(&bytes);
    let first = records.get(0).unwrap();
    assert_eq!(
        (first.tag, first.level, first.data),
        (0x42, 3, &[1u8, 2, 3][..])
    );
}

#[test]
fn a_long_record_carries_its_size_after_the_header() {
    let data = vec![7u8; 5000];
    let mut bytes = record(0x43, 1, &data);
    bytes.extend(record(0x44, 1, &[9]));
    let records = parse(&bytes);
    assert_eq!(records.len(), 2);
    assert_eq!(records.get(0).unwrap().data.len(), 5000);
    assert_eq!(records.get(1).unwrap().data, &[9]);
}

#[test]
fn a_size_that_passes_the_bytes_left_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    let lie = (0x43u32 | (0xFFEu32 << 20)).to_le_bytes();
    bytes.extend(lie);
    bytes.extend([1, 2, 3]);
    assert_eq!(parse(&bytes).len(), 1);
}

#[test]
fn a_long_size_that_passes_the_bytes_left_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    bytes.extend((0x43u32 | (0xFFFu32 << 20)).to_le_bytes());
    bytes.extend(u32::MAX.to_le_bytes());
    bytes.extend([0; 8]);
    assert_eq!(parse(&bytes).len(), 1);
}

#[test]
fn a_cut_header_ends_the_stream() {
    let mut bytes = record(0x42, 0, &[1]);
    bytes.extend([0x43, 0]);
    assert_eq!(parse(&bytes).len(), 1);
    let mut long = record(0x42, 0, &[]);
    long.extend((0x43u32 | (0xFFFu32 << 20)).to_le_bytes());
    long.extend([1, 0]);
    assert_eq!(parse(&long).len(), 1);
}

#[test]
fn too_many_records_fail_with_the_limit_error() {
    let bytes = [record(1, 0, &[]), record(2, 0, &[]), record(3, 0, &[])].concat();
    let mut budget = 2;
    let error = Records::parse(&bytes, &mut budget).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
fn children_are_the_records_one_level_below() {
    let bytes = [
        record(1, 0, &[]),
        record(2, 1, &[]),
        record(3, 2, &[]),
        record(4, 1, &[]),
        record(5, 0, &[]),
    ]
    .concat();
    let records = parse(&bytes);
    assert_eq!(records.end(0), 4);
    assert_eq!(records.children(0).collect::<Vec<_>>(), [1, 3]);
    assert_eq!(records.children(1).collect::<Vec<_>>(), [2]);
    assert_eq!(records.children(4).count(), 0);
    assert_eq!(records.end(99), 5);
}

#[test]
fn a_level_that_jumps_still_nests_under_the_record_before_it() {
    let bytes = [record(1, 0, &[]), record(2, 5, &[]), record(3, 1, &[])].concat();
    let records = parse(&bytes);
    assert_eq!(records.children(0).collect::<Vec<_>>(), [1, 2]);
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
