//! Lucene's `ForUtil`/`PForUtil` packed integer blocks.
//!
//! These are the frame-of-reference (FOR) encodings the postings format uses for
//! its 256-value blocks. [`ForUtil`] packs a block of 256 small non-negative
//! integers at a fixed bit width; [`PForUtil`] wraps it with a patched scheme
//! that spends a few exceptions to lower the bit width. Both follow Lucene's
//! generated `ForUtil` byte layout exactly.
//!
//! The layout packs into 32-bit words with the same lane tricks and the same
//! little-endian `writeInt`s, so the payloads are byte-for-byte compatible.

/// The number of integers in one packed block.
///
/// Matches `ForUtil.BLOCK_SIZE`.
pub const FOR_BLOCK_SIZE: usize = 256;

const FOR_BLOCK_SIZE_LOG2: u32 = 8;
const MAX_EXCEPTIONS: usize = 7;

fn mask32(bits: u32) -> i32 {
    if bits >= 32 {
        -1
    } else {
        ((1u32 << bits) - 1) as i32
    }
}

fn expand_mask16(mask16: i32) -> i32 {
    mask16 | (mask16 << 16)
}

fn mask16(bits: u32) -> i32 {
    expand_mask16(mask32(bits) & 0xFFFF)
}

fn mask8(bits: u32) -> i32 {
    let mask8 = mask32(bits) & 0xFF;
    expand_mask16(mask8 | (mask8 << 8))
}

fn primitive_mask(primitive_size: u32, bits: u32) -> i32 {
    match primitive_size {
        8 => mask8(bits),
        16 => mask16(bits),
        _ => mask32(bits),
    }
}

/// The number of bytes [`ForUtil::encode`] writes for a block of `bits_per_value`.
///
/// Matches `ForUtil.numBytes`.
pub fn num_bytes(bits_per_value: u32) -> usize {
    (bits_per_value << (FOR_BLOCK_SIZE_LOG2 - 3)) as usize
}

/// Packs blocks of 256 integers at a fixed bit width.
///
/// Matches `org.apache.lucene.codecs.lucene104.ForUtil`.
pub struct ForUtil {
    tmp: [i32; FOR_BLOCK_SIZE],
}

impl Default for ForUtil {
    fn default() -> Self {
        Self::new()
    }
}

impl ForUtil {
    /// Creates an encoder/decoder with scratch space for one block.
    pub fn new() -> Self {
        ForUtil {
            tmp: [0; FOR_BLOCK_SIZE],
        }
    }

    /// Encodes 256 integers at `bits_per_value` bits each, appending the bytes.
    ///
    /// `ints` may be reordered in place, exactly as Lucene's `encode` does.
    pub fn encode(
        &mut self,
        ints: &mut [i32; FOR_BLOCK_SIZE],
        bits_per_value: u32,
        out: &mut Vec<u8>,
    ) {
        let primitive_size = if bits_per_value <= 8 {
            collapse8(ints);
            8
        } else if bits_per_value <= 16 {
            collapse16(ints);
            16
        } else {
            32
        };
        self.encode_with(ints, bits_per_value, primitive_size, out);
    }

