use crate::aes::Aes128;
use crate::hwp5::records::Cursor;
use crate::hwp5::records::Record;

const TAG_DISTRIBUTE_DOC_DATA: u16 = 28;
const DATA_BYTES: usize = 256;
const SEED_BYTES: usize = 4;
const KEY_BYTES: usize = 16;

struct Generator {
    state: u32,
}

impl Generator {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.state >> 16) & 0x7FFF
    }
}

fn pad(seed: u32) -> [u8; DATA_BYTES] {
    let mut generator = Generator::new(seed);
    let mut pad = [0u8; DATA_BYTES];
    let mut at = 0usize;
    while at < DATA_BYTES {
        let value = (generator.next() & 0xFF) as u8;
        let repeat = ((generator.next() & 0x0F) + 1) as usize;
        for slot in pad.iter_mut().skip(at).take(repeat) {
            *slot = value;
            crate::work::add(1);
        }
        at += repeat;
    }
    pad
}

/// The AES key a distribution record carries, or `None` when the record is shorter than the
/// 256 bytes the format gives it.
///
/// The first four bytes are the seed of a linear congruential generator, which makes a pad that
/// the record is XORed with, and the key is 16 bytes of the result from an offset the seed gives.
pub(crate) fn key(record: &[u8]) -> Option<[u8; KEY_BYTES]> {
    let data = record.get(..DATA_BYTES)?;
    let seed = u32::from_le_bytes(data.first_chunk::<SEED_BYTES>().copied()?);
    let pad = pad(seed);
    let mut plain = [0u8; DATA_BYTES];
    for ((out, byte), mask) in plain.iter_mut().zip(data).zip(pad) {
        *out = byte ^ mask;
    }
    let offset = (seed & 0x0F) as usize + SEED_BYTES;
    plain.get(offset..offset + KEY_BYTES)?.try_into().ok()
}

/// Replaces an encrypted view stream by the bytes it holds once decrypted: the leading
/// distribution record is dropped, and every whole block after it is decrypted in place. A tail
/// that is not a whole block is cut off, which is a damaged stream, and `None` says that the
/// stream does not start with a usable distribution record.
pub(crate) fn decrypt(stream: &mut Vec<u8>) -> Option<()> {
    let (Record { tag, data, .. }, start) = Cursor::new(stream).peek_end()?;
    if tag != TAG_DISTRIBUTE_DOC_DATA {
        return None;
    }
    let key = key(data)?;
    stream.drain(..start);
    let done = Aes128::new(&key).decrypt_ecb(stream);
    stream.truncate(done);
    Some(())
}

#[cfg(test)]
#[path = "distribution.test.rs"]
mod tests;
