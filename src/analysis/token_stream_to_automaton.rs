//! A token stream as an automaton, Lucene's
//! `org.apache.lucene.analysis.TokenStreamToAutomaton`.
//!
//! The automaton's labels are the bytes of each token's term; a
//! [`POS_SEP`] between tokens marks where one ends and the next begins, and a
//! [`HOLE`] fills a position the token stream skipped — the gap a `StopFilter`
//! leaves behind, say. A multi-token graph (a shingle spanning two positions,
//! or synonyms stacked at one) comes out as several paths through one
//! automaton, which is what lets a suggester match every analysed form of a
//! surface form with a single structure.
//!
//! Lucene pulls the graph out of a streaming `TokenStream`; ruscene's analyzer
//! hands back the finished `Vec<Token>`, so the positions are already absolute
//! and only the increments have to be reconstructed.

use crate::analysis::tokenizer::Token;
use crate::util::automaton::Automaton;
use crate::util::rolling_buffer::{Resettable, RollingBuffer};

/// The label inserted between two adjacent tokens, Lucene's `POS_SEP`.
pub const POS_SEP: i32 = 0x001f;

/// The label representing a hole in the token positions, Lucene's `HOLE`.
pub const HOLE: i32 = 0x001e;

/// Where a position's incoming and outgoing states are recorded, Lucene's
/// `TokenStreamToAutomaton.Position`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Position {
    /// The state any token ending at this position arrives at.
    arriving: Option<i32>,
    /// The state any token starting at this position leaves from.
    leaving: Option<i32>,
}

impl Resettable for Position {
    fn reset(&mut self) {
        *self = Position::default();
    }
}

/// Builds an [`Automaton`] from a token stream, Lucene's
/// `TokenStreamToAutomaton`.
///
/// The three options mirror Lucene's setters:
///
/// * `preserve_position_increments` (on by default) keeps holes for skipped
///   positions; turn it off to close the gaps, as Lucene's `enablePositionIncrements=false`
///   does.
/// * `final_offset_gap_as_hole` (off by default) adds a trailing hole when the
///   source text continued past the last token.
/// * `unicode_arcs` (off by default) labels the automaton with Unicode code
///   points instead of UTF-8 bytes.
#[derive(Clone, Copy, Debug)]
pub struct TokenStreamToAutomaton {
    preserve_position_increments: bool,
    final_offset_gap_as_hole: bool,
    unicode_arcs: bool,
}

impl Default for TokenStreamToAutomaton {
    fn default() -> Self {
        TokenStreamToAutomaton::new()
    }
}

impl TokenStreamToAutomaton {
    /// Creates a builder with Lucene's defaults: position increments preserved,
    /// byte arcs, no final-offset hole.
    pub const fn new() -> Self {
        TokenStreamToAutomaton {
            preserve_position_increments: true,
            final_offset_gap_as_hole: false,
            unicode_arcs: false,
        }
    }

    /// Turns hole generation for skipped positions on or off, Lucene's
    /// `setPreservePositionIncrements`.
    pub const fn set_preserve_position_increments(&mut self, enable: bool) {
        self.preserve_position_increments = enable;
    }

    /// Whether holes are generated for skipped positions.
    pub const fn preserve_position_increments(&self) -> bool {
        self.preserve_position_increments
    }

    /// Makes a final offset gap add a trailing hole, Lucene's
    /// `setFinalOffsetGapAsHole`.
    pub const fn set_final_offset_gap_as_hole(&mut self, enabled: bool) {
        self.final_offset_gap_as_hole = enabled;
    }

    /// Whether a final offset gap adds a trailing hole.
    pub const fn final_offset_gap_as_hole(&self) -> bool {
        self.final_offset_gap_as_hole
    }

    /// Labels the automaton with Unicode code points instead of UTF-8 bytes,
    /// Lucene's `setUnicodeArcs`.
    pub const fn set_unicode_arcs(&mut self, enabled: bool) {
        self.unicode_arcs = enabled;
    }

    /// Whether labels are code points rather than bytes.
    pub const fn unicode_arcs(&self) -> bool {
        self.unicode_arcs
    }

