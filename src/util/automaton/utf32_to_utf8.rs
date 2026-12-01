//! Conversion of a code point automaton to its UTF-8 byte equivalent, a port of
//! Lucene's `org.apache.lucene.util.automaton.UTF32ToUTF8`.
//!
//! An automaton whose labels are Unicode code points describes a set of
//! strings. [`Utf32ToUtf8::convert`] rewrites it into an automaton over the
//! bytes of those strings' UTF-8 encodings, so it can be intersected with a
//! byte-keyed structure that stores UTF-8 — an FST, for one. The result need
//! not be deterministic; callers determinize it when they need that.

use super::operations::Automaton;

/// Unicode boundaries for UTF-8 bytes 1, 2, 3 and 4.
const START_CODES: [i32; 4] = [0, 128, 2048, 65536];
const END_CODES: [i32; 4] = [127, 2047, 65535, 1_114_111];

/// `MASKS[i]` has its low `i` bits set, the bits UTF-8 leaves free at a byte.
const MASKS: [i32; 8] = [0, 1, 3, 7, 15, 31, 63, 127];

/// One UTF-8 byte of a sequence: its value and how many bits UTF-8 uses.
#[derive(Clone, Copy, Debug, Default)]
struct Utf8Byte {
    value: u8,
    bits: u8,
}

/// A code point as a sequence of one to four UTF-8 bytes.
#[derive(Clone, Copy, Debug, Default)]
struct Utf8Sequence {
    bytes: [Utf8Byte; 4],
    len: usize,
}

impl Utf8Sequence {
    /// The byte value at `index`, as an unsigned label.
    fn byte_at(&self, index: usize) -> i32 {
        i32::from(self.bytes[index].value)
    }

    /// How many bits UTF-8 uses at `index`.
    fn num_bits(&self, index: usize) -> usize {
        usize::from(self.bytes[index].bits)
    }

    /// Encodes `code` into its complete UTF-8 sequence.
    fn set(&mut self, code: i32) {
        if code < 128 {
            // 0xxxxxxx
            self.bytes[0].value = code as u8;
            self.bytes[0].bits = 7;
            self.len = 1;
        } else if code < 2048 {
            // 110yyyxx 10xxxxxx
            self.bytes[0].value = ((6 << 5) | (code >> 6)) as u8;
            self.bytes[0].bits = 5;
            self.set_rest(code, 1);
            self.len = 2;
        } else if code < 65536 {
            // 1110yyyy 10yyyyxx 10xxxxxx
            self.bytes[0].value = ((14 << 4) | (code >> 12)) as u8;
            self.bytes[0].bits = 4;
            self.set_rest(code, 2);
            self.len = 3;
        } else {
            // 11110zzz 10zzyyyy 10yyyyxx 10xxxxxx
            self.bytes[0].value = ((30 << 3) | (code >> 18)) as u8;
            self.bytes[0].bits = 3;
            self.set_rest(code, 3);
            self.len = 4;
        }
    }

    /// Encodes only the leading byte of `code`, leaving the length set.
    fn set_first_byte(&mut self, code: i32) {
        if code < 128 {
            self.bytes[0].value = code as u8;
            self.len = 1;
        } else if code < 2048 {
            self.bytes[0].value = ((6 << 5) | (code >> 6)) as u8;
            self.len = 2;
        } else if code < 65536 {
            self.bytes[0].value = ((14 << 4) | (code >> 12)) as u8;
            self.len = 3;
        } else {
            self.bytes[0].value = ((30 << 3) | (code >> 18)) as u8;
            self.len = 4;
        }
    }

    /// Encodes the trailing `num_bytes` continuation bytes of `code`.
    fn set_rest(&mut self, code: i32, num_bytes: usize) {
        let mut code = code;
        for index in 0..num_bytes {
            self.bytes[num_bytes - index].value = (128 | (code & MASKS[6])) as u8;
            self.bytes[num_bytes - index].bits = 6;
            code >>= 6;
        }
    }
}

/// Converts a code point automaton into the equivalent UTF-8 automaton.
///
/// Holds the scratch sequences and output builder the recursive expansion
/// needs, as Lucene's instance fields do, so converting many automata does not
/// reallocate them.
#[derive(Debug)]
pub struct Utf32ToUtf8 {
    utf8: Automaton,
    start_utf8: Utf8Sequence,
    end_utf8: Utf8Sequence,
    tmp_a: Utf8Sequence,
    tmp_b: Utf8Sequence,
}

