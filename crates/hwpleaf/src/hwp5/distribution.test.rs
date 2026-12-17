use super::*;

const SAMPLE_RECORD: [&str; 8] = [
    "e5875b679292929292d792a792a19240774377467712566ef3b7f3b7f3c6f3c4",
    "f3cbf3c0f3cbf3b0003800ad98dd98af98f6b387b3f5b3803a023a793a0e3aa9",
    "9aac9ad89aae9adb9adb053605fbcefdce3f7a4f7a4b7a4c7a7bfa7ab4b4b4b4",
    "b4b4b4b4b4b4b4b4b4b4b4b43d3d3d3d3d3d3d3d3d3df0f0f0f0f0f0f0f0cfcf",
    "cfcfcfcfcfcfcfcfcfcfcfcfcf4c4c4c4ce8e8e8e8e8e8e8e8e8e8e8e8e8e8e8",
    "cf5d5d5d5d5daaaaaaaaaaaaaaaaaaaaaaaa8c8c8c8c8c8c8c8c8c8c8cbdbdfb",
    "fbfbfbfbfbfbfbfbfbfbfbfbfbfb5d5d5d5d5d5d5d3c3c3c3c3c3c3c3c3c3c55",
    "55555555555555555514141414141414141414141414142a2a2a2a2a2a2a2a2a",
];

fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn sample_record() -> Vec<u8> {
    hex(&SAMPLE_RECORD.concat())
}

fn record_for(seed: u32, key: &[u8; KEY_BYTES]) -> Vec<u8> {
    crate::fixture::distribution_record(seed, key)
}

fn encrypted_stream(seed: u32, key: &[u8; KEY_BYTES], body: &[u8]) -> Vec<u8> {
    crate::fixture::view_stream(seed, key, body)
}

#[test]
fn the_generator_gives_the_visual_c_sequence_for_seed_one() {
    let mut generator = Generator::new(1);
    let first: Vec<u32> = (0..5).map(|_| generator.next()).collect();
    assert_eq!(first, [41, 18467, 6334, 26500, 19169]);
}

#[test]
fn the_pad_matches_the_independent_one_of_the_fixture() {
    for seed in [0, 1, 0x675B_87E5, u32::MAX] {
        assert_eq!(pad(seed).to_vec(), crate::fixture::pad_stream(seed));
    }
}

#[test]
fn the_pad_repeats_each_value_by_a_count_from_one_to_sixteen() {
    let pad = pad(0x675B_87E5);
    assert_eq!(&pad[..6], &[0xDB, 0x92, 0x92, 0x92, 0x92, 0x92][..]);
    let longest = pad
        .chunk_by(|a, b| a == b)
        .map(<[u8]>::len)
        .max()
        .unwrap_or(0);
    assert!(longest <= 32);
    assert_eq!(pad.len(), DATA_BYTES);
}

#[test]
fn the_key_of_a_real_distribution_record_is_found() {
    assert_eq!(
        key(&sample_record()),
        Some(hex("45003500330037003400310044003800").try_into().unwrap())
    );
}

#[test]
fn a_synthetic_record_gives_back_its_key_at_every_offset() {
    let wanted: [u8; KEY_BYTES] = *b"0123456789abcdef";
    for low in 0..16u32 {
        let seed = 0x1234_5600 | low;
        assert_eq!(key(&record_for(seed, &wanted)), Some(wanted), "{seed:#x}");
    }
}

#[test]
fn a_record_shorter_than_256_bytes_has_no_key() {
    let record = record_for(7, b"0123456789abcdef");
    for length in [0, 1, 3, 4, 100, 255] {
        assert_eq!(key(&record[..length]), None, "{length}");
    }
}

#[test]
fn a_record_longer_than_256_bytes_still_gives_its_key() {
    let mut record = record_for(7, b"0123456789abcdef");
    record.extend_from_slice(&[9; 40]);
    assert_eq!(key(&record), Some(*b"0123456789abcdef"));
}

#[test]
fn a_stream_is_decrypted_after_its_record() {
    let key = *b"0123456789abcdef";
    let body: Vec<u8> = (0..100u8).collect();
    let mut stream = encrypted_stream(0x00AB_CDEF, &key, &body);
    assert_eq!(decrypt(&mut stream), Some(()));
    assert_eq!(&stream[..100], body.as_slice());
    assert_eq!(stream.len(), 112);
}

#[test]
fn a_stream_cut_inside_a_block_keeps_the_whole_blocks() {
    let key = *b"0123456789abcdef";
    let body: Vec<u8> = (0..64u8).collect();
    let mut stream = encrypted_stream(5, &key, &body);
    stream.truncate(4 + DATA_BYTES + 16 * 2 + 7);
    assert_eq!(decrypt(&mut stream), Some(()));
    assert_eq!(stream, &body[..32]);
}

#[test]
fn a_stream_without_a_usable_record_is_refused() {
    let key = *b"0123456789abcdef";
    let good = encrypted_stream(5, &key, &[1; 32]);
    let mut wrong_tag = good.clone();
    wrong_tag[0] = 0x42;
    let short = crate::fixture::record(TAG_DISTRIBUTE_DOC_DATA, 0, &[0; 255]);
    for mut stream in [
        Vec::new(),
        vec![0x1C],
        good[..100].to_vec(),
        wrong_tag,
        short,
    ] {
        assert_eq!(decrypt(&mut stream), None);
    }
}

#[test]
fn a_stream_with_only_its_record_decrypts_to_nothing() {
    let key = *b"0123456789abcdef";
    let mut stream = crate::fixture::record(TAG_DISTRIBUTE_DOC_DATA, 0, &record_for(3, &key));
    assert_eq!(decrypt(&mut stream), Some(()));
    assert!(stream.is_empty());
}

#[test]
fn decryption_work_grows_in_line_with_the_stream() {
    let key = *b"0123456789abcdef";
    let work = |blocks: usize| {
        let mut stream = encrypted_stream(9, &key, &vec![0u8; blocks * 16]);
        crate::work::measure(|| decrypt(&mut stream)).1
    };
    let small = work(100);
    assert!(small > 0);
    assert!(work(400) <= 5 * small + 512);
}
