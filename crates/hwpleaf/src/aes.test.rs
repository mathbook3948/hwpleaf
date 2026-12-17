use super::*;

fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn key(text: &str) -> [u8; BLOCK] {
    hex(text).try_into().unwrap()
}

fn decrypts(key_hex: &str, cipher_hex: &str, plain_hex: &str) {
    let mut data = hex(cipher_hex);
    let done = Aes128::new(&key(key_hex)).decrypt_ecb(&mut data);
    assert_eq!(done, 16);
    assert_eq!(data, hex(plain_hex), "{key_hex} {cipher_hex}");
}

#[test]
fn the_sbox_has_its_known_corners() {
    assert_eq!(SUBSTITUTE[0x00], 0x63);
    assert_eq!(SUBSTITUTE[0x01], 0x7C);
    assert_eq!(SUBSTITUTE[0x53], 0xED);
    assert_eq!(SUBSTITUTE[0xFF], 0x16);
    assert_eq!(UNSUBSTITUTE[0x63], 0x00);
}

#[test]
fn fips_197_appendix_c_1_decrypts() {
    decrypts(
        "000102030405060708090a0b0c0d0e0f",
        "69c4e0d86a7b0430d8cdb78070b4c55a",
        "00112233445566778899aabbccddeeff",
    );
}

#[test]
fn fips_197_appendix_b_decrypts() {
    decrypts(
        "2b7e151628aed2a6abf7158809cf4f3c",
        "3925841d02dc09fbdc118597196a0b32",
        "3243f6a8885a308d313198a2e0370734",
    );
}

#[test]
fn the_round_keys_of_fips_197_appendix_a_1_are_expanded() {
    let cipher = Aes128::new(&key("2b7e151628aed2a6abf7158809cf4f3c"));
    assert_eq!(
        cipher.round_keys[1].to_vec(),
        hex("a0fafe1788542cb123a339392a6c7605")
    );
    assert_eq!(
        cipher.round_keys[10].to_vec(),
        hex("d014f9a8c9ee2589e13f0cc8b6630ca6")
    );
}

#[test]
fn the_aesavs_gfsbox_vectors_decrypt() {
    let zero = "00000000000000000000000000000000";
    for (plain, cipher) in [
        (
            "f34481ec3cc627bacd5dc3fb08f273e6",
            "0336763e966d92595a567cc9ce537f5e",
        ),
        (
            "9798c4640bad75c7c3227db910174e72",
            "a9a1631bf4996954ebc093957b234589",
        ),
        (
            "96ab5c2ff612d9dfaae8c31f30c42168",
            "ff4f8391a6a40ca5b25d23bedd44a597",
        ),
        (
            "6a118a874519e64e9963798a503f1d35",
            "dc43be40be0e53712f7e2bf5ca707209",
        ),
        (
            "cb9fceec81286ca3e989bd979b0cb284",
            "92beedab1895a94faa69b632e5cc47ce",
        ),
        (
            "b26aeb1874e47ca8358ff22378f09144",
            "459264f4798f6a78bacb89c15ed3d601",
        ),
        (
            "58c8e00b2631686d54eab84b91f0aca1",
            "08a4e2efec8a8e3312ca7460b9040bbf",
        ),
    ] {
        decrypts(zero, cipher, plain);
    }
}

#[test]
fn the_aesavs_varkey_and_vartxt_vectors_decrypt() {
    let zero = "00000000000000000000000000000000";
    decrypts(
        "80000000000000000000000000000000",
        "0edd33d3c621e546455bd8ba1418bec8",
        zero,
    );
    decrypts(
        "ffffffffffffffffffffffffffffffff",
        "a1f6258c877d5fcd8964484538bfc92c",
        zero,
    );
    decrypts(
        zero,
        "3ad78e726c1ec02b7ebfe92b23d9ec34",
        "80000000000000000000000000000000",
    );
}

#[test]
fn many_blocks_decrypt_and_a_partial_tail_is_left_alone() {
    let k = key("000102030405060708090a0b0c0d0e0f");
    let plain: Vec<u8> = (0..=255u8).cycle().take(16 * 7).collect();
    let mut data = crate::fixture::aes_encrypt_ecb(&k, &plain);
    data.extend_from_slice(&[1, 2, 3]);
    let done = Aes128::new(&k).decrypt_ecb(&mut data);
    assert_eq!(done, plain.len());
    assert_eq!(&data[..done], plain.as_slice());
    assert_eq!(&data[done..], &[1, 2, 3]);
}

#[test]
fn work_grows_in_line_with_the_input() {
    let cipher = Aes128::new(&[7; BLOCK]);
    let run = |blocks: usize| {
        crate::work::measure(|| cipher.decrypt_ecb(&mut vec![0u8; blocks * BLOCK])).1
    };
    let small = run(100);
    assert!(run(400) <= 5 * small + 16);
}