impl Default for Utf32ToUtf8 {
    fn default() -> Self {
        Self::new()
    }
}

impl Utf32ToUtf8 {
    /// Creates a converter.
    pub fn new() -> Self {
        Utf32ToUtf8 {
            utf8: Automaton::new(),
            start_utf8: Utf8Sequence::default(),
            end_utf8: Utf8Sequence::default(),
            tmp_a: Utf8Sequence::default(),
            tmp_b: Utf8Sequence::default(),
        }
    }

    /// Converts `utf32` into an equivalent automaton over UTF-8 bytes.
    ///
    /// The result need not be deterministic.
    pub fn convert(&mut self, utf32: &Automaton) -> Automaton {
        let num_states = utf32.num_states();
        self.utf8 = Automaton::new();

        // The output automaton mirrors the input's states, created lazily.
        let mut map: Vec<i32> = vec![-1; num_states];
        let mut pending: Vec<usize> = vec![0];
        map[0] = 0;
        self.utf8.set_accept(0, utf32.is_accept(0));

        while let Some(state) = pending.pop() {
            let utf8_state = map[state];
            let transitions: Vec<(i32, i32, i32)> = utf32
                .transitions(state as i32)
                .iter()
                .map(|transition| (transition.min, transition.max, transition.dest))
                .collect();
            for (min, max, dest) in transitions {
                let mut utf8_dest = map[dest as usize];
                if utf8_dest == -1 {
                    utf8_dest = self.utf8.create_state();
                    self.utf8.set_accept(utf8_dest, utf32.is_accept(dest));
                    map[dest as usize] = utf8_dest;
                    pending.push(dest as usize);
                }
                self.convert_one_edge(utf8_state, utf8_dest, min, max);
            }
        }

        for state in 0..self.utf8.num_states() as i32 {
            self.utf8.finish_state(state);
        }
        self.utf8.clone()
    }

    /// Builds the UTF-8 edges standing in for one code point range.
    fn convert_one_edge(
        &mut self,
        start: i32,
        end: i32,
        start_code_point: i32,
        end_code_point: i32,
    ) {
        self.start_utf8.set(start_code_point);
        self.end_utf8.set(end_code_point);
        self.build(start, end, self.start_utf8, self.end_utf8, 0);
    }

    /// Recursively expands a code point range at byte position `upto`.
    fn build(
        &mut self,
        start: i32,
        end: i32,
        start_utf8: Utf8Sequence,
        end_utf8: Utf8Sequence,
        upto: usize,
    ) {
        if start_utf8.byte_at(upto) == end_utf8.byte_at(upto) {
            // Degenerate case: the leading byte is the same on both sides.
            if upto == start_utf8.len - 1 && upto == end_utf8.len - 1 {
                // Both sequences are exhausted: a single byte edge.
                let byte = start_utf8.byte_at(upto);
                self.utf8.add_transition(start, end, byte, byte);
                return;
            }
            let node = self.utf8.create_state();
            let byte = start_utf8.byte_at(upto);
            self.utf8.add_transition(start, node, byte, byte);
            self.build(node, end, start_utf8, end_utf8, upto + 1);
        } else if start_utf8.len == end_utf8.len {
            if upto == start_utf8.len - 1 {
                self.utf8.add_transition(
                    start,
                    end,
                    start_utf8.byte_at(upto),
                    end_utf8.byte_at(upto),
                );
            } else {
                self.start_edge(start, end, start_utf8, upto, false);
                if end_utf8.byte_at(upto) - start_utf8.byte_at(upto) > 1 {
                    // There is a middle.
                    self.all(
                        start,
                        end,
                        start_utf8.byte_at(upto) + 1,
                        end_utf8.byte_at(upto) - 1,
                        start_utf8.len - upto - 1,
                    );
                }
                self.end_edge(start, end, end_utf8, upto, false);
            }
        } else {
            self.start_edge(start, end, start_utf8, upto, true);

            // Possibly a middle, spanning several byte lengths.
            let mut byte_count = 1 + start_utf8.len - upto;
            let limit = end_utf8.len - upto;
            while byte_count < limit {
                self.tmp_a.set_first_byte(START_CODES[byte_count - 1]);
                self.tmp_b.set_first_byte(END_CODES[byte_count - 1]);
                self.all(
                    start,
                    end,
                    self.tmp_a.byte_at(0),
                    self.tmp_b.byte_at(0),
                    self.tmp_a.len - 1,
                );
                byte_count += 1;
            }

            self.end_edge(start, end, end_utf8, upto, true);
        }
    }