    /// Converts `tokens` into their automaton.
    ///
    /// The final-offset hole option has nothing to measure against without the
    /// source text, so this behaves as if the stream ended exactly at the last
    /// token; use
    /// [`to_automaton_with_final_offset`](Self::to_automaton_with_final_offset)
    /// when the caller knows where the text ended.
    pub fn to_automaton(&self, tokens: &[Token]) -> Automaton {
        self.build(tokens, None, 0)
    }

    /// Converts `tokens`, telling the builder the source text ended at
    /// `final_offset`.
    ///
    /// Only [`final_offset_gap_as_hole`](Self::final_offset_gap_as_hole) reads
    /// it: text continuing past the last token's end offset becomes a trailing
    /// hole, unless the stream ended on positions it skipped.
    pub fn to_automaton_with_final_offset(
        &self,
        tokens: &[Token],
        final_offset: usize,
    ) -> Automaton {
        self.build(tokens, Some(final_offset), 0)
    }

    /// Converts `tokens`, telling the builder both where the source text ended
    /// and how many positions the stream skipped after its last token.
    ///
    /// `end_position_increment` is Lucene's `PositionIncrementAttribute` at
    /// `end()` time: zero for a stream that ended on a token, and the skipped
    /// position count for a stream whose tail a filter dropped. Lucene prefers
    /// the skipped positions over the offset gap — a dropped tail already
    /// stands for the text past the last token, so it must not also become a
    /// trailing hole.
    pub fn to_automaton_with_end(
        &self,
        tokens: &[Token],
        final_offset: usize,
        end_position_increment: i32,
    ) -> Automaton {
        self.build(tokens, Some(final_offset), end_position_increment)
    }

    fn build(
        &self,
        tokens: &[Token],
        final_offset: Option<usize>,
        end_position_increment: i32,
    ) -> Automaton {
        let mut builder = Automaton::new();
        let mut positions: RollingBuffer<Position> = RollingBuffer::new();

        let mut pos: isize = -1;
        let mut freed_pos: isize = 0;
        let mut max_offset = 0usize;
        let mut previous_position: Option<i32> = None;
        let mut position = Position::default();

        for token in tokens {
            // ruscene's tokens carry absolute positions, so the increment
            // Lucene reads off the stream is reconstructed here.
            let increment = match previous_position {
                None => token.position as isize + 1,
                Some(previous) => token.position as isize - previous as isize,
            };
            previous_position = Some(token.position);
            assert!(increment >= 0, "tokens must be ordered by position");
            let pos_inc = if self.preserve_position_increments || increment <= 1 {
                increment
            } else {
                1
            };

            if pos_inc > 0 {
                pos += pos_inc;
                position = position_at(&mut positions, pos);
                debug_assert!(position.leaving.is_none());
                let needs_holes = match position.arriving {
                    None => {
                        if pos == 0 {
                            // The start state is the leaving state of position 0.
                            position.leaving = Some(0);
                            false
                        } else {
                            // Nothing ever arrived here: a hole the stream
                            // skipped over.
                            position.leaving = Some(builder.create_state());
                            true
                        }
                    }
                    Some(arriving) => {
                        position.leaving = Some(builder.create_state());
                        let leaving = position.leaving.unwrap();
                        builder.add_transition(arriving, leaving, POS_SEP, POS_SEP);
                        // A token spanned over a hole; fill it underneath.
                        pos_inc > 1
                    }
                };
                set_position(&mut positions, pos, position);
                if needs_holes {
                    add_holes(&mut builder, &mut positions, pos);
                    // The hole walk fills in this position's arriving state.
                    position = position_at(&mut positions, pos);
                }

                // Positions whose both ends are known can no longer be needed.
                while freed_pos <= pos {
                    let free = position_at(&mut positions, freed_pos);
                    if free.arriving.is_none() || free.leaving.is_none() {
                        break;
                    }
                    positions.free_before(freed_pos.max(0) as usize);
                    freed_pos += 1;
                }
            }

            let end_pos = pos + token.position_length as isize;
            let mut end_position = position_at(&mut positions, end_pos);
            if end_position.arriving.is_none() {
                end_position.arriving = Some(builder.create_state());
                set_position(&mut positions, end_pos, end_position);
            }

            let labels: Vec<i32> = if self.unicode_arcs {
                token.term.chars().map(|c| c as i32).collect()
            } else {
                token.term.bytes().map(i32::from).collect()
            };
            let term_len = labels.len();
            let mut state = position.leaving.unwrap();
            for (index, label) in labels.iter().enumerate() {
                let next_state = if index == term_len - 1 {
                    end_position.arriving.unwrap()
                } else {
                    builder.create_state()
                };
                builder.add_transition(state, next_state, *label, *label);
                state = next_state;
            }

            max_offset = max_offset.max(token.end_offset);
        }

        // Lucene's `endPosInc`: normally zero, but a stream whose tail a filter
        // dropped ends with the positions it skipped. A skipped tail wins over
        // the offset gap — the removed tokens already stand for that text — and
        // is dropped entirely when the increments are not preserved.
        let trailing_holes = if end_position_increment > 0 {
            if self.preserve_position_increments {
                end_position_increment as usize
            } else {
                0
            }
        } else {
            usize::from(
                self.final_offset_gap_as_hole && final_offset.is_some_and(|end| end > max_offset),
            )
        };

        let end_state = if trailing_holes > 0 {
            let end_state = builder.create_state();
            let mut last_state = end_state;
            for remaining in (1..=trailing_holes).rev() {
                let hole_target = builder.create_state();
                builder.add_transition(last_state, hole_target, HOLE, HOLE);
                if remaining == 1 {
                    builder.set_accept(hole_target, true);
                    break;
                }
                let separator_target = builder.create_state();
                builder.add_transition(hole_target, separator_target, POS_SEP, POS_SEP);
                last_state = separator_target;
            }
            Some(end_state)
        } else {
            None
        };

        // Everything that arrived at a position is either an end state or a
        // stepping stone towards the trailing holes.
        pos += 1;
        while let Some(max_pos) = positions.max_pos()
            && pos <= max_pos as isize
        {
            let position = position_at(&mut positions, pos);
            if let Some(arriving) = position.arriving {
                match end_state {
                    Some(end_state) => {
                        builder.add_transition(arriving, end_state, POS_SEP, POS_SEP)
                    }
                    None => builder.set_accept(arriving, true),
                }
            }
            pos += 1;
        }

        for state in 0..builder.num_states() as i32 {
            builder.finish_state(state);
        }
        builder
    }
}