    #[allow(clippy::assign_op_pattern)]
    fn encode_with(
        &mut self,
        ints: &[i32; FOR_BLOCK_SIZE],
        bits_per_value: u32,
        primitive_size: u32,
        out: &mut Vec<u8>,
    ) {
        let num_ints = (FOR_BLOCK_SIZE as u32) * primitive_size / 32;
        let num_ints_per_shift = (bits_per_value * 8) as usize;
        let tmp = &mut self.tmp;

        let mut idx = 0usize;
        let mut shift = primitive_size as i32 - bits_per_value as i32;
        for slot in tmp.iter_mut().take(num_ints_per_shift) {
            *slot = ints[idx] << shift;
            idx += 1;
        }
        shift -= bits_per_value as i32;
        while shift >= 0 {
            for slot in tmp.iter_mut().take(num_ints_per_shift) {
                *slot |= ints[idx] << shift;
                idx += 1;
            }
            shift -= bits_per_value as i32;
        }

        let remaining_bits_per_int = (shift + bits_per_value as i32) as u32;
        let mask_remaining = primitive_mask(primitive_size, remaining_bits_per_int);

        let mut tmp_idx = 0usize;
        let mut remaining_bits_per_value = bits_per_value;
        while idx < num_ints as usize {
            if remaining_bits_per_value >= remaining_bits_per_int {
                remaining_bits_per_value -= remaining_bits_per_int;
                tmp[tmp_idx] |=
                    ((ints[idx] as u32 >> remaining_bits_per_value) as i32) & mask_remaining;
                tmp_idx += 1;
                if remaining_bits_per_value == 0 {
                    idx += 1;
                    remaining_bits_per_value = bits_per_value;
                }
            } else {
                let mask1 = primitive_mask(primitive_size, remaining_bits_per_value);
                let mask2 = primitive_mask(
                    primitive_size,
                    remaining_bits_per_int - remaining_bits_per_value,
                );
                tmp[tmp_idx] |=
                    (ints[idx] & mask1) << (remaining_bits_per_int - remaining_bits_per_value);
                remaining_bits_per_value =
                    bits_per_value - remaining_bits_per_int + remaining_bits_per_value;
                idx += 1;
                tmp[tmp_idx] |= ((ints[idx] as u32 >> remaining_bits_per_value) as i32) & mask2;
                tmp_idx += 1;
            }
        }

        for &word in tmp.iter().take(num_ints_per_shift) {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
}

fn read_int(input: &[u8], pos: &mut usize) -> i32 {
    let value = i32::from_le_bytes(input[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    value
}

impl ForUtil {
    /// Decodes a block encoded at `bits_per_value` bits each.
    ///
    /// Matches `ForUtil.decode`.
    pub fn decode(
        &mut self,
        bits_per_value: u32,
        input: &[u8],
        pos: &mut usize,
        ints: &mut [i32; FOR_BLOCK_SIZE],
    ) {
        match bits_per_value {
            1 => {
                decode_small(input, pos, ints, &mut self.tmp, 8, 7, 1, 1);
                expand8(ints);
            }
            2 => {
                decode_small(input, pos, ints, &mut self.tmp, 16, 6, 2, 2);
                expand8(ints);
            }
            3 => {
                decode3(input, pos, ints, &mut self.tmp);
                expand8(ints);
            }
            4 => {
                decode_small(input, pos, ints, &mut self.tmp, 32, 4, 4, 4);
                expand8(ints);
            }
            5 => {
                decode5(input, pos, ints, &mut self.tmp);
                expand8(ints);
            }
            6 => {
                decode6(input, pos, ints, &mut self.tmp);
                expand8(ints);
            }
            7 => {
                decode7(input, pos, ints, &mut self.tmp);
                expand8(ints);
            }
            8 => {
                for value in ints.iter_mut().take(64) {
                    *value = read_int(input, pos);
                }
                expand8(ints);
            }
            9 => {
                decode9(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            10 => {
                decode10(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            11 => {
                decode11(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            12 => {
                decode12(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            13 => {
                decode13(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            14 => {
                decode14(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            15 => {
                decode15(input, pos, ints, &mut self.tmp);
                expand16(ints);
            }
            16 => {
                for value in ints.iter_mut().take(128) {
                    *value = read_int(input, pos);
                }
                expand16(ints);
            }
            _ => decode_slow(bits_per_value, input, pos, ints, &mut self.tmp),
        }
    }
}

/// Decodes the `bitsPerValue <= 16` decoders that read `count` words, spread
/// them into `ints[0..count*(max_iter+1)]`, mask the words and append them.
#[allow(clippy::too_many_arguments)]
fn decode_small(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
    count: usize,
    b_shift: i32,
    dec: i32,
    mask_bits: u32,
) {
    for value in tmp.iter_mut().take(count) {
        *value = read_int(input, pos);
    }
    let max_iter = (b_shift - 1) / dec;
    for j in 0..=max_iter {
        let shift = (b_shift - j * dec) as u32;
        for i in 0..count {
            ints[count * j as usize + i] = ((tmp[i] as u32 >> shift) as i32) & mask8(mask_bits);
        }
    }
    let c_index = count * (max_iter as usize + 1);
    for i in 0..count {
        ints[c_index + i] = tmp[i] & mask8(mask_bits);
    }
}

fn decode_slow(
    bits_per_value: u32,
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    let num_ints = (bits_per_value << 3) as usize;
    let mask = mask32(bits_per_value);
    for value in tmp.iter_mut().take(num_ints) {
        *value = read_int(input, pos);
    }
    let shift = 32 - bits_per_value;
    for i in 0..num_ints {
        ints[i] = ((tmp[i] as u32 >> shift) as i32) & mask;
    }
    let remaining_bits_per_int = shift;
    let mask_remaining = mask32(remaining_bits_per_int);
    let mut tmp_idx = 0usize;
    let mut remaining_bits = remaining_bits_per_int as i32;
    for slot in ints.iter_mut().take(FOR_BLOCK_SIZE).skip(num_ints) {
        let mut b = bits_per_value as i32 - remaining_bits;
        let mut l = (tmp[tmp_idx] & mask32(remaining_bits as u32)) << b;
        tmp_idx += 1;
        while b >= remaining_bits_per_int as i32 {
            b -= remaining_bits_per_int as i32;
            l |= (tmp[tmp_idx] & mask_remaining) << b;
            tmp_idx += 1;
        }
        if b > 0 {
            l |= ((tmp[tmp_idx] as u32 >> (remaining_bits_per_int as i32 - b)) as i32)
                & mask32(b as u32);
            remaining_bits = remaining_bits_per_int as i32 - b;
        } else {
            remaining_bits = remaining_bits_per_int as i32;
        }
        *slot = l;
    }
}

fn decode3(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(24) {
        *value = read_int(input, pos);
    }
    for j in 0..2usize {
        let shift = (5 - j as i32 * 3) as u32;
        for i in 0..24 {
            ints[24 * j + i] = ((tmp[i] as u32 >> shift) as i32) & mask8(3);
        }
    }
    for value in tmp.iter_mut().take(24) {
        *value &= mask8(2);
    }
    for iter in 0..8usize {
        let t = iter * 3;
        let o = 48 + iter * 2;
        ints[o] = (tmp[t] << 1) | ((tmp[t + 1] as u32 >> 1) as i32 & mask8(1));
        ints[o + 1] = ((tmp[t + 1] & mask8(1)) << 2) | tmp[t + 2];
    }
}

fn decode5(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(40) {
        *value = read_int(input, pos);
    }
    for i in 0..40 {
        ints[i] = ((tmp[i] as u32 >> 3) as i32) & mask8(5);
    }
    for value in tmp.iter_mut().take(40) {
        *value &= mask8(3);
    }
    for iter in 0..8usize {
        let t = iter * 5;
        let o = 40 + iter * 3;
        ints[o] = (tmp[t] << 2) | ((tmp[t + 1] as u32 >> 1) as i32 & mask8(2));
        ints[o + 1] = ((tmp[t + 1] & mask8(1)) << 4)
            | (tmp[t + 2] << 1)
            | ((tmp[t + 3] as u32 >> 2) as i32 & mask8(1));
        ints[o + 2] = ((tmp[t + 3] & mask8(2)) << 3) | tmp[t + 4];
    }
}

fn decode6(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(48) {
        *value = read_int(input, pos);
    }
    for i in 0..48 {
        ints[i] = ((tmp[i] as u32 >> 2) as i32) & mask8(6);
    }
    for value in tmp.iter_mut().take(48) {
        *value &= mask8(2);
    }
    for iter in 0..16usize {
        let t = iter * 3;
        ints[48 + iter] = (tmp[t] << 4) | (tmp[t + 1] << 2) | tmp[t + 2];
    }
}

fn decode7(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(56) {
        *value = read_int(input, pos);
    }
    for i in 0..56 {
        ints[i] = ((tmp[i] as u32 >> 1) as i32) & mask8(7);
    }
    for value in tmp.iter_mut().take(56) {
        *value &= mask8(1);
    }
    for iter in 0..8usize {
        let t = iter * 7;
        let mut l = tmp[t] << 6;
        l |= tmp[t + 1] << 5;
        l |= tmp[t + 2] << 4;
        l |= tmp[t + 3] << 3;
        l |= tmp[t + 4] << 2;
        l |= tmp[t + 5] << 1;
        l |= tmp[t + 6];
        ints[56 + iter] = l;
    }
}

fn decode9(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(72) {
        *value = read_int(input, pos);
    }
    for i in 0..72 {
        ints[i] = ((tmp[i] as u32 >> 7) as i32) & mask16(9);
    }
    for value in tmp.iter_mut().take(72) {
        *value &= mask16(7);
    }
    for iter in 0..8usize {
        let t = iter * 9;
        let o = 72 + iter * 7;
        ints[o] = (tmp[t] << 2) | ((tmp[t + 1] as u32 >> 5) as i32 & mask16(2));
        ints[o + 1] =
            ((tmp[t + 1] & mask16(5)) << 4) | ((tmp[t + 2] as u32 >> 3) as i32 & mask16(4));
        ints[o + 2] =
            ((tmp[t + 2] & mask16(3)) << 6) | ((tmp[t + 3] as u32 >> 1) as i32 & mask16(6));
        ints[o + 3] = ((tmp[t + 3] & mask16(1)) << 8)
            | (tmp[t + 4] << 1)
            | ((tmp[t + 5] as u32 >> 6) as i32 & mask16(1));
        ints[o + 4] =
            ((tmp[t + 5] & mask16(6)) << 3) | ((tmp[t + 6] as u32 >> 4) as i32 & mask16(3));
        ints[o + 5] =
            ((tmp[t + 6] & mask16(4)) << 5) | ((tmp[t + 7] as u32 >> 2) as i32 & mask16(5));
        ints[o + 6] = ((tmp[t + 7] & mask16(2)) << 7) | tmp[t + 8];
    }
}

fn decode10(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(80) {
        *value = read_int(input, pos);
    }
    for i in 0..80 {
        ints[i] = ((tmp[i] as u32 >> 6) as i32) & mask16(10);
    }
    for value in tmp.iter_mut().take(80) {
        *value &= mask16(6);
    }
    for iter in 0..16usize {
        let t = iter * 5;
        let o = 80 + iter * 3;
        ints[o] = (tmp[t] << 4) | ((tmp[t + 1] as u32 >> 2) as i32 & mask16(4));
        ints[o + 1] = ((tmp[t + 1] & mask16(2)) << 8)
            | (tmp[t + 2] << 2)
            | ((tmp[t + 3] as u32 >> 4) as i32 & mask16(2));
        ints[o + 2] = ((tmp[t + 3] & mask16(4)) << 6) | tmp[t + 4];
    }
}

fn decode11(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(88) {
        *value = read_int(input, pos);
    }
    for i in 0..88 {
        ints[i] = ((tmp[i] as u32 >> 5) as i32) & mask16(11);
    }
    for value in tmp.iter_mut().take(88) {
        *value &= mask16(5);
    }
    for iter in 0..8usize {
        let t = iter * 11;
        let o = 88 + iter * 5;
        ints[o] = (tmp[t] << 6) | (tmp[t + 1] << 1) | ((tmp[t + 2] as u32 >> 4) as i32 & mask16(1));
        ints[o + 1] = ((tmp[t + 2] & mask16(4)) << 7)
            | (tmp[t + 3] << 2)
            | ((tmp[t + 4] as u32 >> 3) as i32 & mask16(2));
        ints[o + 2] = ((tmp[t + 4] & mask16(3)) << 8)
            | (tmp[t + 5] << 3)
            | ((tmp[t + 6] as u32 >> 2) as i32 & mask16(3));
        ints[o + 3] = ((tmp[t + 6] & mask16(2)) << 9)
            | (tmp[t + 7] << 4)
            | ((tmp[t + 8] as u32 >> 1) as i32 & mask16(4));
        ints[o + 4] = ((tmp[t + 8] & mask16(1)) << 10) | (tmp[t + 9] << 5) | tmp[t + 10];
    }
}

fn decode12(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(96) {
        *value = read_int(input, pos);
    }
    for i in 0..96 {
        ints[i] = ((tmp[i] as u32 >> 4) as i32) & mask16(12);
    }
    for value in tmp.iter_mut().take(96) {
        *value &= mask16(4);
    }
    for iter in 0..32usize {
        let t = iter * 3;
        ints[96 + iter] = (tmp[t] << 8) | (tmp[t + 1] << 4) | tmp[t + 2];
    }
}

fn decode13(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(104) {
        *value = read_int(input, pos);
    }
    for i in 0..104 {
        ints[i] = ((tmp[i] as u32 >> 3) as i32) & mask16(13);
    }
    for value in tmp.iter_mut().take(104) {
        *value &= mask16(3);
    }
    for iter in 0..8usize {
        let t = iter * 13;
        let o = 104 + iter * 3;
        ints[o] = (tmp[t] << 10)
            | (tmp[t + 1] << 7)
            | (tmp[t + 2] << 4)
            | (tmp[t + 3] << 1)
            | ((tmp[t + 4] as u32 >> 2) as i32 & mask16(1));
        ints[o + 1] = ((tmp[t + 4] & mask16(2)) << 11)
            | (tmp[t + 5] << 8)
            | (tmp[t + 6] << 5)
            | (tmp[t + 7] << 2)
            | ((tmp[t + 8] as u32 >> 1) as i32 & mask16(2));
        ints[o + 2] = ((tmp[t + 8] & mask16(1)) << 12)
            | (tmp[t + 9] << 9)
            | (tmp[t + 10] << 6)
            | (tmp[t + 11] << 3)
            | tmp[t + 12];
    }
}

fn decode14(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(112) {
        *value = read_int(input, pos);
    }
    for i in 0..112 {
        ints[i] = ((tmp[i] as u32 >> 2) as i32) & mask16(14);
    }
    for value in tmp.iter_mut().take(112) {
        *value &= mask16(2);
    }
    for iter in 0..16usize {
        let t = iter * 7;
        let mut l = tmp[t] << 12;
        l |= tmp[t + 1] << 10;
        l |= tmp[t + 2] << 8;
        l |= tmp[t + 3] << 6;
        l |= tmp[t + 4] << 4;
        l |= tmp[t + 5] << 2;
        l |= tmp[t + 6];
        ints[112 + iter] = l;
    }
}

fn decode15(
    input: &[u8],
    pos: &mut usize,
    ints: &mut [i32; FOR_BLOCK_SIZE],
    tmp: &mut [i32; FOR_BLOCK_SIZE],
) {
    for value in tmp.iter_mut().take(120) {
        *value = read_int(input, pos);
    }
    for i in 0..120 {
        ints[i] = ((tmp[i] as u32 >> 1) as i32) & mask16(15);
    }
    for value in tmp.iter_mut().take(120) {
        *value &= mask16(1);
    }
    for iter in 0..8usize {
        let t = iter * 15;
        let mut l = tmp[t] << 14;
        l |= tmp[t + 1] << 13;
        l |= tmp[t + 2] << 12;
        l |= tmp[t + 3] << 11;
        l |= tmp[t + 4] << 10;
        l |= tmp[t + 5] << 9;
        l |= tmp[t + 6] << 8;
        l |= tmp[t + 7] << 7;
        l |= tmp[t + 8] << 6;
        l |= tmp[t + 9] << 5;
        l |= tmp[t + 10] << 4;
        l |= tmp[t + 11] << 3;
        l |= tmp[t + 12] << 2;
        l |= tmp[t + 13] << 1;
        l |= tmp[t + 14];
        ints[120 + iter] = l;
    }
}

fn collapse8(arr: &mut [i32; FOR_BLOCK_SIZE]) {
    for i in 0..64 {
        let l = arr[i];
        arr[i] = (l << 24) | (arr[64 + i] << 16) | (arr[128 + i] << 8) | arr[192 + i];
    }
}

fn expand8(arr: &mut [i32; FOR_BLOCK_SIZE]) {
    for i in 0..64 {
        let l = arr[i];
        arr[i] = (l as u32 >> 24) as i32 & 0xFF;
        arr[64 + i] = (l as u32 >> 16) as i32 & 0xFF;
        arr[128 + i] = (l as u32 >> 8) as i32 & 0xFF;
        arr[192 + i] = l & 0xFF;
    }
}

fn collapse16(arr: &mut [i32; FOR_BLOCK_SIZE]) {
    for i in 0..128 {
        arr[i] = (arr[i] << 16) | arr[128 + i];
    }
}

fn expand16(arr: &mut [i32; FOR_BLOCK_SIZE]) {
    for i in 0..128 {
        let l = arr[i];
        arr[i] = (l as u32 >> 16) as i32 & 0xFFFF;
        arr[128 + i] = l & 0xFFFF;
    }
}

fn bits_required(value: i32) -> u32 {
    32 - (value as u32).leading_zeros()
}

/// Encodes blocks of 256 small integers with a patched frame-of-reference scheme.
///
/// Matches `org.apache.lucene.codecs.lucene104.PForUtil`.
pub struct PForUtil {
    for_util: ForUtil,
}

impl Default for PForUtil {
    fn default() -> Self {
        Self::new()
    }
}

impl PForUtil {
    /// Creates an encoder wrapping a fresh [`ForUtil`].
    pub fn new() -> Self {
        PForUtil {
            for_util: ForUtil::new(),
        }
    }

    /// Encodes 256 integers, appending the bytes.
    ///
    /// `ints` is modified in place (exceptions are masked out), matching Lucene.
    pub fn encode(&mut self, ints: &mut [i32; FOR_BLOCK_SIZE], out: &mut Vec<u8>) {
        let mut histogram = [0usize; 32];
        let mut max_bits_required = 0u32;
        for &v in ints.iter() {
            let bits = bits_required(v);
            histogram[bits as usize] += 1;
            max_bits_required = max_bits_required.max(bits);
        }

        let min_bits = max_bits_required.saturating_sub(8);
        let mut cumulative_exceptions = 0usize;
        let mut patched_bits_required = max_bits_required;
        let mut num_exceptions = 0usize;

        let mut b = max_bits_required as i32;
        while b >= min_bits as i32 {
            if cumulative_exceptions > MAX_EXCEPTIONS {
                break;
            }
            patched_bits_required = b as u32;
            num_exceptions = cumulative_exceptions;
            cumulative_exceptions += histogram[b as usize];
            b -= 1;
        }

        let max_unpatched_value = mask32(patched_bits_required);
        let mut exceptions = vec![0u8; num_exceptions * 2];
        if num_exceptions > 0 {
            let mut exception_count = 0usize;
            for (i, value) in ints.iter_mut().enumerate() {
                if *value > max_unpatched_value {
                    exceptions[exception_count * 2] = i as u8;
                    exceptions[exception_count * 2 + 1] =
                        (*value as u32 >> patched_bits_required) as u8;
                    *value &= max_unpatched_value;
                    exception_count += 1;
                }
            }
        }

        if all_equal(ints) && max_bits_required <= 8 {
            for i in 0..num_exceptions {
                exceptions[2 * i + 1] =
                    (exceptions[2 * i + 1] as u32).wrapping_shl(patched_bits_required) as u8;
            }
            out.push((num_exceptions << 5) as u8);
            write_vint(out, ints[0] as u32);
        } else {
            let token = ((num_exceptions << 5) as u32 | patched_bits_required) as u8;
            out.push(token);
            self.for_util.encode(ints, patched_bits_required, out);
        }
        out.extend_from_slice(&exceptions);
    }
}

fn all_equal(ints: &[i32; FOR_BLOCK_SIZE]) -> bool {
    ints[1..].iter().all(|&v| v == ints[0])
}

impl PForUtil {
    /// Decodes 256 integers, advancing `pos`.
    ///
    /// Matches `PForUtil.decode`.
    pub fn decode(&mut self, input: &[u8], pos: &mut usize, ints: &mut [i32; FOR_BLOCK_SIZE]) {
        let token = input[*pos] as u32;
        *pos += 1;
        let bits_per_value = token & 0x1f;
        if bits_per_value == 0 {
            let fill = read_vint(input, pos);
            ints.fill(fill);
        } else {
            self.for_util.decode(bits_per_value, input, pos, ints);
        }
        let num_exceptions = token >> 5;
        for _ in 0..num_exceptions {
            let index = input[*pos] as usize;
            *pos += 1;
            let high = input[*pos] as i32;
            *pos += 1;
            ints[index] |= high << bits_per_value;
        }
    }

    /// Skips 256 integers, advancing `pos`.
    ///
    /// Matches `PForUtil.skip`.
    pub fn skip(input: &[u8], pos: &mut usize) {
        let token = input[*pos] as u32;
        *pos += 1;
        let bits_per_value = token & 0x1f;
        let num_exceptions = (token >> 5) as usize;
        if bits_per_value == 0 {
            let _ = read_vlong(input, pos);
            *pos += num_exceptions << 1;
        } else {
            *pos += num_bytes(bits_per_value) + (num_exceptions << 1);
        }
    }
}

fn read_vint(input: &[u8], pos: &mut usize) -> i32 {
    let mut value = 0i32;
    let mut shift = 0u32;
    loop {
        let byte = input[*pos];
        *pos += 1;
        value |= ((byte & 0x7F) as i32) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

fn read_vlong(input: &[u8], pos: &mut usize) -> i64 {
    let mut value = 0i64;
    let mut shift = 0u32;
    loop {
        let byte = input[*pos];
        *pos += 1;
        value |= ((byte & 0x7F) as i64) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

fn write_vint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(bits: u32, seed: u32) -> [i32; FOR_BLOCK_SIZE] {
        let mut state = seed;
        let mut ints = [0i32; FOR_BLOCK_SIZE];
        for value in ints.iter_mut() {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            *value = (state >> (32 - bits)) as i32;
        }
        ints
    }

    #[test]
    fn for_util_round_trips_every_width() {
        for bits in 1..=31u32 {
            let original = fill(bits, 0x1234_5678 + bits);
            let mut ints = original;
            let mut encoded = Vec::new();
            ForUtil::new().encode(&mut ints, bits, &mut encoded);
            assert_eq!(encoded.len(), num_bytes(bits), "width {bits}");
            let mut decoded = [0i32; FOR_BLOCK_SIZE];
            let mut pos = 0usize;
            ForUtil::new().decode(bits, &encoded, &mut pos, &mut decoded);
            assert_eq!(pos, encoded.len(), "width {bits} consumed");
            assert_eq!(decoded, original, "width {bits}");
        }
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn encode_matches_lucene_vectors() {
        // Captured from Lucene 10.6.0's `ForUtil`/`PForUtil` over the same
        // deterministic inputs (`ForOracle`).
        let for_vectors: [(u32, &str); 3] = [
            (
                1,
                "e5123a1f29e09cfb5f59c8ec791bfd011444a11a1471e283a63b4e4ef3b793cc",
            ),
            (
                3,
                "5ac0da651647011801ac462e3de0347a8b5f0793ddb35932098da533dcf2d5aa9780bd2fd9d6b9a286826a70d562d164bc93f92b87c38501abfbad6e603e17df0cf277c5eb439ee237b17775c7a50ee72da1998f01f7a324963db28df29c9828",
            ),
            (
                17,
                "dbdff276d789ee576be5b5c909a874ec3c2e54d93f6db4986f0bef3d0990e985444b1e4cceead37b168a1ad7be38a20b0307b9de2c894f62e3f2b39370ff4c5bb59116e64a70a3246bfcceac531ffa67aa31a532137725081b9e30e4d50a212991ff84cbe11fadf8449fa2c991a8e29779bcfae22f44772a48c582cb32058e7e6fe325f8bd124688f3699c26e084641ee8a3f059c80dcb913be13809fdad9eef38a9497f8b04468ee765757d6b32adffe11492e847bd6b37e680d6eea842c1b17e65557e3e6e8940d7a41b5f26788de5cd9b3ca1bfcbe65d1d93539e99074ac88a9b415f8d2c6fb0e8cf301abb2ffad3488f2382658b8eb9f18b9b1841c1efc02ad31a6b07385c3b1cfd8971095c8d6d6b5bcdef675af9a8d7080e1ca46a4d00f1e681ac10bf380b40aab0221b1a03c8e307947f9657817d435bffd2a786619eecf92a22219bf0a6ddcf633c2b42bdd0defa27129cc6c3d3067a3652a74110d3a6945e4151def4924b7c1345626b4041512d093e0eda23fc72676ee742c9a0f297317ac8a872b801ae8d65310804b623f6f9100a09e5467325b4d7373f463dfa52fe6de1189f3394fc52b52aeb286be7d282e7f7273d976a0fdb952e2f2475acf63e3e94d6b4622aa9068e25904d51055ceb8d5e4187c360373840bb972cbc3de67d8489694ac6c32cc132480a177d345eb0d4147f313dca0fa462608c3be99029daeb1c9343e26f220f192154e2a72e480be36be64ebbc93a6dfd912dfbb603",
            ),
        ];
        for (bits, expected) in for_vectors {
            let mut ints = fill(bits, 0x1234_5678 + bits);
            let mut encoded = Vec::new();
            ForUtil::new().encode(&mut ints, bits, &mut encoded);
            assert_eq!(encoded, decode_hex(expected), "for {bits}");
        }

        let mut seq = [0i32; FOR_BLOCK_SIZE];
        for (i, v) in seq.iter_mut().enumerate() {
            *v = (i as i32) & 0x3f;
        }
        let mut encoded = Vec::new();
        PForUtil::new().encode(&mut seq, &mut encoded);
        assert_eq!(
            encoded,
            decode_hex(
                "060303030304040404080808080f0f0f0f10101010151515151b1b1b1b1c1c1c1c2222222227272727282828282f2f2f2f3333333335353535383838383f3f3f3f41414141454545454b4b4b4b4d4d4d4d5252525257575757595959595f5f5f5f6363636366666666686868686f6f6f6f72727272757575757b7b7b7b7e7e7e7e82828282878787878a8a8a8a8f8f8f8f9393939397979797989898989f9f9f9fa3a3a3a3a5a5a5a5ababababafafafafb2b2b2b2b7b7b7b7bbbbbbbbbfbfbfbf"
            ),
            "pfor seq6"
        );

        let mut all300 = [0i32; FOR_BLOCK_SIZE];
        all300.fill(300);
        let mut encoded = Vec::new();
        PForUtil::new().encode(&mut all300, &mut encoded);
        assert_eq!(
            encoded,
            decode_hex(
                "094b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c964b964b96129612966496649659965996169616962596259649964996329632962c962c96"
            ),
            "pfor all300"
        );
    }

    #[test]
    fn pfor_util_round_trips() {
        let cases: Vec<[i32; FOR_BLOCK_SIZE]> = {
            let mut all0 = [0i32; FOR_BLOCK_SIZE];
            all0.fill(0);
            let mut all5 = [0i32; FOR_BLOCK_SIZE];
            all5.fill(5);
            let mut all300 = [0i32; FOR_BLOCK_SIZE];
            all300.fill(300);
            let mut seq = [0i32; FOR_BLOCK_SIZE];
            for (i, v) in seq.iter_mut().enumerate() {
                *v = (i as i32) & 0x3f;
            }
            let mut sparse = [0i32; FOR_BLOCK_SIZE];
            for (i, v) in sparse.iter_mut().enumerate() {
                *v = (i as i32) % 10;
            }
            sparse[0] = 100000;
            sparse[255] = 200000;
            let mut patched = fill(12, 0x777777);
            for i in 0..5 {
                patched[i * 50] = 1 << 19;
            }
            let mut wide = fill(20, 0xABCDEF);
            wide[7] = (1 << 30) - 1;
            vec![all0, all5, all300, seq, sparse, patched, wide]
        };
        for original in cases {
            let mut ints = original;
            let mut encoded = Vec::new();
            PForUtil::new().encode(&mut ints, &mut encoded);
            let mut decoded = [0i32; FOR_BLOCK_SIZE];
            let mut pos = 0usize;
            PForUtil::new().decode(&encoded, &mut pos, &mut decoded);
            assert_eq!(pos, encoded.len(), "consumed");
            assert_eq!(decoded, original, "round trip");
            let mut skipped = 0usize;
            PForUtil::skip(&encoded, &mut skipped);
            assert_eq!(skipped, encoded.len(), "skip");
        }
    }
}