    /// Emits the edges covering the low end of a range at byte `upto`.
    fn start_edge(
        &mut self,
        start: i32,
        end: i32,
        start_utf8: Utf8Sequence,
        upto: usize,
        do_all: bool,
    ) {
        if upto == start_utf8.len - 1 {
            let byte = start_utf8.byte_at(upto);
            self.utf8
                .add_transition(start, end, byte, byte | MASKS[start_utf8.num_bits(upto)]);
        } else {
            let node = self.utf8.create_state();
            let byte = start_utf8.byte_at(upto);
            self.utf8.add_transition(start, node, byte, byte);
            self.start_edge(node, end, start_utf8, upto + 1, true);
            let end_code = byte | MASKS[start_utf8.num_bits(upto)];
            if do_all && byte != end_code {
                self.all(start, end, byte + 1, end_code, start_utf8.len - upto - 1);
            }
        }
    }

    /// Emits the edges covering the high end of a range at byte `upto`.
    fn end_edge(
        &mut self,
        start: i32,
        end: i32,
        end_utf8: Utf8Sequence,
        upto: usize,
        do_all: bool,
    ) {
        if upto == end_utf8.len - 1 {
            let byte = end_utf8.byte_at(upto);
            self.utf8
                .add_transition(start, end, byte & !MASKS[end_utf8.num_bits(upto)], byte);
        } else {
            // The lowest code point of each byte length has a non-minimal
            // leading byte, so those bytes are special-cased to exclude the
            // invalid encodings they would otherwise admit.
            let start_code = if end_utf8.len == 2 {
                0xC2
            } else if end_utf8.len == 3 && upto == 1 && end_utf8.byte_at(0) == 0xE0 {
                0xA0
            } else if end_utf8.len == 4 && upto == 1 && end_utf8.byte_at(0) == 0xF0 {
                0x90
            } else {
                end_utf8.byte_at(upto) & !MASKS[end_utf8.num_bits(upto)]
            };
            if do_all && end_utf8.byte_at(upto) != start_code {
                self.all(
                    start,
                    end,
                    start_code,
                    end_utf8.byte_at(upto) - 1,
                    end_utf8.len - upto - 1,
                );
            }
            let node = self.utf8.create_state();
            let byte = end_utf8.byte_at(upto);
            self.utf8.add_transition(start, node, byte, byte);
            self.end_edge(node, end, end_utf8, upto + 1, true);
        }
    }