/// Reads a position by value, since the buffer can only hand out one borrow at
/// a time and the hole walk needs two positions at once.
fn position_at(positions: &mut RollingBuffer<Position>, pos: isize) -> Position {
    assert!(pos >= 0, "position {pos} does not exist");
    *positions.get(pos as usize)
}

/// Writes a position back after it was mutated.
fn set_position(positions: &mut RollingBuffer<Position>, pos: isize, position: Position) {
    *positions.get(pos.max(0) as usize) = position;
}

/// Fills the positions between the last complete one and `pos` with holes,
/// Lucene's `addHoles`.
fn add_holes(builder: &mut Automaton, positions: &mut RollingBuffer<Position>, pos: isize) {
    let mut pos_data = position_at(positions, pos);
    let mut prev_pos_data = position_at(positions, pos - 1);
    let mut pos = pos;

    while pos_data.arriving.is_none() || prev_pos_data.leaving.is_none() {
        if pos_data.arriving.is_none() {
            let arriving = builder.create_state();
            pos_data.arriving = Some(arriving);
            let leaving = pos_data
                .leaving
                .expect("a position reached by a hole walk has a leaving state");
            builder.add_transition(arriving, leaving, POS_SEP, POS_SEP);
        }
        if prev_pos_data.leaving.is_none() {
            let leaving = if pos == 1 {
                // Position 1's predecessor is the start state.
                0
            } else {
                builder.create_state()
            };
            prev_pos_data.leaving = Some(leaving);
            if let Some(arriving) = prev_pos_data.arriving {
                builder.add_transition(arriving, leaving, POS_SEP, POS_SEP);
            }
        }
        builder.add_transition(
            prev_pos_data.leaving.unwrap(),
            pos_data.arriving.unwrap(),
            HOLE,
            HOLE,
        );

        // Both positions changed; store them before moving on to the pair below.
        set_position(positions, pos, pos_data);
        set_position(positions, pos - 1, prev_pos_data);

        pos -= 1;
        if pos <= 0 {
            break;
        }
        pos_data = prev_pos_data;
        prev_pos_data = position_at(positions, pos - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::automaton::RunAutomaton;

    fn token(term: &str, position: i32, position_length: i32) -> Token {
        Token {
            term: term.to_string(),
            position,
            position_length,
            ..Token::default()
        }
    }

    /// A token occupying the byte range ending at `end_offset`.
    fn token_ending_at(
        term: &str,
        position: i32,
        position_length: i32,
        end_offset: usize,
    ) -> Token {
        Token {
            end_offset,
            ..token(term, position, position_length)
        }
    }

    fn accepts(automaton: &Automaton, labels: &[i32]) -> bool {
        RunAutomaton::new(automaton.clone()).run(labels)
    }

    fn bytes(text: &str) -> Vec<i32> {
        text.bytes().map(i32::from).collect()
    }

    #[test]
    fn one_token_becomes_a_linear_chain() {
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("abc", 0, 1)]);
        assert!(accepts(&automaton, &bytes("abc")));
        assert!(!accepts(&automaton, &bytes("ab")));
        assert!(!accepts(&automaton, &bytes("abcd")));
        assert!(!accepts(&automaton, &[]));
    }

    #[test]
    fn no_tokens_accepts_nothing() {
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[]);
        assert!(!accepts(&automaton, &[]));
        assert!(!accepts(&automaton, &bytes("a")));
    }

    #[test]
    fn adjacent_tokens_are_joined_by_pos_sep() {
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("a", 0, 1), token("b", 1, 1)]);
        let mut expected = bytes("a");
        expected.push(POS_SEP);
        expected.extend(bytes("b"));
        assert!(accepts(&automaton, &expected));
        // Without the separator the two tokens are not adjacent in the graph.
        assert!(!accepts(&automaton, &bytes("ab")));
        assert!(!accepts(&automaton, &bytes("a")));
    }

    #[test]
    fn a_skipped_position_becomes_a_hole() {
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("a", 0, 1), token("b", 2, 1)]);
        // 0 -a-> (pos 1) -POS_SEP-> -HOLE-> (pos 2) -POS_SEP-> -b->
        let expected = vec![i32::from(b'a'), POS_SEP, HOLE, POS_SEP, i32::from(b'b')];
        assert!(accepts(&automaton, &expected));
    }

    #[test]
    fn not_preserving_increments_closes_the_gap() {
        let mut builder = TokenStreamToAutomaton::new();
        builder.set_preserve_position_increments(false);
        let automaton = builder.to_automaton(&[token("a", 0, 1), token("b", 2, 1)]);
        let mut expected = bytes("a");
        expected.push(POS_SEP);
        expected.extend(bytes("b"));
        assert!(accepts(&automaton, &expected));
        // No hole was generated.
        assert!(!accepts(
            &automaton,
            &[i32::from(b'a'), POS_SEP, HOLE, POS_SEP, i32::from(b'b')]
        ));
    }

    #[test]
    fn a_token_spanning_positions_reaches_its_end() {
        // A two-position shingle "hi" starting at 0.
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("hi", 0, 2)]);
        assert!(accepts(&automaton, &bytes("hi")));
        assert!(!accepts(&automaton, &bytes("h")));
    }

    #[test]
    fn two_tokens_at_one_position_stack_alternatives() {
        // Synonyms: "a" and "b" both at position 0, so the automaton accepts
        // either word.
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("a", 0, 1), token("b", 0, 1)]);
        assert!(accepts(&automaton, &bytes("a")));
        assert!(accepts(&automaton, &bytes("b")));
        assert!(!accepts(&automaton, &bytes("c")));
    }

    #[test]
    fn the_first_token_can_start_after_a_hole() {
        // A stream starting at position 1 leaves position 0 empty, so the path
        // begins with a hole, then the separator that introduces the token's
        // own position.
        let builder = TokenStreamToAutomaton::new();
        let automaton = builder.to_automaton(&[token("a", 1, 1)]);
        assert!(accepts(&automaton, &[HOLE, POS_SEP, i32::from(b'a')]));
        // The hole is not optional: without it the word is not accepted.
        assert!(!accepts(&automaton, &bytes("a")));
    }

    #[test]
    fn a_skipped_tail_replaces_the_final_offset_gap() {
        let mut builder = TokenStreamToAutomaton::new();
        builder.set_final_offset_gap_as_hole(true);
        // "a" occupying bytes 0..1, with the stream having skipped one
        // position after it: the text past the token is a dropped stop word.
        let tokens = vec![token_ending_at("a", 0, 1, 1)];

        // The offset gap on its own forces one hole...
        let automaton = builder.to_automaton_with_final_offset(&tokens, 3);
        assert!(accepts(&automaton, &[i32::from(b'a'), POS_SEP, HOLE]));

        // ...but a skipped tail is what drives the trailing positions now, and
        // with the increments dropped there is no trailing hole at all.
        let mut closing = TokenStreamToAutomaton::new();
        closing.set_final_offset_gap_as_hole(true);
        closing.set_preserve_position_increments(false);
        let automaton = closing.to_automaton_with_end(&tokens, 3, 1);
        assert!(accepts(&automaton, &[i32::from(b'a')]));
        assert!(!accepts(&automaton, &[i32::from(b'a'), POS_SEP, HOLE]));

        // A preserved skipped tail of two positions keeps both of them, which
        // the offset gap alone could never produce.
        let automaton = builder.to_automaton_with_end(&tokens, 3, 2);
        assert!(accepts(
            &automaton,
            &[i32::from(b'a'), POS_SEP, HOLE, POS_SEP, HOLE]
        ));
        assert!(!accepts(&automaton, &[i32::from(b'a'), POS_SEP, HOLE]));
    }

    #[test]
    fn a_final_offset_gap_becomes_a_trailing_hole() {
        let mut builder = TokenStreamToAutomaton::new();
        builder.set_final_offset_gap_as_hole(true);
        assert!(builder.final_offset_gap_as_hole());
        // "a" occupying bytes 2..3 of the text.
        let tokens = vec![token_ending_at("a", 0, 1, 3)];
        let automaton = builder.to_automaton_with_final_offset(&tokens, 4);
        assert!(accepts(&automaton, &[i32::from(b'a'), POS_SEP, HOLE]));
        // Text ending where the token does leaves no gap.
        let automaton = builder.to_automaton_with_final_offset(&tokens, 3);
        assert!(accepts(&automaton, &bytes("a")));
        assert!(!accepts(&automaton, &[i32::from(b'a'), POS_SEP, HOLE]));
    }

    #[test]
    fn unicode_arcs_label_by_code_point() {
        let mut builder = TokenStreamToAutomaton::new();
        builder.set_unicode_arcs(true);
        assert!(builder.unicode_arcs());
        let automaton = builder.to_automaton(&[token("é", 0, 1)]);
        assert!(accepts(&automaton, &['é' as i32]));
        // The UTF-8 byte form is not the label set any more.
        assert!(!accepts(&automaton, &bytes("é")));
    }

    #[test]
    fn defaults_match_lucene() {
        let builder = TokenStreamToAutomaton::new();
        assert!(builder.preserve_position_increments());
        assert!(!builder.final_offset_gap_as_hole());
        assert!(!builder.unicode_arcs());
        assert!(!TokenStreamToAutomaton::default().unicode_arcs());
    }

    #[test]
    fn a_long_stream_beyond_the_buffer_capacity_stays_correct() {
        // 20 tokens at consecutive positions: the rolling positions buffer
        // (eight slots) grows and recycles along the way.
        let builder = TokenStreamToAutomaton::new();
        let tokens: Vec<Token> = (0..20)
            .map(|index| token(&format!("w{index}"), index, 1))
            .collect();
        let automaton = builder.to_automaton(&tokens);
        let mut expected = Vec::new();
        for index in 0..20 {
            if index > 0 {
                expected.push(POS_SEP);
            }
            expected.extend(bytes(&format!("w{index}")));
        }
        assert!(accepts(&automaton, &expected));
    }
}
