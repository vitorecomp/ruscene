//! The Snowball Greek stemmer, Lucene's
//! `org.tartarus.snowball.ext.GreekStemmer`.
//!
//! Generated from Lucene's `GreekStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::greek_snowball`. The `Among`
//! tables are transcribed verbatim; the rule methods keep the generated
//! control flow.
#![allow(
    clippy::needless_return,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::collapsible_match,
    clippy::single_match,
    clippy::match_same_arms,
    clippy::too_many_lines,
    unused_assignments,
    unused_mut,
    unused_labels
)]

use super::{Among, Program};

const A_0: &[Among] = &[
    Among::new("", -1, 25),
    Among::new("Ά", 0, 1),
    Among::new("Έ", 0, 5),
    Among::new("Ή", 0, 7),
    Among::new("Ί", 0, 9),
    Among::new("Ό", 0, 15),
    Among::new("Ύ", 0, 20),
    Among::new("Ώ", 0, 24),
    Among::new("ΐ", 0, 7),
    Among::new("Α", 0, 1),
    Among::new("Β", 0, 2),
    Among::new("Γ", 0, 3),
    Among::new("Δ", 0, 4),
    Among::new("Ε", 0, 5),
    Among::new("Ζ", 0, 6),
    Among::new("Η", 0, 7),
    Among::new("Θ", 0, 8),
    Among::new("Ι", 0, 9),
    Among::new("Κ", 0, 10),
    Among::new("Λ", 0, 11),
    Among::new("Μ", 0, 12),
    Among::new("Ν", 0, 13),
    Among::new("Ξ", 0, 14),
    Among::new("Ο", 0, 15),
    Among::new("Π", 0, 16),
    Among::new("Ρ", 0, 17),
    Among::new("Σ", 0, 18),
    Among::new("Τ", 0, 19),
    Among::new("Υ", 0, 20),
    Among::new("Φ", 0, 21),
    Among::new("Χ", 0, 22),
    Among::new("Ψ", 0, 23),
    Among::new("Ω", 0, 24),
    Among::new("Ϊ", 0, 9),
    Among::new("Ϋ", 0, 20),
    Among::new("ά", 0, 1),
    Among::new("έ", 0, 5),
    Among::new("ή", 0, 7),
    Among::new("ί", 0, 9),
    Among::new("ΰ", 0, 20),
    Among::new("ς", 0, 18),
    Among::new("ϊ", 0, 7),
    Among::new("ϋ", 0, 20),
    Among::new("ό", 0, 15),
    Among::new("ύ", 0, 20),
    Among::new("ώ", 0, 24),
];

const A_1: &[Among] = &[
    Among::new("σκαγια", -1, 2),
    Among::new("φαγια", -1, 1),
    Among::new("ολογια", -1, 3),
    Among::new("σογια", -1, 4),
    Among::new("τατογια", -1, 5),
    Among::new("κρεατα", -1, 6),
    Among::new("περατα", -1, 7),
    Among::new("τερατα", -1, 8),
    Among::new("γεγονοτα", -1, 11),
    Among::new("καθεστωτα", -1, 10),
    Among::new("φωτα", -1, 9),
    Among::new("περατη", -1, 7),
    Among::new("σκαγιων", -1, 2),
    Among::new("φαγιων", -1, 1),
    Among::new("ολογιων", -1, 3),
    Among::new("σογιων", -1, 4),
    Among::new("τατογιων", -1, 5),
    Among::new("κρεατων", -1, 6),
    Among::new("περατων", -1, 7),
    Among::new("τερατων", -1, 8),
    Among::new("γεγονοτων", -1, 11),
    Among::new("καθεστωτων", -1, 10),
    Among::new("φωτων", -1, 9),
    Among::new("κρεασ", -1, 6),
    Among::new("περασ", -1, 7),
    Among::new("τερασ", -1, 8),
    Among::new("γεγονοσ", -1, 11),
    Among::new("κρεατοσ", -1, 6),
    Among::new("περατοσ", -1, 7),
    Among::new("τερατοσ", -1, 8),
    Among::new("γεγονοτοσ", -1, 11),
    Among::new("καθεστωτοσ", -1, 10),
    Among::new("φωτοσ", -1, 9),
    Among::new("καθεστωσ", -1, 10),
    Among::new("φωσ", -1, 9),
    Among::new("σκαγιου", -1, 2),
    Among::new("φαγιου", -1, 1),
    Among::new("ολογιου", -1, 3),
    Among::new("σογιου", -1, 4),
    Among::new("τατογιου", -1, 5),
];

const A_2: &[Among] = &[
    Among::new("πα", -1, 1),
    Among::new("ξαναπα", 0, 1),
    Among::new("επα", 0, 1),
    Among::new("περιπα", 0, 1),
    Among::new("αναμπα", 0, 1),
    Among::new("εμπα", 0, 1),
    Among::new("β", -1, 2),
    Among::new("δανε", -1, 1),
    Among::new("βαθυρι", -1, 2),
    Among::new("βαρκ", -1, 2),
    Among::new("μαρκ", -1, 2),
    Among::new("λ", -1, 2),
    Among::new("μ", -1, 2),
    Among::new("κορν", -1, 2),
    Among::new("αθρο", -1, 1),
    Among::new("συναθρο", 14, 1),
    Among::new("π", -1, 2),
    Among::new("ιμπ", 16, 2),
    Among::new("ρ", -1, 2),
    Among::new("μαρ", 18, 2),
    Among::new("αμπαρ", 18, 2),
    Among::new("γκρ", 18, 2),
    Among::new("βολβορ", 18, 2),
    Among::new("γλυκορ", 18, 2),
    Among::new("πιπερορ", 18, 2),
    Among::new("πρ", 18, 2),
    Among::new("μπρ", 25, 2),
    Among::new("αρρ", 18, 2),
    Among::new("γλυκυρ", 18, 2),
    Among::new("πολυρ", 18, 2),
    Among::new("λου", -1, 2),
];

const A_3: &[Among] = &[
    Among::new("ιζα", -1, 1),
    Among::new("ιζε", -1, 1),
    Among::new("ιζαμε", -1, 1),
    Among::new("ιζουμε", -1, 1),
    Among::new("ιζανε", -1, 1),
    Among::new("ιζουνε", -1, 1),
    Among::new("ιζατε", -1, 1),
    Among::new("ιζετε", -1, 1),
    Among::new("ιζει", -1, 1),
    Among::new("ιζαν", -1, 1),
    Among::new("ιζουν", -1, 1),
    Among::new("ιζεσ", -1, 1),
    Among::new("ιζεισ", -1, 1),
    Among::new("ιζω", -1, 1),
];