    /// Emits an edge matching any byte in `[start_code, end_code]` followed by
    /// `left` continuation bytes spanning `[128, 191]`.
    fn all(&mut self, start: i32, end: i32, start_code: i32, end_code: i32, left: usize) {
        if left == 0 {
            self.utf8.add_transition(start, end, start_code, end_code);
        } else {
            let mut last = self.utf8.create_state();
            self.utf8.add_transition(start, last, start_code, end_code);
            let mut left = left;
            while left > 1 {
                let node = self.utf8.create_state();
                self.utf8.add_transition(last, node, 128, 191);
                left -= 1;
                last = node;
            }
            self.utf8.add_transition(last, end, 128, 191);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::automaton::RunAutomaton;
    use crate::util::automaton::operations::make_string;

    fn accepts(automaton: &Automaton, labels: &[i32]) -> bool {
        RunAutomaton::new(automaton.clone()).run(labels)
    }

    fn utf8_labels(text: &str) -> Vec<i32> {
        text.bytes().map(i32::from).collect()
    }

    fn code_points(text: &str) -> Vec<i32> {
        text.chars().map(|character| character as i32).collect()
    }

    /// An automaton accepting every single code point in `[start, end]`.
    fn range(start: i32, end: i32) -> Automaton {
        let mut automaton = Automaton::new();
        let accept = automaton.create_state();
        automaton.set_accept(accept, true);
        automaton.add_transition(0, accept, start, end);
        automaton.finish_state(0);
        automaton.finish_state(accept);
        automaton
    }

    fn convert(automaton: &Automaton) -> Automaton {
        Utf32ToUtf8::new().convert(automaton)
    }

    #[test]
    fn a_single_code_point_becomes_its_utf8_bytes() {
        for text in ["a", "é", "€", "中", "😀"] {
            let utf8 = convert(&make_string(&code_points(text)));
            assert!(accepts(&utf8, &utf8_labels(text)), "{text} should convert");
            // The sequence is always exactly the encoded bytes.
            let extra: Vec<i32> = utf8_labels(text)
                .into_iter()
                .chain(std::iter::once(0x61))
                .collect();
            assert!(
                !accepts(&utf8, &extra),
                "{text} should not accept a longer key"
            );
        }
    }

    #[test]
    fn the_ascii_range_stays_single_bytes() {
        let utf8 = convert(&range(0, 127));
        assert!(accepts(&utf8, &[0x00]));
        assert!(accepts(&utf8, &[0x7F]));
        assert!(!accepts(&utf8, &[0x80]));
        assert!(!accepts(&utf8, &[0xC2, 0x80]));
    }

    #[test]
    fn a_range_spanning_byte_lengths_excludes_overlong_encodings() {
        // `a` (U+0061) through `é` (U+00E9).
        let utf8 = convert(&range(0x61, 0xE9));
        assert!(accepts(&utf8, &utf8_labels("a")));
        assert!(accepts(&utf8, &utf8_labels("z")));
        assert!(accepts(&utf8, &utf8_labels("é")));
        assert!(!accepts(&utf8, &utf8_labels("ê")));
        // U+0080 is in range, and only its canonical encoding is admitted.
        assert!(accepts(&utf8, &[0xC2, 0x80]));
        assert!(!accepts(&utf8, &[0xC0, 0x80]));
        assert!(!accepts(&utf8, &[0xC1, 0xBF]));
    }

    #[test]
    fn the_full_range_matches_lucene_at_every_boundary() {
        // Oracle-verified against Lucene's `UTF32ToUTF8`
        // (`tools/utf32/java_oracle.sh`).
        let utf8 = convert(&range(0, 0x10_FFFF));
        assert!(accepts(&utf8, &[0x00]));
        assert!(accepts(&utf8, &[0x7F]));
        assert!(accepts(&utf8, &[0xC2, 0x80]));
        assert!(accepts(&utf8, &[0xDF, 0xBF]));
        assert!(accepts(&utf8, &utf8_labels("😀")));
        assert!(accepts(&utf8, &[0xE0, 0xA0, 0x80]));
        assert!(accepts(&utf8, &[0xEF, 0xBF, 0xBF]));
        assert!(accepts(&utf8, &[0xF4, 0x8F, 0xBF, 0xBF]));
        // Adjacent to the range: lead bytes C0/C1, F5 and above all dead.
        assert!(!accepts(&utf8, &[0xC0, 0x80]));
        assert!(!accepts(&utf8, &[0xC1, 0xBF]));
        assert!(!accepts(&utf8, &[0xF4, 0x90, 0x80, 0x80]));
        assert!(!accepts(&utf8, &[0xF5, 0x80, 0x80, 0x80]));
        // A truncated multi-byte sequence.
        assert!(!accepts(&utf8, &[0xE2, 0x82]));
        // Lucene's own quirk, reproduced faithfully: the inner ranges the
        // conversion emits for spans of several byte lengths admit overlong
        // forms, which never occur in a real analyzer's output.
        assert!(accepts(&utf8, &[0xE0, 0x80, 0x80]));
        assert!(accepts(&utf8, &[0xF0, 0x80, 0x80, 0x80]));
    }

    #[test]
    fn two_code_points_convert_as_one_key() {
        let labels: Vec<i32> = code_points("a€").into_iter().collect();
        let utf8 = convert(&make_string(&labels));
        assert!(accepts(&utf8, &utf8_labels("a€")));
        assert!(!accepts(&utf8, &utf8_labels("a")));
    }
}
