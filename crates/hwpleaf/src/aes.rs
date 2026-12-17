const ROUNDS: usize = 10;
const BLOCK: usize = 16;

const fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            product ^= a;
        }
        let carry = a & 0x80;
        a <<= 1;
        if carry != 0 {
            a ^= 0x1B;
        }
        b >>= 1;
    }
    product
}

const fn inverse(value: u8) -> u8 {
    let mut result = 1u8;
    let mut base = value;
    let mut power = 254u8;
    while power != 0 {
        if power & 1 != 0 {
            result = multiply(result, base);
        }
        base = multiply(base, base);
        power >>= 1;
    }
    if value == 0 { 0 } else { result }
}

const fn forward_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut x = 0usize;
    while x < 256 {
        let inv = inverse(x as u8);
        table[x] = inv
            ^ inv.rotate_left(1)
            ^ inv.rotate_left(2)
            ^ inv.rotate_left(3)
            ^ inv.rotate_left(4)
            ^ 0x63;
        x += 1;
    }
    table
}

const fn backward_table(forward: &[u8; 256]) -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut x = 0usize;
    while x < 256 {
        table[forward[x] as usize] = x as u8;
        x += 1;
    }
    table
}

const SUBSTITUTE: [u8; 256] = forward_table();
const UNSUBSTITUTE: [u8; 256] = backward_table(&SUBSTITUTE);

/// The decrypt direction of AES-128, with the round keys of one key.
///
/// It is not constant-time and does not need to be: the only use is to undo the obfuscation of a
/// distribution document, whose key is stored in the file itself.
#[derive(Clone, Debug)]
pub(crate) struct Aes128 {
    round_keys: [[u8; BLOCK]; ROUNDS + 1],
}

impl Aes128 {
    pub(crate) fn new(key: &[u8; BLOCK]) -> Self {
        let mut words = [[0u8; 4]; 4 * (ROUNDS + 1)];
        for (word, bytes) in words.iter_mut().zip(key.as_chunks::<4>().0) {
            *word = *bytes;
        }
        let mut round_constant = 1u8;
        for at in 4..words.len() {
            let mut word = words[at - 1];
            if at % 4 == 0 {
                word.rotate_left(1);
                for byte in &mut word {
                    *byte = SUBSTITUTE[usize::from(*byte)];
                }
                word[0] ^= round_constant;
                round_constant = multiply(round_constant, 2);
            }
            for (byte, earlier) in word.iter_mut().zip(words[at - 4]) {
                *byte ^= earlier;
            }
            words[at] = word;
        }
        let mut round_keys = [[0u8; BLOCK]; ROUNDS + 1];
        for (round_key, group) in round_keys.iter_mut().zip(words.as_chunks::<4>().0) {
            for (target, word) in round_key.as_chunks_mut::<4>().0.iter_mut().zip(group) {
                *target = *word;
            }
        }
        Self { round_keys }
    }

    /// Decrypts every whole block of `data` in place as ECB and returns how many bytes that
    /// covers. The bytes after the last whole block are left as they are.
    pub(crate) fn decrypt_ecb(&self, data: &mut [u8]) -> usize {
        let mut done = 0usize;
        for block in data.as_chunks_mut::<BLOCK>().0 {
            crate::work::add(1);
            self.decrypt_block(block);
            done += BLOCK;
        }
        done
    }

    fn decrypt_block(&self, state: &mut [u8; BLOCK]) {
        add_round_key(state, &self.round_keys[ROUNDS]);
        for round in (0..ROUNDS).rev() {
            unshift_rows(state);
            for byte in state.iter_mut() {
                *byte = UNSUBSTITUTE[usize::from(*byte)];
            }
            add_round_key(state, &self.round_keys[round]);
            if round != 0 {
                for column in state.as_chunks_mut::<4>().0 {
                    unmix_column(column);
                }
            }
        }
    }
}

fn add_round_key(state: &mut [u8; BLOCK], key: &[u8; BLOCK]) {
    for (byte, key_byte) in state.iter_mut().zip(key) {
        *byte ^= key_byte;
    }
}

fn unshift_rows(state: &mut [u8; BLOCK]) {
    let before = *state;
    for column in 0..4 {
        for row in 0..4 {
            state[((column + row) % 4) * 4 + row] = before[column * 4 + row];
        }
    }
}

fn unmix_column(column: &mut [u8; 4]) {
    let [a, b, c, d] = *column;
    column[0] = multiply(a, 14) ^ multiply(b, 11) ^ multiply(c, 13) ^ multiply(d, 9);
    column[1] = multiply(a, 9) ^ multiply(b, 14) ^ multiply(c, 11) ^ multiply(d, 13);
    column[2] = multiply(a, 13) ^ multiply(b, 9) ^ multiply(c, 14) ^ multiply(d, 11);
    column[3] = multiply(a, 11) ^ multiply(b, 13) ^ multiply(c, 9) ^ multiply(d, 14);
}

#[cfg(test)]
#[path = "aes.test.rs"]
mod tests;