const A_4: &[Among] = &[
    Among::new("βι", -1, 1),
    Among::new("λι", -1, 1),
    Among::new("αλ", -1, 1),
    Among::new("εν", -1, 1),
    Among::new("σ", -1, 1),
    Among::new("χ", -1, 1),
    Among::new("υψ", -1, 1),
    Among::new("ζω", -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ωθηκα", -1, 1),
    Among::new("ωθηκε", -1, 1),
    Among::new("ωθηκαμε", -1, 1),
    Among::new("ωθηκανε", -1, 1),
    Among::new("ωθηκατε", -1, 1),
    Among::new("ωθηκαν", -1, 1),
    Among::new("ωθηκεσ", -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ξαναπα", -1, 1),
    Among::new("επα", -1, 1),
    Among::new("περιπα", -1, 1),
    Among::new("αναμπα", -1, 1),
    Among::new("εμπα", -1, 1),
    Among::new("χαρτοπα", -1, 1),
    Among::new("εξαρχα", -1, 1),
    Among::new("γε", -1, 2),
    Among::new("γκε", -1, 2),
    Among::new("κλε", -1, 1),
    Among::new("εκλε", 9, 1),
    Among::new("απεκλε", 10, 1),
    Among::new("αποκλε", 9, 1),
    Among::new("εσωκλε", 9, 1),
    Among::new("δανε", -1, 1),
    Among::new("πε", -1, 1),
    Among::new("επε", 15, 1),
    Among::new("μετεπε", 16, 1),
    Among::new("εσε", -1, 1),
    Among::new("γκ", -1, 2),
    Among::new("μ", -1, 2),
    Among::new("πουκαμ", 20, 2),
    Among::new("κομ", 20, 2),
    Among::new("αν", -1, 2),
    Among::new("ολο", -1, 2),
    Among::new("αθρο", -1, 1),
    Among::new("συναθρο", 25, 1),
    Among::new("π", -1, 2),
    Among::new("λαρ", -1, 2),
    Among::new("δημοκρατ", -1, 2),
    Among::new("αφ", -1, 2),
    Among::new("γιγαντοαφ", 30, 2),
];

const A_7: &[Among] = &[
    Among::new("ισα", -1, 1),
    Among::new("ισαμε", -1, 1),
    Among::new("ισανε", -1, 1),
    Among::new("ισε", -1, 1),
    Among::new("ισατε", -1, 1),
    Among::new("ισαν", -1, 1),
    Among::new("ισεσ", -1, 1),
];

const A_8: &[Among] = &[
    Among::new("ξαναπα", -1, 1),
    Among::new("επα", -1, 1),
    Among::new("περιπα", -1, 1),
    Among::new("αναμπα", -1, 1),
    Among::new("εμπα", -1, 1),
    Among::new("χαρτοπα", -1, 1),
    Among::new("εξαρχα", -1, 1),
    Among::new("κλε", -1, 1),
    Among::new("εκλε", 7, 1),
    Among::new("απεκλε", 8, 1),
    Among::new("αποκλε", 7, 1),
    Among::new("εσωκλε", 7, 1),
    Among::new("δανε", -1, 1),
    Among::new("πε", -1, 1),
    Among::new("επε", 13, 1),
    Among::new("μετεπε", 14, 1),
    Among::new("εσε", -1, 1),
    Among::new("αθρο", -1, 1),
    Among::new("συναθρο", 17, 1),
];

const A_9: &[Among] = &[
    Among::new("ισουμε", -1, 1),
    Among::new("ισουνε", -1, 1),
    Among::new("ισετε", -1, 1),
    Among::new("ισει", -1, 1),
    Among::new("ισουν", -1, 1),
    Among::new("ισεισ", -1, 1),
    Among::new("ισω", -1, 1),
];

const A_10: &[Among] = &[
    Among::new("ατα", -1, 2),
    Among::new("φα", -1, 2),
    Among::new("ηφα", 1, 2),
    Among::new("μεγ", -1, 2),
    Among::new("λυγ", -1, 2),
    Among::new("ηδ", -1, 2),
    Among::new("κλε", -1, 1),
    Among::new("εσωκλε", 6, 1),
    Among::new("πλε", -1, 1),
    Among::new("δανε", -1, 1),
    Among::new("σε", -1, 1),
    Among::new("ασε", 10, 1),
    Among::new("καθ", -1, 2),
    Among::new("εχθ", -1, 2),
    Among::new("κακ", -1, 2),
    Among::new("μακ", -1, 2),
    Among::new("σκ", -1, 2),
    Among::new("φιλ", -1, 2),
    Among::new("κυλ", -1, 2),
    Among::new("μ", -1, 2),
    Among::new("γεμ", 19, 2),
    Among::new("αχν", -1, 2),
    Among::new("συναθρο", -1, 1),
    Among::new("π", -1, 2),
    Among::new("απ", 23, 2),
    Among::new("εμπ", 23, 2),
    Among::new("ευπ", 23, 2),
    Among::new("αρ", -1, 2),
    Among::new("αορ", -1, 2),
    Among::new("γυρ", -1, 2),
    Among::new("χρ", -1, 2),
    Among::new("χωρ", -1, 2),
    Among::new("κτ", -1, 2),
    Among::new("ακτ", 32, 2),
    Among::new("χτ", -1, 2),
    Among::new("αχτ", 34, 2),
    Among::new("ταχ", -1, 2),
    Among::new("σχ", -1, 2),
    Among::new("ασχ", 37, 2),
    Among::new("υψ", -1, 2),
];

const A_11: &[Among] = &[
    Among::new("ιστα", -1, 1),
    Among::new("ιστε", -1, 1),
    Among::new("ιστη", -1, 1),
    Among::new("ιστοι", -1, 1),
    Among::new("ιστων", -1, 1),
    Among::new("ιστο", -1, 1),
    Among::new("ιστεσ", -1, 1),
    Among::new("ιστησ", -1, 1),
    Among::new("ιστοσ", -1, 1),
    Among::new("ιστουσ", -1, 1),
    Among::new("ιστου", -1, 1),
];

const A_12: &[Among] = &[
    Among::new("εγκλε", -1, 1),
    Among::new("αποκλε", -1, 1),
    Among::new("δανε", -1, 2),
    Among::new("αντιδανε", 2, 2),
    Among::new("σε", -1, 1),
    Among::new("μετασε", 4, 1),
    Among::new("μικροσε", 4, 1),
];

const A_13: &[Among] = &[
    Among::new("ατομικ", -1, 2),
    Among::new("εθνικ", -1, 4),
    Among::new("τοπικ", -1, 7),
    Among::new("εκλεκτικ", -1, 5),
    Among::new("σκεπτικ", -1, 6),
    Among::new("γνωστικ", -1, 3),
    Among::new("αγνωστικ", 5, 1),
    Among::new("αλεξανδριν", -1, 8),
    Among::new("θεατριν", -1, 10),
    Among::new("βυζαντιν", -1, 9),
];

const A_14: &[Among] = &[
    Among::new("ισμοι", -1, 1),
    Among::new("ισμων", -1, 1),
    Among::new("ισμο", -1, 1),
    Among::new("ισμοσ", -1, 1),
    Among::new("ισμουσ", -1, 1),
    Among::new("ισμου", -1, 1),
];

const A_15: &[Among] = &[Among::new("σ", -1, 1), Among::new("χ", -1, 1)];

const A_16: &[Among] = &[
    Among::new("ουδακια", -1, 1),
    Among::new("αρακια", -1, 1),
    Among::new("ουδακι", -1, 1),
    Among::new("αρακι", -1, 1),
];

const A_17: &[Among] = &[
    Among::new("β", -1, 2),
    Among::new("βαμβ", 0, 1),
    Among::new("σλοβ", 0, 1),
    Among::new("τσεχοσλοβ", 2, 1),
    Among::new("καρδ", -1, 2),
    Among::new("ζ", -1, 2),
    Among::new("τζ", 5, 1),
    Among::new("κ", -1, 1),
    Among::new("καπακ", 7, 1),
    Among::new("σοκ", 7, 1),
    Among::new("σκ", 7, 1),
    Among::new("βαλ", -1, 2),
    Among::new("μαλ", -1, 1),
    Among::new("γλ", -1, 2),
    Among::new("τριπολ", -1, 2),
    Among::new("πλ", -1, 1),
    Among::new("λουλ", -1, 1),
    Among::new("φυλ", -1, 1),
    Among::new("καιμ", -1, 1),
    Among::new("κλιμ", -1, 1),
    Among::new("φαρμ", -1, 1),
    Among::new("γιαν", -1, 2),
    Among::new("σπαν", -1, 1),
    Among::new("ηγουμεν", -1, 2),
    Among::new("κον", -1, 1),
    Among::new("μακρυν", -1, 2),
    Among::new("π", -1, 2),
    Among::new("κατραπ", 26, 1),
    Among::new("ρ", -1, 1),
    Among::new("βρ", 28, 1),
    Among::new("λαβρ", 29, 1),
    Among::new("αμβρ", 29, 1),
    Among::new("μερ", 28, 1),
    Among::new("πατερ", 28, 2),
    Among::new("ανθρ", 28, 1),
    Among::new("κορ", 28, 1),
    Among::new("σ", -1, 1),
    Among::new("ναγκασ", 36, 1),
    Among::new("τοσ", 36, 2),
    Among::new("μουστ", -1, 1),
    Among::new("ρυ", -1, 1),
    Among::new("φ", -1, 1),
    Among::new("σφ", 41, 1),
    Among::new("αλισφ", 42, 1),
    Among::new("νυφ", 41, 2),
    Among::new("χ", -1, 1),
];

const A_18: &[Among] = &[
    Among::new("ακια", -1, 1),
    Among::new("αρακια", 0, 1),
    Among::new("ιτσα", -1, 1),
    Among::new("ακι", -1, 1),
    Among::new("αρακι", 3, 1),
    Among::new("ιτσων", -1, 1),
    Among::new("ιτσασ", -1, 1),
    Among::new("ιτσεσ", -1, 1),
];

const A_19: &[Among] = &[
    Among::new("ψαλ", -1, 1),
    Among::new("αιφν", -1, 1),
    Among::new("ολο", -1, 1),
    Among::new("ιρ", -1, 1),
];

const A_20: &[Among] = &[Among::new("ε", -1, 1), Among::new("παιχν", -1, 1)];

const A_21: &[Among] = &[
    Among::new("ιδια", -1, 1),
    Among::new("ιδιων", -1, 1),
    Among::new("ιδιο", -1, 1),
];

const A_22: &[Among] = &[
    Among::new("ιβ", -1, 1),
    Among::new("δ", -1, 1),
    Among::new("φραγκ", -1, 1),
    Among::new("λυκ", -1, 1),
    Among::new("οβελ", -1, 1),
    Among::new("μην", -1, 1),
    Among::new("ρ", -1, 1),
];

const A_23: &[Among] = &[
    Among::new("ισκε", -1, 1),
    Among::new("ισκο", -1, 1),
    Among::new("ισκοσ", -1, 1),
    Among::new("ισκου", -1, 1),
];

const A_24: &[Among] = &[Among::new("αδων", -1, 1), Among::new("αδεσ", -1, 1)];

const A_25: &[Among] = &[
    Among::new("γιαγι", -1, -1),
    Among::new("θει", -1, -1),
    Among::new("οκ", -1, -1),
    Among::new("μαμ", -1, -1),
    Among::new("μαν", -1, -1),
    Among::new("μπαμπ", -1, -1),
    Among::new("πεθερ", -1, -1),
    Among::new("πατερ", -1, -1),
    Among::new("κυρ", -1, -1),
    Among::new("νταντ", -1, -1),
];

const A_26: &[Among] = &[Among::new("εδων", -1, 1), Among::new("εδεσ", -1, 1)];

const A_27: &[Among] = &[
    Among::new("μιλ", -1, 1),
    Among::new("δαπ", -1, 1),
    Among::new("γηπ", -1, 1),
    Among::new("ιπ", -1, 1),
    Among::new("εμπ", -1, 1),
    Among::new("οπ", -1, 1),
    Among::new("κρασπ", -1, 1),
    Among::new("υπ", -1, 1),
];

const A_28: &[Among] = &[Among::new("ουδων", -1, 1), Among::new("ουδεσ", -1, 1)];

const A_29: &[Among] = &[
    Among::new("τραγ", -1, 1),
    Among::new("φε", -1, 1),
    Among::new("καλιακ", -1, 1),
    Among::new("αρκ", -1, 1),
    Among::new("σκ", -1, 1),
    Among::new("πεταλ", -1, 1),
    Among::new("βελ", -1, 1),
    Among::new("λουλ", -1, 1),
    Among::new("φλ", -1, 1),
    Among::new("χν", -1, 1),
    Among::new("πλεξ", -1, 1),
    Among::new("σπ", -1, 1),
    Among::new("φρ", -1, 1),
    Among::new("σ", -1, 1),
    Among::new("λιχ", -1, 1),
];

const A_30: &[Among] = &[Among::new("εων", -1, 1), Among::new("εωσ", -1, 1)];

const A_31: &[Among] = &[
    Among::new("δ", -1, 1),
    Among::new("ιδ", 0, 1),
    Among::new("θ", -1, 1),
    Among::new("γαλ", -1, 1),
    Among::new("ελ", -1, 1),
    Among::new("ν", -1, 1),
    Among::new("π", -1, 1),
    Among::new("παρ", -1, 1),
];

const A_32: &[Among] = &[
    Among::new("ια", -1, 1),
    Among::new("ιων", -1, 1),
    Among::new("ιου", -1, 1),
];

const A_33: &[Among] = &[
    Among::new("ικα", -1, 1),
    Among::new("ικων", -1, 1),
    Among::new("ικο", -1, 1),
    Among::new("ικου", -1, 1),
];

const A_34: &[Among] = &[
    Among::new("αδ", -1, 1),
    Among::new("συναδ", 0, 1),
    Among::new("καταδ", 0, 1),
    Among::new("αντιδ", -1, 1),
    Among::new("ενδ", -1, 1),
    Among::new("φυλοδ", -1, 1),
    Among::new("υποδ", -1, 1),
    Among::new("πρωτοδ", -1, 1),
    Among::new("εξωδ", -1, 1),
    Among::new("ηθ", -1, 1),
    Among::new("ανηθ", 9, 1),
    Among::new("ξικ", -1, 1),
    Among::new("αλ", -1, 1),
    Among::new("αμμοχαλ", 12, 1),
    Among::new("συνομηλ", -1, 1),
    Among::new("μπολ", -1, 1),
    Among::new("μουλ", -1, 1),
    Among::new("τσαμ", -1, 1),
    Among::new("βρωμ", -1, 1),
    Among::new("αμαν", -1, 1),
    Among::new("μπαν", -1, 1),
    Among::new("καλλιν", -1, 1),
    Among::new("ποστελν", -1, 1),
    Among::new("φιλον", -1, 1),
    Among::new("καλπ", -1, 1),
    Among::new("γερ", -1, 1),
    Among::new("χασ", -1, 1),
    Among::new("μποσ", -1, 1),
    Among::new("πλιατσ", -1, 1),
    Among::new("πετσ", -1, 1),
    Among::new("πιτσ", -1, 1),
    Among::new("φυσ", -1, 1),
    Among::new("μπαγιατ", -1, 1),
    Among::new("νιτ", -1, 1),
    Among::new("πικαντ", -1, 1),
    Among::new("σερτ", -1, 1),
];

const A_35: &[Among] = &[
    Among::new("αγαμε", -1, 1),
    Among::new("ηκαμε", -1, 1),
    Among::new("ηθηκαμε", 1, 1),
    Among::new("ησαμε", -1, 1),
    Among::new("ουσαμε", -1, 1),
];

const A_36: &[Among] = &[
    Among::new("βουβ", -1, 1),
    Among::new("ξεθ", -1, 1),
    Among::new("πεθ", -1, 1),
    Among::new("αποθ", -1, 1),
    Among::new("αποκ", -1, 1),
    Among::new("ουλ", -1, 1),
    Among::new("αναπ", -1, 1),
    Among::new("πικρ", -1, 1),
    Among::new("ποτ", -1, 1),
    Among::new("αποστ", -1, 1),
    Among::new("χ", -1, 1),
    Among::new("σιχ", 10, 1),
];

const A_37: &[Among] = &[Among::new("τρ", -1, 1), Among::new("τσ", -1, 1)];

const A_38: &[Among] = &[
    Among::new("αγανε", -1, 1),
    Among::new("ηκανε", -1, 1),
    Among::new("ηθηκανε", 1, 1),
    Among::new("ησανε", -1, 1),
    Among::new("ουσανε", -1, 1),
    Among::new("οντανε", -1, 1),
    Among::new("ιοντανε", 5, 1),
    Among::new("ουντανε", -1, 1),
    Among::new("ιουντανε", 7, 1),
    Among::new("οτανε", -1, 1),
    Among::new("ιοτανε", 9, 1),
];

const A_39: &[Among] = &[
    Among::new("ταβ", -1, 1),
    Among::new("νταβ", 0, 1),
    Among::new("ψηλοταβ", 0, 1),
    Among::new("λιβ", -1, 1),
    Among::new("κλιβ", 3, 1),
    Among::new("ξηροκλιβ", 4, 1),
    Among::new("γ", -1, 1),
    Among::new("αγ", 6, 1),
    Among::new("τραγ", 7, 1),
    Among::new("τσαγ", 7, 1),
    Among::new("αθιγγ", 6, 1),
    Among::new("τσιγγ", 6, 1),
    Among::new("ατσιγγ", 11, 1),
    Among::new("στεγ", 6, 1),
    Among::new("απηγ", 6, 1),
    Among::new("σιγ", 6, 1),
    Among::new("ανοργ", 6, 1),
    Among::new("ενοργ", 6, 1),
    Among::new("καλπουζ", -1, 1),
    Among::new("θ", -1, 1),
    Among::new("μωαμεθ", 19, 1),
    Among::new("πιθ", 19, 1),
    Among::new("απιθ", 21, 1),
    Among::new("δεκ", -1, 1),
    Among::new("πελεκ", -1, 1),
    Among::new("ικ", -1, 1),
    Among::new("ανικ", 25, 1),
    Among::new("βουλκ", -1, 1),
    Among::new("βασκ", -1, 1),
    Among::new("βραχυκ", -1, 1),
    Among::new("γαλ", -1, 1),
    Among::new("καταγαλ", 30, 1),
    Among::new("ολογαλ", 30, 1),
    Among::new("βαθυγαλ", 30, 1),
    Among::new("μελ", -1, 1),
    Among::new("καστελ", -1, 1),
    Among::new("πορτολ", -1, 1),
    Among::new("πλ", -1, 1),
    Among::new("διπλ", 37, 1),
    Among::new("λαοπλ", 37, 1),
    Among::new("ψυχοπλ", 37, 1),
    Among::new("ουλ", -1, 1),
    Among::new("μ", -1, 1),
    Among::new("ολιγοδαμ", 42, 1),
    Among::new("μουσουλμ", 42, 1),
    Among::new("δραδουμ", 42, 1),
    Among::new("βραχμ", 42, 1),
    Among::new("ν", -1, 1),
    Among::new("αμερικαν", 47, 1),
    Among::new("π", -1, 1),
    Among::new("αδαπ", 49, 1),
    Among::new("χαμηλοδαπ", 49, 1),
    Among::new("πολυδαπ", 49, 1),
    Among::new("κοπ", 49, 1),
    Among::new("υποκοπ", 53, 1),
    Among::new("τσοπ", 49, 1),
    Among::new("σπ", 49, 1),
    Among::new("ερ", -1, 1),
    Among::new("γερ", 57, 1),
    Among::new("βετερ", 57, 1),
    Among::new("λουθηρ", -1, 1),
    Among::new("κορμορ", -1, 1),
    Among::new("περιτρ", -1, 1),
    Among::new("ουρ", -1, 1),
    Among::new("σ", -1, 1),
    Among::new("βασ", 64, 1),
    Among::new("πολισ", 64, 1),
    Among::new("σαρακατσ", 64, 1),
    Among::new("θυσ", 64, 1),
    Among::new("διατ", -1, 1),
    Among::new("πλατ", -1, 1),
    Among::new("τσαρλατ", -1, 1),
    Among::new("τετ", -1, 1),
    Among::new("πουριτ", -1, 1),
    Among::new("σουλτ", -1, 1),
    Among::new("μαιντ", -1, 1),
    Among::new("ζωντ", -1, 1),
    Among::new("καστ", -1, 1),
    Among::new("φ", -1, 1),
    Among::new("διαφ", 78, 1),
    Among::new("στεφ", 78, 1),
    Among::new("φωτοστεφ", 80, 1),
    Among::new("περηφ", 78, 1),
    Among::new("υπερηφ", 82, 1),
    Among::new("κοιλαρφ", 78, 1),
    Among::new("πενταρφ", 78, 1),
    Among::new("ορφ", 78, 1),
    Among::new("χ", -1, 1),
    Among::new("αμηχ", 87, 1),
    Among::new("βιομηχ", 87, 1),
    Among::new("μεγλοβιομηχ", 89, 1),
    Among::new("καπνοβιομηχ", 89, 1),
    Among::new("μικροβιομηχ", 89, 1),
    Among::new("πολυμηχ", 87, 1),
    Among::new("λιχ", 87, 1),
];

const A_40: &[Among] = &[
    Among::new("ενδ", -1, 1),
    Among::new("συνδ", -1, 1),
    Among::new("οδ", -1, 1),
    Among::new("διαθ", -1, 1),
    Among::new("καθ", -1, 1),
    Among::new("ραθ", -1, 1),
    Among::new("ταθ", -1, 1),
    Among::new("τιθ", -1, 1),
    Among::new("εκθ", -1, 1),
    Among::new("ενθ", -1, 1),
    Among::new("συνθ", -1, 1),
    Among::new("ροθ", -1, 1),
    Among::new("υπερθ", -1, 1),
    Among::new("σθ", -1, 1),
    Among::new("ευθ", -1, 1),
    Among::new("αρκ", -1, 1),
    Among::new("ωφελ", -1, 1),
    Among::new("βολ", -1, 1),
    Among::new("αιν", -1, 1),
    Among::new("πον", -1, 1),
    Among::new("ρον", -1, 1),
    Among::new("συν", -1, 1),
    Among::new("βαρ", -1, 1),
    Among::new("βρ", -1, 1),
    Among::new("αιρ", -1, 1),
    Among::new("φορ", -1, 1),
    Among::new("ευρ", -1, 1),
    Among::new("πυρ", -1, 1),
    Among::new("χωρ", -1, 1),
    Among::new("νετ", -1, 1),
    Among::new("σχ", -1, 1),
];

const A_41: &[Among] = &[
    Among::new("παγ", -1, 1),
    Among::new("δ", -1, 1),
    Among::new("αδ", 1, 1),
    Among::new("θ", -1, 1),
    Among::new("αθ", 3, 1),
    Among::new("τοκ", -1, 1),
    Among::new("σκ", -1, 1),
    Among::new("παρακαλ", -1, 1),
    Among::new("σκελ", -1, 1),
    Among::new("απλ", -1, 1),
    Among::new("εμ", -1, 1),
    Among::new("αν", -1, 1),
    Among::new("βεν", -1, 1),
    Among::new("βαρον", -1, 1),
    Among::new("κοπ", -1, 1),
    Among::new("σερπ", -1, 1),
    Among::new("αβαρ", -1, 1),
    Among::new("εναρ", -1, 1),
    Among::new("αβρ", -1, 1),
    Among::new("μπορ", -1, 1),
    Among::new("θαρρ", -1, 1),
    Among::new("ντρ", -1, 1),
    Among::new("υ", -1, 1),
    Among::new("νιφ", -1, 1),
    Among::new("συρφ", -1, 1),
];

const A_42: &[Among] = &[Among::new("οντασ", -1, 1), Among::new("ωντασ", -1, 1)];

const A_43: &[Among] = &[Among::new("ομαστε", -1, 1), Among::new("ιομαστε", 0, 1)];

const A_44: &[Among] = &[
    Among::new("π", -1, 1),
    Among::new("απ", 0, 1),
    Among::new("ακαταπ", 1, 1),
    Among::new("συμπ", 0, 1),
    Among::new("ασυμπ", 3, 1),
    Among::new("αμεταμφ", -1, 1),
];

const A_45: &[Among] = &[
    Among::new("ζ", -1, 1),
    Among::new("αλ", -1, 1),
    Among::new("παρακαλ", 1, 1),
    Among::new("εκτελ", -1, 1),
    Among::new("μ", -1, 1),
    Among::new("ξ", -1, 1),
    Among::new("προ", -1, 1),
    Among::new("αρ", -1, 1),
    Among::new("νισ", -1, 1),
];

const A_46: &[Among] = &[
    Among::new("ηθηκα", -1, 1),
    Among::new("ηθηκε", -1, 1),
    Among::new("ηθηκεσ", -1, 1),
];

const A_47: &[Among] = &[
    Among::new("πιθ", -1, 1),
    Among::new("οθ", -1, 1),
    Among::new("ναρθ", -1, 1),
    Among::new("σκουλ", -1, 1),
    Among::new("σκωλ", -1, 1),
    Among::new("σφ", -1, 1),
];

const A_48: &[Among] = &[
    Among::new("θ", -1, 1),
    Among::new("διαθ", 0, 1),
    Among::new("παρακαταθ", 0, 1),
    Among::new("συνθ", 0, 1),
    Among::new("προσθ", 0, 1),
];

const A_49: &[Among] = &[
    Among::new("ηκα", -1, 1),
    Among::new("ηκε", -1, 1),
    Among::new("ηκεσ", -1, 1),
];

const A_50: &[Among] = &[
    Among::new("φαγ", -1, 1),
    Among::new("ληγ", -1, 1),
    Among::new("φρυδ", -1, 1),
    Among::new("μαντιλ", -1, 1),
    Among::new("μαλλ", -1, 1),
    Among::new("ομ", -1, 1),
    Among::new("βλεπ", -1, 1),
    Among::new("ποδαρ", -1, 1),
    Among::new("κυματ", -1, 1),
    Among::new("πρωτ", -1, 1),
    Among::new("λαχ", -1, 1),
    Among::new("πανταχ", -1, 1),
];

const A_51: &[Among] = &[
    Among::new("τσα", -1, 1),
    Among::new("χαδ", -1, 1),
    Among::new("μεδ", -1, 1),
    Among::new("λαμπιδ", -1, 1),
    Among::new("δε", -1, 1),
    Among::new("πλε", -1, 1),
    Among::new("μεσαζ", -1, 1),
    Among::new("δεσποζ", -1, 1),
    Among::new("αιθ", -1, 1),
    Among::new("φαρμακ", -1, 1),
    Among::new("αγκ", -1, 1),
    Among::new("ανηκ", -1, 1),
    Among::new("λ", -1, 1),
    Among::new("μ", -1, 1),
    Among::new("αμ", 13, 1),
    Among::new("βρομ", 13, 1),
    Among::new("υποτειν", -1, 1),
    Among::new("εκλιπ", -1, 1),
    Among::new("ρ", -1, 1),
    Among::new("ενδιαφερ", 18, 1),
    Among::new("αναρρ", 18, 1),
    Among::new("πατ", -1, 1),
    Among::new("καθαρευ", -1, 1),
    Among::new("δευτερευ", -1, 1),
    Among::new("λεχ", -1, 1),
];

const A_52: &[Among] = &[
    Among::new("ουσα", -1, 1),
    Among::new("ουσε", -1, 1),
    Among::new("ουσεσ", -1, 1),
];

const A_53: &[Among] = &[
    Among::new("πελ", -1, 1),
    Among::new("λλ", -1, 1),
    Among::new("σμην", -1, 1),
    Among::new("ρπ", -1, 1),
    Among::new("πρ", -1, 1),
    Among::new("φρ", -1, 1),
    Among::new("χορτ", -1, 1),
    Among::new("οφ", -1, 1),
    Among::new("ψοφ", 7, -1),
    Among::new("σφ", -1, 1),
    Among::new("λοχ", -1, 1),
    Among::new("ναυλοχ", 10, -1),
];

const A_54: &[Among] = &[
    Among::new("αμαλλι", -1, 1),
    Among::new("λ", -1, 1),
    Among::new("αμαλ", 1, 1),
    Among::new("μ", -1, 1),
    Among::new("ουλαμ", 3, 1),
    Among::new("εν", -1, 1),
    Among::new("δερβεν", 5, 1),
    Among::new("π", -1, 1),
    Among::new("αειπ", 7, 1),
    Among::new("αρτιπ", 7, 1),
    Among::new("συμπ", 7, 1),
    Among::new("νεοπ", 7, 1),
    Among::new("κροκαλοπ", 7, 1),
    Among::new("ολοπ", 7, 1),
    Among::new("προσωποπ", 7, 1),
    Among::new("σιδηροπ", 7, 1),
    Among::new("δροσοπ", 7, 1),
    Among::new("ασπ", 7, 1),
    Among::new("ανυπ", 7, 1),
    Among::new("ρ", -1, 1),
    Among::new("ασπαρ", 19, 1),
    Among::new("χαρ", 19, 1),
    Among::new("αχαρ", 21, 1),
    Among::new("απερ", 19, 1),
    Among::new("τρ", 19, 1),
    Among::new("ουρ", 19, 1),
    Among::new("τ", -1, 1),
    Among::new("διατ", 26, 1),
    Among::new("επιτ", 26, 1),
    Among::new("συντ", 26, 1),
    Among::new("ομοτ", 26, 1),
    Among::new("νομοτ", 30, 1),
    Among::new("αποτ", 26, 1),
    Among::new("υποτ", 26, 1),
    Among::new("αβαστ", 26, 1),
    Among::new("αιμοστ", 26, 1),
    Among::new("προστ", 26, 1),
    Among::new("ανυστ", 26, 1),
    Among::new("ναυ", -1, 1),
    Among::new("αφ", -1, 1),
    Among::new("ξεφ", -1, 1),
    Among::new("αδηφ", -1, 1),
    Among::new("παμφ", -1, 1),
    Among::new("πολυφ", -1, 1),
];

const A_55: &[Among] = &[
    Among::new("αγα", -1, 1),
    Among::new("αγε", -1, 1),
    Among::new("αγεσ", -1, 1),
];

const A_56: &[Among] = &[
    Among::new("ησα", -1, 1),
    Among::new("ησε", -1, 1),
    Among::new("ησου", -1, 1),
];

const A_57: &[Among] = &[
    Among::new("ν", -1, 1),
    Among::new("δωδεκαν", 0, 1),
    Among::new("επταν", 0, 1),
    Among::new("μεγαλον", 0, 1),
    Among::new("ερημον", 0, 1),
    Among::new("χερσον", 0, 1),
];

const A_58: &[Among] = &[
    Among::new("σβ", -1, 1),
    Among::new("ασβ", 0, 1),
    Among::new("απλ", -1, 1),
    Among::new("αειμν", -1, 1),
    Among::new("χρ", -1, 1),
    Among::new("αχρ", 4, 1),
    Among::new("κοινοχρ", 4, 1),
    Among::new("δυσχρ", 4, 1),
    Among::new("ευχρ", 4, 1),
    Among::new("παλιμψ", -1, 1),
];

const A_59: &[Among] = &[
    Among::new("ουνε", -1, 1),
    Among::new("ηθουνε", 0, 1),
    Among::new("ησουνε", 0, 1),
];

const A_60: &[Among] = &[
    Among::new("σπι", -1, 1),
    Among::new("ν", -1, 1),
    Among::new("εξων", 1, 1),
    Among::new("ρ", -1, 1),
    Among::new("στραβομουτσ", -1, 1),
    Among::new("κακομουτσ", -1, 1),
];

const A_61: &[Among] = &[
    Among::new("ουμε", -1, 1),
    Among::new("ηθουμε", 0, 1),
    Among::new("ησουμε", 0, 1),
];

const A_62: &[Among] = &[
    Among::new("αζ", -1, 1),
    Among::new("ωριοπλ", -1, 1),
    Among::new("ασουσ", -1, 1),
    Among::new("παρασουσ", 2, 1),
    Among::new("αλλοσουσ", -1, 1),
    Among::new("φ", -1, 1),
    Among::new("χ", -1, 1),
];

const A_63: &[Among] = &[
    Among::new("ματα", -1, 1),
    Among::new("ματων", -1, 1),
    Among::new("ματοσ", -1, 1),
];

const A_64: &[Among] = &[
    Among::new("α", -1, 1),
    Among::new("ιουμα", 0, 1),
    Among::new("ομουνα", 0, 1),
    Among::new("ιομουνα", 2, 1),
    Among::new("οσουνα", 0, 1),
    Among::new("ιοσουνα", 4, 1),
    Among::new("ε", -1, 1),
    Among::new("αγατε", 6, 1),
    Among::new("ηκατε", 6, 1),
    Among::new("ηθηκατε", 8, 1),
    Among::new("ησατε", 6, 1),
    Among::new("ουσατε", 6, 1),
    Among::new("ειτε", 6, 1),
    Among::new("ηθειτε", 12, 1),
    Among::new("ιεμαστε", 6, 1),
    Among::new("ουμαστε", 6, 1),
    Among::new("ιουμαστε", 15, 1),
    Among::new("ιεσαστε", 6, 1),
    Among::new("οσαστε", 6, 1),
    Among::new("ιοσαστε", 18, 1),
    Among::new("η", -1, 1),
    Among::new("ι", -1, 1),
    Among::new("αμαι", 21, 1),
    Among::new("ιεμαι", 21, 1),
    Among::new("ομαι", 21, 1),
    Among::new("ουμαι", 21, 1),
    Among::new("ασαι", 21, 1),
    Among::new("εσαι", 21, 1),
    Among::new("ιεσαι", 27, 1),
    Among::new("αται", 21, 1),
    Among::new("εται", 21, 1),
    Among::new("ιεται", 30, 1),
    Among::new("ονται", 21, 1),
    Among::new("ουνται", 21, 1),
    Among::new("ιουνται", 33, 1),
    Among::new("ει", 21, 1),
    Among::new("αει", 35, 1),
    Among::new("ηθει", 35, 1),
    Among::new("ησει", 35, 1),
    Among::new("οι", 21, 1),
    Among::new("αν", -1, 1),
    Among::new("αγαν", 40, 1),
    Among::new("ηκαν", 40, 1),
    Among::new("ηθηκαν", 42, 1),
    Among::new("ησαν", 40, 1),
    Among::new("ουσαν", 40, 1),
    Among::new("οντουσαν", 45, 1),
    Among::new("ιοντουσαν", 46, 1),
    Among::new("ονταν", 40, 1),
    Among::new("ιονταν", 48, 1),
    Among::new("ουνταν", 40, 1),
    Among::new("ιουνταν", 50, 1),
    Among::new("οταν", 40, 1),
    Among::new("ιοταν", 52, 1),
    Among::new("ομασταν", 40, 1),
    Among::new("ιομασταν", 54, 1),
    Among::new("οσασταν", 40, 1),
    Among::new("ιοσασταν", 56, 1),
    Among::new("ουν", -1, 1),
    Among::new("ηθουν", 58, 1),
    Among::new("ομουν", 58, 1),
    Among::new("ιομουν", 60, 1),
    Among::new("ησουν", 58, 1),
    Among::new("οσουν", 58, 1),
    Among::new("ιοσουν", 63, 1),
    Among::new("ων", -1, 1),
    Among::new("ηδων", 65, 1),
    Among::new("ο", -1, 1),
    Among::new("ασ", -1, 1),
    Among::new("εσ", -1, 1),
    Among::new("ηδεσ", 69, 1),
    Among::new("ησεσ", 69, 1),
    Among::new("ησ", -1, 1),
    Among::new("εισ", -1, 1),
    Among::new("ηθεισ", 73, 1),
    Among::new("οσ", -1, 1),
    Among::new("υσ", -1, 1),
    Among::new("ουσ", 76, 1),
    Among::new("υ", -1, 1),
    Among::new("ου", 78, 1),
    Among::new("ω", -1, 1),
    Among::new("αω", 80, 1),
    Among::new("ηθω", 80, 1),
    Among::new("ησω", 80, 1),
];

const A_65: &[Among] = &[
    Among::new("οτερ", -1, 1),
    Among::new("εστερ", -1, 1),
    Among::new("υτερ", -1, 1),
    Among::new("ωτερ", -1, 1),
    Among::new("οτατ", -1, 1),
    Among::new("εστατ", -1, 1),
    Among::new("υτατ", -1, 1),
    Among::new("ωτατ", -1, 1),
];

const G_V: &[u8] = &[81, 65, 16, 1];

const G_V2: &[u8] = &[81, 65, 0, 1];

/// The Snowball Greek stemmer, Lucene's
/// `org.tartarus.snowball.ext.GreekStemmer`.
#[derive(Clone, Debug)]
pub struct GreekStemmer {
    program: Program,
    b_test1: bool,
}

impl GreekStemmer {
    /// Creates the stemmer, as `new GreekStemmer()`.
    pub fn new() -> Self {
        GreekStemmer {
            program: Program::new(),
            b_test1: false,
        }
    }

    /// Loads `word`, as `SnowballStemmer.setCurrent`.
    pub fn set_current(&mut self, word: &str) {
        self.program.set_current(word);
    }

    /// The stemmed word, as `SnowballStemmer.getCurrent`.
    pub fn get_current(&self) -> String {
        self.program.current_string()
    }

    /// Stems the current word, as `SnowballStemmer.stem`.
    pub fn stem(&mut self) -> bool {
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_tolower();
        self.program.set_cursor(self.program.limit() - v_1);
        if !self.r_has_min_length() {
            return false;
        }
        self.b_test1 = true;
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        self.r_step_1();
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.limit() - self.program.cursor();
        self.r_step_s1();
        self.program.set_cursor(self.program.limit() - v_3);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_step_s2();
        self.program.set_cursor(self.program.limit() - v_4);
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.limit() - self.program.cursor();
        self.r_step_s3();
        self.program.set_cursor(self.program.limit() - v_5);
        #[allow(unused_mut)]
        let mut v_6: isize = self.program.limit() - self.program.cursor();
        self.r_step_s4();
        self.program.set_cursor(self.program.limit() - v_6);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.limit() - self.program.cursor();
        self.r_step_s5();
        self.program.set_cursor(self.program.limit() - v_7);
        #[allow(unused_mut)]
        let mut v_8: isize = self.program.limit() - self.program.cursor();
        self.r_step_s6();
        self.program.set_cursor(self.program.limit() - v_8);
        #[allow(unused_mut)]
        let mut v_9: isize = self.program.limit() - self.program.cursor();
        self.r_step_s7();
        self.program.set_cursor(self.program.limit() - v_9);
        #[allow(unused_mut)]
        let mut v_10: isize = self.program.limit() - self.program.cursor();
        self.r_step_s8();
        self.program.set_cursor(self.program.limit() - v_10);
        #[allow(unused_mut)]
        let mut v_11: isize = self.program.limit() - self.program.cursor();
        self.r_step_s9();
        self.program.set_cursor(self.program.limit() - v_11);
        #[allow(unused_mut)]
        let mut v_12: isize = self.program.limit() - self.program.cursor();
        self.r_step_s10();
        self.program.set_cursor(self.program.limit() - v_12);
        #[allow(unused_mut)]
        let mut v_13: isize = self.program.limit() - self.program.cursor();
        self.r_step_2a();
        self.program.set_cursor(self.program.limit() - v_13);
        #[allow(unused_mut)]
        let mut v_14: isize = self.program.limit() - self.program.cursor();
        self.r_step_2b();
        self.program.set_cursor(self.program.limit() - v_14);
        #[allow(unused_mut)]
        let mut v_15: isize = self.program.limit() - self.program.cursor();
        self.r_step_2c();
        self.program.set_cursor(self.program.limit() - v_15);
        #[allow(unused_mut)]
        let mut v_16: isize = self.program.limit() - self.program.cursor();
        self.r_step_2d();
        self.program.set_cursor(self.program.limit() - v_16);
        #[allow(unused_mut)]
        let mut v_17: isize = self.program.limit() - self.program.cursor();
        self.r_step_3();
        self.program.set_cursor(self.program.limit() - v_17);
        #[allow(unused_mut)]
        let mut v_18: isize = self.program.limit() - self.program.cursor();
        self.r_step_4();
        self.program.set_cursor(self.program.limit() - v_18);
        #[allow(unused_mut)]
        let mut v_19: isize = self.program.limit() - self.program.cursor();
        self.r_step_5a();
        self.program.set_cursor(self.program.limit() - v_19);
        #[allow(unused_mut)]
        let mut v_20: isize = self.program.limit() - self.program.cursor();
        self.r_step_5b();
        self.program.set_cursor(self.program.limit() - v_20);
        #[allow(unused_mut)]
        let mut v_21: isize = self.program.limit() - self.program.cursor();
        self.r_step_5c();
        self.program.set_cursor(self.program.limit() - v_21);
        #[allow(unused_mut)]
        let mut v_22: isize = self.program.limit() - self.program.cursor();
        self.r_step_5d();
        self.program.set_cursor(self.program.limit() - v_22);
        #[allow(unused_mut)]
        let mut v_23: isize = self.program.limit() - self.program.cursor();
        self.r_step_5e();
        self.program.set_cursor(self.program.limit() - v_23);
        #[allow(unused_mut)]
        let mut v_24: isize = self.program.limit() - self.program.cursor();
        self.r_step_5f();
        self.program.set_cursor(self.program.limit() - v_24);
        #[allow(unused_mut)]
        let mut v_25: isize = self.program.limit() - self.program.cursor();
        self.r_step_5g();
        self.program.set_cursor(self.program.limit() - v_25);
        #[allow(unused_mut)]
        let mut v_26: isize = self.program.limit() - self.program.cursor();
        self.r_step_5h();
        self.program.set_cursor(self.program.limit() - v_26);
        #[allow(unused_mut)]
        let mut v_27: isize = self.program.limit() - self.program.cursor();
        self.r_step_5j();
        self.program.set_cursor(self.program.limit() - v_27);
        #[allow(unused_mut)]
        let mut v_28: isize = self.program.limit() - self.program.cursor();
        self.r_step_5i();
        self.program.set_cursor(self.program.limit() - v_28);
        #[allow(unused_mut)]
        let mut v_29: isize = self.program.limit() - self.program.cursor();
        self.r_step_5k();
        self.program.set_cursor(self.program.limit() - v_29);
        #[allow(unused_mut)]
        let mut v_30: isize = self.program.limit() - self.program.cursor();
        self.r_step_5l();
        self.program.set_cursor(self.program.limit() - v_30);
        #[allow(unused_mut)]
        let mut v_31: isize = self.program.limit() - self.program.cursor();
        self.r_step_5m();
        self.program.set_cursor(self.program.limit() - v_31);
        #[allow(unused_mut)]
        let mut v_32: isize = self.program.limit() - self.program.cursor();
        self.r_step_6();
        self.program.set_cursor(self.program.limit() - v_32);
        #[allow(unused_mut)]
        let mut v_33: isize = self.program.limit() - self.program.cursor();
        self.r_step_7();
        self.program.set_cursor(self.program.limit() - v_33);
        self.program.set_cursor(self.program.limit_backward());
        return true;
    }

    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.
    pub fn stem_str(term: &str) -> String {
        let mut stemmer = Self::new();
        stemmer.set_current(term);
        stemmer.stem();
        stemmer.get_current()
    }

    /// Lucene's `r_has_min_length`.
    fn r_has_min_length(&mut self) -> bool {
        return self.program.length() >= 3;
    }

    /// Lucene's `r_step_1`.
    fn r_step_1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_1);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                self.program.slice_from("φα");
            }
            2 => {
                self.program.slice_from("σκα");
            }
            3 => {
                self.program.slice_from("ολο");
            }
            4 => {
                self.program.slice_from("σο");
            }
            5 => {
                self.program.slice_from("τατο");
            }
            6 => {
                self.program.slice_from("κρε");
            }
            7 => {
                self.program.slice_from("περ");
            }
            8 => {
                self.program.slice_from("τερ");
            }
            9 => {
                self.program.slice_from("φω");
            }
            10 => {
                self.program.slice_from("καθεστ");
            }
            11 => {
                self.program.slice_from("γεγον");
            }
            _ => {}
        }
        self.b_test1 = false;
        return true;
    }

    /// Lucene's `r_step_2a`.
    fn r_step_2a(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_24) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                if self.program.find_among_b(A_25) == 0 {
                    break 'lab0;
                }
                return false;
            }
            self.program.set_cursor(self.program.limit() - v_1);
        }
        {
            #[allow(unused_mut)]
            let mut c: isize = self.program.cursor();
            self.program
                .insert(self.program.cursor(), self.program.cursor(), "αδ");
            self.program.set_cursor(c);
        }
        return true;
    }

    /// Lucene's `r_step_2b`.
    fn r_step_2b(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_26) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_27) == 0 {
            return false;
        }
        self.program.slice_from("εδ");
        return true;
    }

    /// Lucene's `r_step_2c`.
    fn r_step_2c(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_28) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_29) == 0 {
            return false;
        }
        self.program.slice_from("ουδ");
        return true;
    }

    /// Lucene's `r_step_2d`.
    fn r_step_2d(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_30) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_31) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ε");
        return true;
    }

    /// Lucene's `r_step_3`.
    fn r_step_3(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_32) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if !(self.program.in_grouping_b(G_V, 945, 969)) {
            return false;
        }
        self.program.slice_from("ι");
        return true;
    }

    /// Lucene's `r_step_4`.
    fn r_step_4(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_33) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                if !(self.program.in_grouping_b(G_V, 945, 969)) {
                    break 'lab1;
                }
                self.program.slice_from("ικ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
        }
        self.program.set_bra();
        if self.program.find_among_b(A_34) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ικ");
        return true;
    }

    /// Lucene's `r_step_5a`.
    fn r_step_5a(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.eq_s_b("αγαμε")) {
                break 'lab0;
            }
            self.program.set_bra();
            if self.program.cursor() > self.program.limit_backward() {
                break 'lab0;
            }
            self.program.slice_from("αγαμ");
        }
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab1: {
            self.program.set_ket();
            if self.program.find_among_b(A_35) == 0 {
                break 'lab1;
            }
            self.program.set_bra();
            self.program.slice_del();
            self.b_test1 = false;
        }
        self.program.set_cursor(self.program.limit() - v_2);
        self.program.set_ket();
        if !(self.program.eq_s_b("αμε")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_36) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("αμ");
        return true;
    }

    /// Lucene's `r_step_5b`.
    fn r_step_5b(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if self.program.find_among_b(A_38) == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_del();
            self.b_test1 = false;
            self.program.set_ket();
            self.program.set_bra();
            if self.program.find_among_b(A_37) == 0 {
                break 'lab0;
            }
            if self.program.cursor() > self.program.limit_backward() {
                break 'lab0;
            }
            self.program.slice_from("αγαν");
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_ket();
        if !(self.program.eq_s_b("ανε")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab1: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                self.program.set_ket();
                self.program.set_bra();
                if !(self.program.in_grouping_b(G_V2, 945, 969)) {
                    break 'lab2;
                }
                self.program.slice_from("αν");
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            self.program.set_ket();
        }
        self.program.set_bra();
        if self.program.find_among_b(A_39) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("αν");
        return true;
    }

    /// Lucene's `r_step_5c`.
    fn r_step_5c(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.eq_s_b("ησετε")) {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_del();
            self.b_test1 = false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_ket();
        if !(self.program.eq_s_b("ετε")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab1: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                self.program.set_ket();
                self.program.set_bra();
                if !(self.program.in_grouping_b(G_V2, 945, 969)) {
                    break 'lab2;
                }
                self.program.slice_from("ετ");
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            'lab3: {
                self.program.set_ket();
                self.program.set_bra();
                if self.program.find_among_b(A_40) == 0 {
                    break 'lab3;
                }
                self.program.slice_from("ετ");
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            self.program.set_ket();
        }
        self.program.set_bra();
        if self.program.find_among_b(A_41) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ετ");
        return true;
    }

    /// Lucene's `r_step_5d`.
    fn r_step_5d(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_42) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                if !(self.program.eq_s_b("αρχ")) {
                    break 'lab1;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                self.program.slice_from("οντ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            self.program.set_bra();
            if !(self.program.eq_s_b("κρε")) {
                return false;
            }
            self.program.slice_from("ωντ");
        }
        return true;
    }

    /// Lucene's `r_step_5e`.
    fn r_step_5e(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_43) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if !(self.program.eq_s_b("ον")) {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ομαστ");
        return true;
    }

    /// Lucene's `r_step_5f`.
    fn r_step_5f(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if !(self.program.eq_s_b("ιεστε")) {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_del();
            self.b_test1 = false;
            self.program.set_ket();
            self.program.set_bra();
            if self.program.find_among_b(A_44) == 0 {
                break 'lab0;
            }
            if self.program.cursor() > self.program.limit_backward() {
                break 'lab0;
            }
            self.program.slice_from("ιεστ");
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_ket();
        if !(self.program.eq_s_b("εστε")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_45) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ιεστ");
        return true;
    }

    /// Lucene's `r_step_5g`.
    fn r_step_5g(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if self.program.find_among_b(A_46) == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_del();
            self.b_test1 = false;
        }
        self.program.set_cursor(self.program.limit() - v_1);
        self.program.set_ket();
        if self.program.find_among_b(A_49) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab1: {
            #[allow(unused_mut)]
            let mut v_2: isize = self.program.limit() - self.program.cursor();
            'lab2: {
                self.program.set_ket();
                self.program.set_bra();
                if self.program.find_among_b(A_47) == 0 {
                    break 'lab2;
                }
                self.program.slice_from("ηκ");
                break 'lab1;
            }
            self.program.set_cursor(self.program.limit() - v_2);
            self.program.set_ket();
            self.program.set_bra();
            if self.program.find_among_b(A_48) == 0 {
                return false;
            }
            if self.program.cursor() > self.program.limit_backward() {
                return false;
            }
            self.program.slice_from("ηκ");
        }
        return true;
    }

    /// Lucene's `r_step_5h`.
    fn r_step_5h(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_52) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                if self.program.find_among_b(A_50) == 0 {
                    break 'lab1;
                }
                self.program.slice_from("ουσ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            self.program.set_bra();
            if self.program.find_among_b(A_51) == 0 {
                return false;
            }
            if self.program.cursor() > self.program.limit_backward() {
                return false;
            }
            self.program.slice_from("ουσ");
        }
        return true;
    }

    /// Lucene's `r_step_5i`.
    fn r_step_5i(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_55) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                if !(self.program.eq_s_b("κολλ")) {
                    break 'lab1;
                }
                self.program.slice_from("αγ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            'lab2: {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.limit() - self.program.cursor();
                'lab3: {
                    self.program.set_ket();
                    self.program.set_bra();
                    among_var = self.program.find_among_b(A_53);
                    if among_var == 0 {
                        break 'lab3;
                    }
                    match among_var {
                        1 => {
                            self.program.slice_from("αγ");
                        }
                        _ => {}
                    }
                    break 'lab2;
                }
                self.program.set_cursor(self.program.limit() - v_2);
                self.program.set_ket();
                self.program.set_bra();
                if self.program.find_among_b(A_54) == 0 {
                    return false;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    return false;
                }
                self.program.slice_from("αγ");
            }
        }
        return true;
    }

    /// Lucene's `r_step_5j`.
    fn r_step_5j(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_56) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_57) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ησ");
        return true;
    }

    /// Lucene's `r_step_5k`.
    fn r_step_5k(&mut self) -> bool {
        self.program.set_ket();
        if !(self.program.eq_s_b("ηστε")) {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_58) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ηστ");
        return true;
    }

    /// Lucene's `r_step_5l`.
    fn r_step_5l(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_59) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_60) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ουν");
        return true;
    }

    /// Lucene's `r_step_5m`.
    fn r_step_5m(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_61) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_62) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ουμ");
        return true;
    }

    /// Lucene's `r_step_6`.
    fn r_step_6(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            self.program.set_ket();
            if self.program.find_among_b(A_63) == 0 {
                break 'lab0;
            }
            self.program.set_bra();
            self.program.slice_from("μα");
        }
        self.program.set_cursor(self.program.limit() - v_1);
        if !self.b_test1 {
            return false;
        }
        self.program.set_ket();
        if self.program.find_among_b(A_64) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_step_7`.
    fn r_step_7(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_65) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_step_s1`.
    fn r_step_s1(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("ι");
            }
            2 => {
                self.program.slice_from("ιζ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_step_s10`.
    fn r_step_s10(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_23) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_22) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ισκ");
        return true;
    }

    /// Lucene's `r_step_s2`.
    fn r_step_s2(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_5) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_4) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ων");
        return true;
    }

    /// Lucene's `r_step_s3`.
    fn r_step_s3(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                if !(self.program.eq_s_b("ισα")) {
                    break 'lab1;
                }
                self.program.set_bra();
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                self.program.slice_from("ισ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
        }
        if self.program.find_among_b(A_7) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        among_var = self.program.find_among_b(A_6);
        if among_var == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("ι");
            }
            2 => {
                self.program.slice_from("ισ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_step_s4`.
    fn r_step_s4(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_9) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_8) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("ι");
        return true;
    }

    /// Lucene's `r_step_s5`.
    fn r_step_s5(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_11) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        among_var = self.program.find_among_b(A_10);
        if among_var == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("ι");
            }
            2 => {
                self.program.slice_from("ιστ");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_step_s6`.
    fn r_step_s6(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_14) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                among_var = self.program.find_among_b(A_12);
                if among_var == 0 {
                    break 'lab1;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                match among_var {
                    1 => {
                        self.program.slice_from("ισμ");
                    }
                    2 => {
                        self.program.slice_from("ι");
                    }
                    _ => {}
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            among_var = self.program.find_among_b(A_13);
            if among_var == 0 {
                return false;
            }
            self.program.set_bra();
            match among_var {
                1 => {
                    self.program.slice_from("αγνωστ");
                }
                2 => {
                    self.program.slice_from("ατομ");
                }
                3 => {
                    self.program.slice_from("γνωστ");
                }
                4 => {
                    self.program.slice_from("εθν");
                }
                5 => {
                    self.program.slice_from("εκλεκτ");
                }
                6 => {
                    self.program.slice_from("σκεπτ");
                }
                7 => {
                    self.program.slice_from("τοπ");
                }
                8 => {
                    self.program.slice_from("αλεξανδρ");
                }
                9 => {
                    self.program.slice_from("βυζαντ");
                }
                10 => {
                    self.program.slice_from("θεατρ");
                }
                _ => {}
            }
        }
        return true;
    }

    /// Lucene's `r_step_s7`.
    fn r_step_s7(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_16) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        self.program.set_ket();
        self.program.set_bra();
        if self.program.find_among_b(A_15) == 0 {
            return false;
        }
        if self.program.cursor() > self.program.limit_backward() {
            return false;
        }
        self.program.slice_from("αρακ");
        return true;
    }

    /// Lucene's `r_step_s8`.
    fn r_step_s8(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        if self.program.find_among_b(A_18) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                among_var = self.program.find_among_b(A_17);
                if among_var == 0 {
                    break 'lab1;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                match among_var {
                    1 => {
                        self.program.slice_from("ακ");
                    }
                    2 => {
                        self.program.slice_from("ιτσ");
                    }
                    _ => {}
                }
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            self.program.set_bra();
            if !(self.program.eq_s_b("κορ")) {
                return false;
            }
            self.program.slice_from("ιτσ");
        }
        return true;
    }

    /// Lucene's `r_step_s9`.
    fn r_step_s9(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_21) == 0 {
            return false;
        }
        self.program.set_bra();
        self.program.slice_del();
        self.b_test1 = false;
        'lab0: {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab1: {
                self.program.set_ket();
                self.program.set_bra();
                if self.program.find_among_b(A_19) == 0 {
                    break 'lab1;
                }
                if self.program.cursor() > self.program.limit_backward() {
                    break 'lab1;
                }
                self.program.slice_from("ιδ");
                break 'lab0;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            self.program.set_ket();
            self.program.set_bra();
            if self.program.find_among_b(A_20) == 0 {
                return false;
            }
            self.program.slice_from("ιδ");
        }
        return true;
    }

    /// Lucene's `r_tolower`.
    fn r_tolower(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.limit() - self.program.cursor();
            'lab0: {
                self.program.set_ket();
                among_var = self.program.find_among_b(A_0);
                self.program.set_bra();
                match among_var {
                    1 => {
                        self.program.slice_from("α");
                    }
                    2 => {
                        self.program.slice_from("β");
                    }
                    3 => {
                        self.program.slice_from("γ");
                    }
                    4 => {
                        self.program.slice_from("δ");
                    }
                    5 => {
                        self.program.slice_from("ε");
                    }
                    6 => {
                        self.program.slice_from("ζ");
                    }
                    7 => {
                        self.program.slice_from("η");
                    }
                    8 => {
                        self.program.slice_from("θ");
                    }
                    9 => {
                        self.program.slice_from("ι");
                    }
                    10 => {
                        self.program.slice_from("κ");
                    }
                    11 => {
                        self.program.slice_from("λ");
                    }
                    12 => {
                        self.program.slice_from("μ");
                    }
                    13 => {
                        self.program.slice_from("ν");
                    }
                    14 => {
                        self.program.slice_from("ξ");
                    }
                    15 => {
                        self.program.slice_from("ο");
                    }
                    16 => {
                        self.program.slice_from("π");
                    }
                    17 => {
                        self.program.slice_from("ρ");
                    }
                    18 => {
                        self.program.slice_from("σ");
                    }
                    19 => {
                        self.program.slice_from("τ");
                    }
                    20 => {
                        self.program.slice_from("υ");
                    }
                    21 => {
                        self.program.slice_from("φ");
                    }
                    22 => {
                        self.program.slice_from("χ");
                    }
                    23 => {
                        self.program.slice_from("ψ");
                    }
                    24 => {
                        self.program.slice_from("ω");
                    }
                    25 => {
                        if self.program.cursor() <= self.program.limit_backward() {
                            break 'lab0;
                        }
                        self.program.dec_cursor();
                    }
                    _ => {}
                }
                continue '__loop1;
            }
            self.program.set_cursor(self.program.limit() - v_1);
            break;
        }
        return true;
    }
}

impl Default for GreekStemmer {
    fn default() -> Self {
        GreekStemmer::new()
    }
}
