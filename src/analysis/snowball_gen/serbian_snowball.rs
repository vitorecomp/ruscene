//! The Snowball Serbian stemmer, Lucene's
//! `org.tartarus.snowball.ext.SerbianStemmer`.
//!
//! Generated from Lucene's `SerbianStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::serbian_snowball`. The `Among`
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
    Among::new("а", -1, 1),
    Among::new("б", -1, 2),
    Among::new("в", -1, 3),
    Among::new("г", -1, 4),
    Among::new("д", -1, 5),
    Among::new("е", -1, 7),
    Among::new("ж", -1, 8),
    Among::new("з", -1, 9),
    Among::new("и", -1, 10),
    Among::new("к", -1, 12),
    Among::new("л", -1, 13),
    Among::new("м", -1, 15),
    Among::new("н", -1, 16),
    Among::new("о", -1, 18),
    Among::new("п", -1, 19),
    Among::new("р", -1, 20),
    Among::new("с", -1, 21),
    Among::new("т", -1, 22),
    Among::new("у", -1, 24),
    Among::new("ф", -1, 25),
    Among::new("х", -1, 26),
    Among::new("ц", -1, 27),
    Among::new("ч", -1, 28),
    Among::new("ш", -1, 30),
    Among::new("ђ", -1, 6),
    Among::new("ј", -1, 11),
    Among::new("љ", -1, 14),
    Among::new("њ", -1, 17),
    Among::new("ћ", -1, 23),
    Among::new("џ", -1, 29),
];

const A_1: &[Among] = &[
    Among::new("daba", -1, 73),
    Among::new("ajaca", -1, 12),
    Among::new("ejaca", -1, 14),
    Among::new("ljaca", -1, 13),
    Among::new("njaca", -1, 85),
    Among::new("ojaca", -1, 15),
    Among::new("alaca", -1, 82),
    Among::new("elaca", -1, 83),
    Among::new("olaca", -1, 84),
    Among::new("maca", -1, 75),
    Among::new("naca", -1, 76),
    Among::new("raca", -1, 81),
    Among::new("saca", -1, 80),
    Among::new("vaca", -1, 79),
    Among::new("šaca", -1, 18),
    Among::new("aoca", -1, 82),
    Among::new("acaka", -1, 55),
    Among::new("ajaka", -1, 16),
    Among::new("ojaka", -1, 17),
    Among::new("anaka", -1, 78),
    Among::new("ataka", -1, 58),
    Among::new("etaka", -1, 59),
    Among::new("itaka", -1, 60),
    Among::new("otaka", -1, 61),
    Among::new("utaka", -1, 62),
    Among::new("ačaka", -1, 54),
    Among::new("esama", -1, 67),
    Among::new("izama", -1, 87),
    Among::new("jacima", -1, 5),
    Among::new("nicima", -1, 23),
    Among::new("ticima", -1, 24),
    Among::new("teticima", 30, 21),
    Among::new("zicima", -1, 25),
    Among::new("atcima", -1, 58),
    Among::new("utcima", -1, 62),
    Among::new("čcima", -1, 74),
    Among::new("pesima", -1, 2),
    Among::new("inzima", -1, 19),
    Among::new("lozima", -1, 1),
    Among::new("metara", -1, 68),
    Among::new("centara", -1, 69),
    Among::new("istara", -1, 70),
    Among::new("ekata", -1, 86),
    Among::new("anata", -1, 53),
    Among::new("nstava", -1, 22),
    Among::new("kustava", -1, 29),
    Among::new("ajac", -1, 12),
    Among::new("ejac", -1, 14),
    Among::new("ljac", -1, 13),
    Among::new("njac", -1, 85),
    Among::new("anjac", 49, 11),
    Among::new("ojac", -1, 15),
    Among::new("alac", -1, 82),
    Among::new("elac", -1, 83),
    Among::new("olac", -1, 84),
    Among::new("mac", -1, 75),
    Among::new("nac", -1, 76),
    Among::new("rac", -1, 81),
    Among::new("sac", -1, 80),
    Among::new("vac", -1, 79),
    Among::new("šac", -1, 18),
    Among::new("jebe", -1, 88),
    Among::new("olce", -1, 84),
    Among::new("kuse", -1, 27),
    Among::new("rave", -1, 42),
    Among::new("save", -1, 52),
    Among::new("šave", -1, 51),
    Among::new("baci", -1, 89),
    Among::new("jaci", -1, 5),
    Among::new("tvenici", -1, 20),
    Among::new("snici", -1, 26),
    Among::new("tetici", -1, 21),
    Among::new("bojci", -1, 4),
    Among::new("vojci", -1, 3),
    Among::new("ojsci", -1, 66),
    Among::new("atci", -1, 58),
    Among::new("itci", -1, 60),
    Among::new("utci", -1, 62),
    Among::new("čci", -1, 74),
    Among::new("pesi", -1, 2),
    Among::new("inzi", -1, 19),
    Among::new("lozi", -1, 1),
    Among::new("acak", -1, 55),
    Among::new("usak", -1, 57),
    Among::new("atak", -1, 58),
    Among::new("etak", -1, 59),
    Among::new("itak", -1, 60),
    Among::new("otak", -1, 61),
    Among::new("utak", -1, 62),
    Among::new("ačak", -1, 54),
    Among::new("ušak", -1, 56),
    Among::new("izam", -1, 87),
    Among::new("tican", -1, 65),
    Among::new("cajan", -1, 7),
    Among::new("čajan", -1, 6),
    Among::new("voljan", -1, 77),
    Among::new("eskan", -1, 63),
    Among::new("alan", -1, 40),
    Among::new("bilan", -1, 33),
    Among::new("gilan", -1, 37),
    Among::new("nilan", -1, 39),
    Among::new("rilan", -1, 38),
    Among::new("silan", -1, 36),
    Among::new("tilan", -1, 34),
    Among::new("avilan", -1, 35),
    Among::new("laran", -1, 9),
    Among::new("eran", -1, 8),
    Among::new("asan", -1, 91),
    Among::new("esan", -1, 10),
    Among::new("dusan", -1, 31),
    Among::new("kusan", -1, 28),
    Among::new("atan", -1, 47),
    Among::new("pletan", -1, 50),
    Among::new("tetan", -1, 49),
    Among::new("antan", -1, 32),
    Among::new("pravan", -1, 44),
    Among::new("stavan", -1, 43),
    Among::new("sivan", -1, 46),
    Among::new("tivan", -1, 45),
    Among::new("ozan", -1, 41),
    Among::new("tičan", -1, 64),
    Among::new("ašan", -1, 90),
    Among::new("dušan", -1, 30),
    Among::new("metar", -1, 68),
    Among::new("centar", -1, 69),
    Among::new("istar", -1, 70),
    Among::new("ekat", -1, 86),
    Among::new("enat", -1, 48),
    Among::new("oscu", -1, 72),
    Among::new("ošću", -1, 71),
];

const A_2: &[Among] = &[
    Among::new("aca", -1, 124),
    Among::new("eca", -1, 125),
    Among::new("uca", -1, 126),
    Among::new("ga", -1, 20),
    Among::new("acega", 3, 124),
    Among::new("ecega", 3, 125),
    Among::new("ucega", 3, 126),
    Among::new("anjijega", 3, 84),
    Among::new("enjijega", 3, 85),
    Among::new("snjijega", 3, 122),
    Among::new("šnjijega", 3, 86),
    Among::new("kijega", 3, 95),
    Among::new("skijega", 11, 1),
    Among::new("škijega", 11, 2),
    Among::new("elijega", 3, 83),
    Among::new("nijega", 3, 13),
    Among::new("osijega", 3, 123),
    Among::new("atijega", 3, 120),
    Among::new("evitijega", 3, 92),
    Among::new("ovitijega", 3, 93),
    Among::new("astijega", 3, 94),
    Among::new("avijega", 3, 77),
    Among::new("evijega", 3, 78),
    Among::new("ivijega", 3, 79),
    Among::new("ovijega", 3, 80),
    Among::new("ošijega", 3, 91),
    Among::new("anjega", 3, 84),
    Among::new("enjega", 3, 85),
    Among::new("snjega", 3, 122),
    Among::new("šnjega", 3, 86),
    Among::new("kega", 3, 95),
    Among::new("skega", 30, 1),
    Among::new("škega", 30, 2),
    Among::new("elega", 3, 83),
    Among::new("nega", 3, 13),
    Among::new("anega", 34, 10),
    Among::new("enega", 34, 87),
    Among::new("snega", 34, 159),
    Among::new("šnega", 34, 88),
    Among::new("osega", 3, 123),
    Among::new("atega", 3, 120),
    Among::new("evitega", 3, 92),
    Among::new("ovitega", 3, 93),
    Among::new("astega", 3, 94),
    Among::new("avega", 3, 77),
    Among::new("evega", 3, 78),
    Among::new("ivega", 3, 79),
    Among::new("ovega", 3, 80),
    Among::new("aćega", 3, 14),
    Among::new("ećega", 3, 15),
    Among::new("ućega", 3, 16),
    Among::new("ošega", 3, 91),
    Among::new("acoga", 3, 124),
    Among::new("ecoga", 3, 125),
    Among::new("ucoga", 3, 126),
    Among::new("anjoga", 3, 84),
    Among::new("enjoga", 3, 85),
    Among::new("snjoga", 3, 122),
    Among::new("šnjoga", 3, 86),
    Among::new("koga", 3, 95),
    Among::new("skoga", 59, 1),
    Among::new("škoga", 59, 2),
    Among::new("loga", 3, 19),
    Among::new("eloga", 62, 83),
    Among::new("noga", 3, 13),
    Among::new("cinoga", 64, 137),
    Among::new("činoga", 64, 89),
    Among::new("osoga", 3, 123),
    Among::new("atoga", 3, 120),
    Among::new("evitoga", 3, 92),
    Among::new("ovitoga", 3, 93),
    Among::new("astoga", 3, 94),
    Among::new("avoga", 3, 77),
    Among::new("evoga", 3, 78),
    Among::new("ivoga", 3, 79),
    Among::new("ovoga", 3, 80),
    Among::new("aćoga", 3, 14),
    Among::new("ećoga", 3, 15),
    Among::new("ućoga", 3, 16),
    Among::new("ošoga", 3, 91),
    Among::new("uga", 3, 18),
    Among::new("aja", -1, 109),
    Among::new("caja", 81, 26),
    Among::new("laja", 81, 30),
    Among::new("raja", 81, 31),
    Among::new("ćaja", 81, 28),
    Among::new("čaja", 81, 27),
    Among::new("đaja", 81, 29),
    Among::new("bija", -1, 32),
    Among::new("cija", -1, 33),
    Among::new("dija", -1, 34),
    Among::new("fija", -1, 40),
    Among::new("gija", -1, 39),
    Among::new("anjija", -1, 84),
    Among::new("enjija", -1, 85),
    Among::new("snjija", -1, 122),
    Among::new("šnjija", -1, 86),
    Among::new("kija", -1, 95),
    Among::new("skija", 97, 1),
    Among::new("škija", 97, 2),
    Among::new("lija", -1, 24),
    Among::new("elija", 100, 83),
    Among::new("mija", -1, 37),
    Among::new("nija", -1, 13),
    Among::new("ganija", 103, 9),
    Among::new("manija", 103, 6),
    Among::new("panija", 103, 7),
    Among::new("ranija", 103, 8),
    Among::new("tanija", 103, 5),
    Among::new("pija", -1, 41),
    Among::new("rija", -1, 42),
    Among::new("rarija", 110, 21),
    Among::new("sija", -1, 23),
    Among::new("osija", 112, 123),
    Among::new("tija", -1, 44),
    Among::new("atija", 114, 120),
    Among::new("evitija", 114, 92),
    Among::new("ovitija", 114, 93),
    Among::new("otija", 114, 22),
    Among::new("astija", 114, 94),
    Among::new("avija", -1, 77),
    Among::new("evija", -1, 78),
    Among::new("ivija", -1, 79),
    Among::new("ovija", -1, 80),
    Among::new("zija", -1, 45),
    Among::new("ošija", -1, 91),
    Among::new("žija", -1, 38),
    Among::new("anja", -1, 84),
    Among::new("enja", -1, 85),
    Among::new("snja", -1, 122),
    Among::new("šnja", -1, 86),
    Among::new("ka", -1, 95),
    Among::new("ska", 131, 1),
    Among::new("ška", 131, 2),
    Among::new("ala", -1, 104),
    Among::new("acala", 134, 128),
    Among::new("astajala", 134, 106),
    Among::new("istajala", 134, 107),
    Among::new("ostajala", 134, 108),
    Among::new("ijala", 134, 47),
    Among::new("injala", 134, 114),
    Among::new("nala", 134, 46),
    Among::new("irala", 134, 100),
    Among::new("urala", 134, 105),
    Among::new("tala", 134, 113),
    Among::new("astala", 144, 110),
    Among::new("istala", 144, 111),
    Among::new("ostala", 144, 112),
    Among::new("avala", 134, 97),
    Among::new("evala", 134, 96),
    Among::new("ivala", 134, 98),
    Among::new("ovala", 134, 76),
    Among::new("uvala", 134, 99),
    Among::new("ačala", 134, 102),
    Among::new("ela", -1, 83),
    Among::new("ila", -1, 116),
    Among::new("acila", 155, 124),
    Among::new("lucila", 155, 121),
    Among::new("nila", 155, 103),
    Among::new("astanila", 158, 110),
    Among::new("istanila", 158, 111),
    Among::new("ostanila", 158, 112),
    Among::new("rosila", 155, 127),
    Among::new("jetila", 155, 118),
    Among::new("ozila", 155, 48),
    Among::new("ačila", 155, 101),
    Among::new("lučila", 155, 117),
    Among::new("rošila", 155, 90),
    Among::new("ola", -1, 50),
    Among::new("asla", -1, 115),
    Among::new("nula", -1, 13),
    Among::new("gama", -1, 20),
    Among::new("logama", 171, 19),
    Among::new("ugama", 171, 18),
    Among::new("ajama", -1, 109),
    Among::new("cajama", 174, 26),
    Among::new("lajama", 174, 30),
    Among::new("rajama", 174, 31),
    Among::new("ćajama", 174, 28),
    Among::new("čajama", 174, 27),
    Among::new("đajama", 174, 29),
    Among::new("bijama", -1, 32),
    Among::new("cijama", -1, 33),
    Among::new("dijama", -1, 34),
    Among::new("fijama", -1, 40),
    Among::new("gijama", -1, 39),
    Among::new("lijama", -1, 35),
    Among::new("mijama", -1, 37),
    Among::new("nijama", -1, 36),
    Among::new("ganijama", 188, 9),
    Among::new("manijama", 188, 6),
    Among::new("panijama", 188, 7),
    Among::new("ranijama", 188, 8),
    Among::new("tanijama", 188, 5),
    Among::new("pijama", -1, 41),
    Among::new("rijama", -1, 42),
    Among::new("sijama", -1, 43),
    Among::new("tijama", -1, 44),
    Among::new("zijama", -1, 45),
    Among::new("žijama", -1, 38),
    Among::new("alama", -1, 104),
    Among::new("ijalama", 200, 47),
    Among::new("nalama", 200, 46),
    Among::new("elama", -1, 119),
    Among::new("ilama", -1, 116),
    Among::new("ramama", -1, 52),
    Among::new("lemama", -1, 51),
    Among::new("inama", -1, 11),
    Among::new("cinama", 207, 137),
    Among::new("činama", 207, 89),
    Among::new("rama", -1, 52),
    Among::new("arama", 210, 53),
    Among::new("drama", 210, 54),
    Among::new("erama", 210, 55),
    Among::new("orama", 210, 56),
    Among::new("basama", -1, 135),
    Among::new("gasama", -1, 131),
    Among::new("jasama", -1, 129),
    Among::new("kasama", -1, 133),
    Among::new("nasama", -1, 132),
    Among::new("tasama", -1, 130),
    Among::new("vasama", -1, 134),
    Among::new("esama", -1, 152),
    Among::new("isama", -1, 154),
    Among::new("etama", -1, 70),
    Among::new("estama", -1, 71),
    Among::new("istama", -1, 72),
    Among::new("kstama", -1, 73),
    Among::new("ostama", -1, 74),
    Among::new("avama", -1, 77),
    Among::new("evama", -1, 78),
    Among::new("ivama", -1, 79),
    Among::new("bašama", -1, 63),
    Among::new("gašama", -1, 64),
    Among::new("jašama", -1, 61),
    Among::new("kašama", -1, 62),
    Among::new("našama", -1, 60),
    Among::new("tašama", -1, 59),
    Among::new("vašama", -1, 65),
    Among::new("ešama", -1, 66),
    Among::new("išama", -1, 67),
    Among::new("lema", -1, 51),
    Among::new("acima", -1, 124),
    Among::new("ecima", -1, 125),
    Among::new("ucima", -1, 126),
    Among::new("ajima", -1, 109),
    Among::new("cajima", 245, 26),
    Among::new("lajima", 245, 30),
    Among::new("rajima", 245, 31),
    Among::new("ćajima", 245, 28),
    Among::new("čajima", 245, 27),
    Among::new("đajima", 245, 29),
    Among::new("bijima", -1, 32),
    Among::new("cijima", -1, 33),
    Among::new("dijima", -1, 34),
    Among::new("fijima", -1, 40),
    Among::new("gijima", -1, 39),
    Among::new("anjijima", -1, 84),
    Among::new("enjijima", -1, 85),
    Among::new("snjijima", -1, 122),
    Among::new("šnjijima", -1, 86),
    Among::new("kijima", -1, 95),
    Among::new("skijima", 261, 1),
    Among::new("škijima", 261, 2),
    Among::new("lijima", -1, 35),
    Among::new("elijima", 264, 83),
    Among::new("mijima", -1, 37),
    Among::new("nijima", -1, 13),
    Among::new("ganijima", 267, 9),
    Among::new("manijima", 267, 6),
    Among::new("panijima", 267, 7),
    Among::new("ranijima", 267, 8),
    Among::new("tanijima", 267, 5),
    Among::new("pijima", -1, 41),
    Among::new("rijima", -1, 42),
    Among::new("sijima", -1, 43),
    Among::new("osijima", 275, 123),
    Among::new("tijima", -1, 44),
    Among::new("atijima", 277, 120),
    Among::new("evitijima", 277, 92),
    Among::new("ovitijima", 277, 93),
    Among::new("astijima", 277, 94),
    Among::new("avijima", -1, 77),
    Among::new("evijima", -1, 78),
    Among::new("ivijima", -1, 79),
    Among::new("ovijima", -1, 80),
    Among::new("zijima", -1, 45),
    Among::new("ošijima", -1, 91),
    Among::new("žijima", -1, 38),
    Among::new("anjima", -1, 84),
    Among::new("enjima", -1, 85),
    Among::new("snjima", -1, 122),
    Among::new("šnjima", -1, 86),
    Among::new("kima", -1, 95),
    Among::new("skima", 293, 1),
    Among::new("škima", 293, 2),
    Among::new("alima", -1, 104),
    Among::new("ijalima", 296, 47),
    Among::new("nalima", 296, 46),
    Among::new("elima", -1, 83),
    Among::new("ilima", -1, 116),
    Among::new("ozilima", 300, 48),
    Among::new("olima", -1, 50),
    Among::new("lemima", -1, 51),
    Among::new("nima", -1, 13),
    Among::new("anima", 304, 10),
    Among::new("inima", 304, 11),
    Among::new("cinima", 306, 137),
    Among::new("činima", 306, 89),
    Among::new("onima", 304, 12),
    Among::new("arima", -1, 53),
    Among::new("drima", -1, 54),
    Among::new("erima", -1, 55),
    Among::new("orima", -1, 56),
    Among::new("basima", -1, 135),
    Among::new("gasima", -1, 131),
    Among::new("jasima", -1, 129),
    Among::new("kasima", -1, 133),
    Among::new("nasima", -1, 132),
    Among::new("tasima", -1, 130),
    Among::new("vasima", -1, 134),
    Among::new("esima", -1, 57),
    Among::new("isima", -1, 58),
    Among::new("osima", -1, 123),
    Among::new("atima", -1, 120),
    Among::new("ikatima", 324, 68),
    Among::new("latima", 324, 69),
    Among::new("etima", -1, 70),
    Among::new("evitima", -1, 92),
    Among::new("ovitima", -1, 93),
    Among::new("astima", -1, 94),
    Among::new("estima", -1, 71),
    Among::new("istima", -1, 72),
    Among::new("kstima", -1, 73),
    Among::new("ostima", -1, 74),
    Among::new("ištima", -1, 75),
    Among::new("avima", -1, 77),
    Among::new("evima", -1, 78),
    Among::new("ajevima", 337, 109),
    Among::new("cajevima", 338, 26),
    Among::new("lajevima", 338, 30),
    Among::new("rajevima", 338, 31),
    Among::new("ćajevima", 338, 28),
    Among::new("čajevima", 338, 27),
    Among::new("đajevima", 338, 29),
    Among::new("ivima", -1, 79),
    Among::new("ovima", -1, 80),
    Among::new("govima", 346, 20),
    Among::new("ugovima", 347, 17),
    Among::new("lovima", 346, 82),
    Among::new("olovima", 349, 49),
    Among::new("movima", 346, 81),
    Among::new("onovima", 346, 12),
    Among::new("stvima", -1, 3),
    Among::new("štvima", -1, 4),
    Among::new("aćima", -1, 14),
    Among::new("ećima", -1, 15),
    Among::new("ućima", -1, 16),
    Among::new("bašima", -1, 63),
    Among::new("gašima", -1, 64),
    Among::new("jašima", -1, 61),
    Among::new("kašima", -1, 62),
    Among::new("našima", -1, 60),
    Among::new("tašima", -1, 59),
    Among::new("vašima", -1, 65),
    Among::new("ešima", -1, 66),
    Among::new("išima", -1, 67),
    Among::new("ošima", -1, 91),
    Among::new("na", -1, 13),
    Among::new("ana", 368, 10),
    Among::new("acana", 369, 128),
    Among::new("urana", 369, 105),
    Among::new("tana", 369, 113),
    Among::new("avana", 369, 97),
    Among::new("evana", 369, 96),
    Among::new("ivana", 369, 98),
    Among::new("uvana", 369, 99),
    Among::new("ačana", 369, 102),
    Among::new("acena", 368, 124),
    Among::new("lucena", 368, 121),
    Among::new("ačena", 368, 101),
    Among::new("lučena", 368, 117),
    Among::new("ina", 368, 11),
    Among::new("cina", 382, 137),
    Among::new("anina", 382, 10),
    Among::new("čina", 382, 89),
    Among::new("ona", 368, 12),
    Among::new("ara", -1, 53),
    Among::new("dra", -1, 54),
    Among::new("era", -1, 55),
    Among::new("ora", -1, 56),
    Among::new("basa", -1, 135),
    Among::new("gasa", -1, 131),
    Among::new("jasa", -1, 129),
    Among::new("kasa", -1, 133),
    Among::new("nasa", -1, 132),
    Among::new("tasa", -1, 130),
    Among::new("vasa", -1, 134),
    Among::new("esa", -1, 57),
    Among::new("isa", -1, 58),
    Among::new("osa", -1, 123),
    Among::new("ata", -1, 120),
    Among::new("ikata", 401, 68),
    Among::new("lata", 401, 69),
    Among::new("eta", -1, 70),
    Among::new("evita", -1, 92),
    Among::new("ovita", -1, 93),
    Among::new("asta", -1, 94),
    Among::new("esta", -1, 71),
    Among::new("ista", -1, 72),
    Among::new("ksta", -1, 73),
    Among::new("osta", -1, 74),
    Among::new("nuta", -1, 13),
    Among::new("išta", -1, 75),
    Among::new("ava", -1, 77),
    Among::new("eva", -1, 78),
    Among::new("ajeva", 415, 109),
    Among::new("cajeva", 416, 26),
    Among::new("lajeva", 416, 30),
    Among::new("rajeva", 416, 31),
    Among::new("ćajeva", 416, 28),
    Among::new("čajeva", 416, 27),
    Among::new("đajeva", 416, 29),
    Among::new("iva", -1, 79),
    Among::new("ova", -1, 80),
    Among::new("gova", 424, 20),
    Among::new("ugova", 425, 17),
    Among::new("lova", 424, 82),
    Among::new("olova", 427, 49),
    Among::new("mova", 424, 81),
    Among::new("onova", 424, 12),
    Among::new("stva", -1, 3),
    Among::new("štva", -1, 4),
    Among::new("aća", -1, 14),
    Among::new("eća", -1, 15),
    Among::new("uća", -1, 16),
    Among::new("baša", -1, 63),
    Among::new("gaša", -1, 64),
    Among::new("jaša", -1, 61),
    Among::new("kaša", -1, 62),
    Among::new("naša", -1, 60),
    Among::new("taša", -1, 59),
    Among::new("vaša", -1, 65),
    Among::new("eša", -1, 66),
    Among::new("iša", -1, 67),
    Among::new("oša", -1, 91),
    Among::new("ace", -1, 124),
    Among::new("ece", -1, 125),
    Among::new("uce", -1, 126),
    Among::new("luce", 448, 121),
    Among::new("astade", -1, 110),
    Among::new("istade", -1, 111),
    Among::new("ostade", -1, 112),
    Among::new("ge", -1, 20),
    Among::new("loge", 453, 19),
    Among::new("uge", 453, 18),
    Among::new("aje", -1, 104),
    Among::new("caje", 456, 26),
    Among::new("laje", 456, 30),
    Among::new("raje", 456, 31),
    Among::new("astaje", 456, 106),
    Among::new("istaje", 456, 107),
    Among::new("ostaje", 456, 108),
    Among::new("ćaje", 456, 28),
    Among::new("čaje", 456, 27),
    Among::new("đaje", 456, 29),
    Among::new("ije", -1, 116),
    Among::new("bije", 466, 32),
    Among::new("cije", 466, 33),
    Among::new("dije", 466, 34),
    Among::new("fije", 466, 40),
    Among::new("gije", 466, 39),
    Among::new("anjije", 466, 84),
    Among::new("enjije", 466, 85),
    Among::new("snjije", 466, 122),
    Among::new("šnjije", 466, 86),
    Among::new("kije", 466, 95),
    Among::new("skije", 476, 1),
    Among::new("škije", 476, 2),
    Among::new("lije", 466, 35),
    Among::new("elije", 479, 83),
    Among::new("mije", 466, 37),
    Among::new("nije", 466, 13),
    Among::new("ganije", 482, 9),
    Among::new("manije", 482, 6),
    Among::new("panije", 482, 7),
    Among::new("ranije", 482, 8),
    Among::new("tanije", 482, 5),
    Among::new("pije", 466, 41),
    Among::new("rije", 466, 42),
    Among::new("sije", 466, 43),
    Among::new("osije", 490, 123),
    Among::new("tije", 466, 44),
    Among::new("atije", 492, 120),
    Among::new("evitije", 492, 92),
    Among::new("ovitije", 492, 93),
    Among::new("astije", 492, 94),
    Among::new("avije", 466, 77),
    Among::new("evije", 466, 78),
    Among::new("ivije", 466, 79),
    Among::new("ovije", 466, 80),
    Among::new("zije", 466, 45),
    Among::new("ošije", 466, 91),
    Among::new("žije", 466, 38),
    Among::new("anje", -1, 84),
    Among::new("enje", -1, 85),
    Among::new("snje", -1, 122),
    Among::new("šnje", -1, 86),
    Among::new("uje", -1, 25),
    Among::new("lucuje", 508, 121),
    Among::new("iruje", 508, 100),
    Among::new("lučuje", 508, 117),
    Among::new("ke", -1, 95),
    Among::new("ske", 512, 1),
    Among::new("ške", 512, 2),
    Among::new("ale", -1, 104),
    Among::new("acale", 515, 128),
    Among::new("astajale", 515, 106),
    Among::new("istajale", 515, 107),
    Among::new("ostajale", 515, 108),
    Among::new("ijale", 515, 47),
    Among::new("injale", 515, 114),
    Among::new("nale", 515, 46),
    Among::new("irale", 515, 100),
    Among::new("urale", 515, 105),
    Among::new("tale", 515, 113),
    Among::new("astale", 525, 110),
    Among::new("istale", 525, 111),
    Among::new("ostale", 525, 112),
    Among::new("avale", 515, 97),
    Among::new("evale", 515, 96),
    Among::new("ivale", 515, 98),
    Among::new("ovale", 515, 76),
    Among::new("uvale", 515, 99),
    Among::new("ačale", 515, 102),
    Among::new("ele", -1, 83),
    Among::new("ile", -1, 116),
    Among::new("acile", 536, 124),
    Among::new("lucile", 536, 121),
    Among::new("nile", 536, 103),
    Among::new("rosile", 536, 127),
    Among::new("jetile", 536, 118),
    Among::new("ozile", 536, 48),
    Among::new("ačile", 536, 101),
    Among::new("lučile", 536, 117),
    Among::new("rošile", 536, 90),
    Among::new("ole", -1, 50),
    Among::new("asle", -1, 115),
    Among::new("nule", -1, 13),
    Among::new("rame", -1, 52),
    Among::new("leme", -1, 51),
    Among::new("acome", -1, 124),
    Among::new("ecome", -1, 125),
    Among::new("ucome", -1, 126),
    Among::new("anjome", -1, 84),
    Among::new("enjome", -1, 85),
    Among::new("snjome", -1, 122),
    Among::new("šnjome", -1, 86),
    Among::new("kome", -1, 95),
    Among::new("skome", 558, 1),
    Among::new("škome", 558, 2),
    Among::new("elome", -1, 83),
    Among::new("nome", -1, 13),
    Among::new("cinome", 562, 137),
    Among::new("činome", 562, 89),
    Among::new("osome", -1, 123),
    Among::new("atome", -1, 120),
    Among::new("evitome", -1, 92),
    Among::new("ovitome", -1, 93),
    Among::new("astome", -1, 94),
    Among::new("avome", -1, 77),
    Among::new("evome", -1, 78),
    Among::new("ivome", -1, 79),
    Among::new("ovome", -1, 80),
    Among::new("aćome", -1, 14),
    Among::new("ećome", -1, 15),
    Among::new("ućome", -1, 16),
    Among::new("ošome", -1, 91),
    Among::new("ne", -1, 13),
    Among::new("ane", 578, 10),
    Among::new("acane", 579, 128),
    Among::new("urane", 579, 105),
    Among::new("tane", 579, 113),
    Among::new("astane", 582, 110),
    Among::new("istane", 582, 111),
    Among::new("ostane", 582, 112),
    Among::new("avane", 579, 97),
    Among::new("evane", 579, 96),
    Among::new("ivane", 579, 98),
    Among::new("uvane", 579, 99),
    Among::new("ačane", 579, 102),
    Among::new("acene", 578, 124),
    Among::new("lucene", 578, 121),
    Among::new("ačene", 578, 101),
    Among::new("lučene", 578, 117),
    Among::new("ine", 578, 11),
    Among::new("cine", 595, 137),
    Among::new("anine", 595, 10),
    Among::new("čine", 595, 89),
    Among::new("one", 578, 12),
    Among::new("are", -1, 53),
    Among::new("dre", -1, 54),
    Among::new("ere", -1, 55),
    Among::new("ore", -1, 56),
    Among::new("ase", -1, 161),
    Among::new("base", 604, 135),
    Among::new("acase", 604, 128),
    Among::new("gase", 604, 131),
    Among::new("jase", 604, 129),
    Among::new("astajase", 608, 138),
    Among::new("istajase", 608, 139),
    Among::new("ostajase", 608, 140),
    Among::new("injase", 608, 150),
    Among::new("kase", 604, 133),
    Among::new("nase", 604, 132),
    Among::new("irase", 604, 155),
    Among::new("urase", 604, 156),
    Among::new("tase", 604, 130),
    Among::new("vase", 604, 134),
    Among::new("avase", 618, 144),
    Among::new("evase", 618, 145),
    Among::new("ivase", 618, 146),
    Among::new("ovase", 618, 148),
    Among::new("uvase", 618, 147),
    Among::new("ese", -1, 57),
    Among::new("ise", -1, 58),
    Among::new("acise", 625, 124),
    Among::new("lucise", 625, 121),
    Among::new("rosise", 625, 127),
    Among::new("jetise", 625, 149),
    Among::new("ose", -1, 123),
    Among::new("astadose", 630, 141),
    Among::new("istadose", 630, 142),
    Among::new("ostadose", 630, 143),
    Among::new("ate", -1, 104),
    Among::new("acate", 634, 128),
    Among::new("ikate", 634, 68),
    Among::new("late", 634, 69),
    Among::new("irate", 634, 100),
    Among::new("urate", 634, 105),
    Among::new("tate", 634, 113),
    Among::new("avate", 634, 97),
    Among::new("evate", 634, 96),
    Among::new("ivate", 634, 98),
    Among::new("uvate", 634, 99),
    Among::new("ačate", 634, 102),
    Among::new("ete", -1, 70),
    Among::new("astadete", 646, 110),
    Among::new("istadete", 646, 111),
    Among::new("ostadete", 646, 112),
    Among::new("astajete", 646, 106),
    Among::new("istajete", 646, 107),
    Among::new("ostajete", 646, 108),
    Among::new("ijete", 646, 116),
    Among::new("injete", 646, 114),
    Among::new("ujete", 646, 25),
    Among::new("lucujete", 655, 121),
    Among::new("irujete", 655, 100),
    Among::new("lučujete", 655, 117),
    Among::new("nete", 646, 13),
    Among::new("astanete", 659, 110),
    Among::new("istanete", 659, 111),
    Among::new("ostanete", 659, 112),
    Among::new("astete", 646, 115),
    Among::new("ite", -1, 116),
    Among::new("acite", 664, 124),
    Among::new("lucite", 664, 121),
    Among::new("nite", 664, 13),
    Among::new("astanite", 667, 110),
    Among::new("istanite", 667, 111),
    Among::new("ostanite", 667, 112),
    Among::new("rosite", 664, 127),
    Among::new("jetite", 664, 118),
    Among::new("astite", 664, 115),
    Among::new("evite", 664, 92),
    Among::new("ovite", 664, 93),
    Among::new("ačite", 664, 101),
    Among::new("lučite", 664, 117),
    Among::new("rošite", 664, 90),
    Among::new("ajte", -1, 104),
    Among::new("urajte", 679, 105),
    Among::new("tajte", 679, 113),
    Among::new("astajte", 681, 106),
    Among::new("istajte", 681, 107),
    Among::new("ostajte", 681, 108),
    Among::new("avajte", 679, 97),
    Among::new("evajte", 679, 96),
    Among::new("ivajte", 679, 98),
    Among::new("uvajte", 679, 99),
    Among::new("ijte", -1, 116),
    Among::new("lucujte", -1, 121),
    Among::new("irujte", -1, 100),
    Among::new("lučujte", -1, 117),
    Among::new("aste", -1, 94),
    Among::new("acaste", 693, 128),
    Among::new("astajaste", 693, 106),
    Among::new("istajaste", 693, 107),
    Among::new("ostajaste", 693, 108),
    Among::new("injaste", 693, 114),
    Among::new("iraste", 693, 100),
    Among::new("uraste", 693, 105),
    Among::new("taste", 693, 113),
    Among::new("avaste", 693, 97),
    Among::new("evaste", 693, 96),
    Among::new("ivaste", 693, 98),
    Among::new("ovaste", 693, 76),
    Among::new("uvaste", 693, 99),
    Among::new("ačaste", 693, 102),
    Among::new("este", -1, 71),
    Among::new("iste", -1, 72),
    Among::new("aciste", 709, 124),
    Among::new("luciste", 709, 121),
    Among::new("niste", 709, 103),
    Among::new("rosiste", 709, 127),
    Among::new("jetiste", 709, 118),
    Among::new("ačiste", 709, 101),
    Among::new("lučiste", 709, 117),
    Among::new("rošiste", 709, 90),
    Among::new("kste", -1, 73),
    Among::new("oste", -1, 74),
    Among::new("astadoste", 719, 110),
    Among::new("istadoste", 719, 111),
    Among::new("ostadoste", 719, 112),
    Among::new("nuste", -1, 13),
    Among::new("ište", -1, 75),
    Among::new("ave", -1, 77),
    Among::new("eve", -1, 78),
    Among::new("ajeve", 726, 109),
    Among::new("cajeve", 727, 26),
    Among::new("lajeve", 727, 30),
    Among::new("rajeve", 727, 31),
    Among::new("ćajeve", 727, 28),
    Among::new("čajeve", 727, 27),
    Among::new("đajeve", 727, 29),
    Among::new("ive", -1, 79),
    Among::new("ove", -1, 80),
    Among::new("gove", 735, 20),
    Among::new("ugove", 736, 17),
    Among::new("love", 735, 82),
    Among::new("olove", 738, 49),
    Among::new("move", 735, 81),
    Among::new("onove", 735, 12),
    Among::new("aće", -1, 14),
    Among::new("eće", -1, 15),
    Among::new("uće", -1, 16),
    Among::new("ače", -1, 101),
    Among::new("luče", -1, 117),
    Among::new("aše", -1, 104),
    Among::new("baše", 747, 63),
    Among::new("gaše", 747, 64),
    Among::new("jaše", 747, 61),
    Among::new("astajaše", 750, 106),
    Among::new("istajaše", 750, 107),
    Among::new("ostajaše", 750, 108),
    Among::new("injaše", 750, 114),
    Among::new("kaše", 747, 62),
    Among::new("naše", 747, 60),
    Among::new("iraše", 747, 100),
    Among::new("uraše", 747, 105),
    Among::new("taše", 747, 59),
    Among::new("vaše", 747, 65),
    Among::new("avaše", 760, 97),
    Among::new("evaše", 760, 96),
    Among::new("ivaše", 760, 98),
    Among::new("ovaše", 760, 76),
    Among::new("uvaše", 760, 99),
    Among::new("ačaše", 747, 102),
    Among::new("eše", -1, 66),
    Among::new("iše", -1, 67),
    Among::new("jetiše", 768, 118),
    Among::new("ačiše", 768, 101),
    Among::new("lučiše", 768, 117),
    Among::new("rošiše", 768, 90),
    Among::new("oše", -1, 91),
    Among::new("astadoše", 773, 110),
    Among::new("istadoše", 773, 111),
    Among::new("ostadoše", 773, 112),
    Among::new("aceg", -1, 124),
    Among::new("eceg", -1, 125),
    Among::new("uceg", -1, 126),
    Among::new("anjijeg", -1, 84),
    Among::new("enjijeg", -1, 85),
    Among::new("snjijeg", -1, 122),
    Among::new("šnjijeg", -1, 86),
    Among::new("kijeg", -1, 95),
    Among::new("skijeg", 784, 1),
    Among::new("škijeg", 784, 2),
    Among::new("elijeg", -1, 83),
    Among::new("nijeg", -1, 13),
    Among::new("osijeg", -1, 123),
    Among::new("atijeg", -1, 120),
    Among::new("evitijeg", -1, 92),
    Among::new("ovitijeg", -1, 93),
    Among::new("astijeg", -1, 94),
    Among::new("avijeg", -1, 77),
    Among::new("evijeg", -1, 78),
    Among::new("ivijeg", -1, 79),
    Among::new("ovijeg", -1, 80),
    Among::new("ošijeg", -1, 91),
    Among::new("anjeg", -1, 84),
    Among::new("enjeg", -1, 85),
    Among::new("snjeg", -1, 122),
    Among::new("šnjeg", -1, 86),
    Among::new("keg", -1, 95),
    Among::new("eleg", -1, 83),
    Among::new("neg", -1, 13),
    Among::new("aneg", 805, 10),
    Among::new("eneg", 805, 87),
    Among::new("sneg", 805, 159),
    Among::new("šneg", 805, 88),
    Among::new("oseg", -1, 123),
    Among::new("ateg", -1, 120),
    Among::new("aveg", -1, 77),
    Among::new("eveg", -1, 78),
    Among::new("iveg", -1, 79),
    Among::new("oveg", -1, 80),
    Among::new("aćeg", -1, 14),
    Among::new("ećeg", -1, 15),
    Among::new("ućeg", -1, 16),
    Among::new("ošeg", -1, 91),
    Among::new("acog", -1, 124),
    Among::new("ecog", -1, 125),
    Among::new("ucog", -1, 126),
    Among::new("anjog", -1, 84),
    Among::new("enjog", -1, 85),
    Among::new("snjog", -1, 122),
    Among::new("šnjog", -1, 86),
    Among::new("kog", -1, 95),
    Among::new("skog", 827, 1),
    Among::new("škog", 827, 2),
    Among::new("elog", -1, 83),
    Among::new("nog", -1, 13),
    Among::new("cinog", 831, 137),
    Among::new("činog", 831, 89),
    Among::new("osog", -1, 123),
    Among::new("atog", -1, 120),
    Among::new("evitog", -1, 92),
    Among::new("ovitog", -1, 93),
    Among::new("astog", -1, 94),
    Among::new("avog", -1, 77),
    Among::new("evog", -1, 78),
    Among::new("ivog", -1, 79),
    Among::new("ovog", -1, 80),
    Among::new("aćog", -1, 14),
    Among::new("ećog", -1, 15),
    Among::new("ućog", -1, 16),
    Among::new("ošog", -1, 91),
    Among::new("ah", -1, 104),
    Among::new("acah", 847, 128),
    Among::new("astajah", 847, 106),
    Among::new("istajah", 847, 107),
    Among::new("ostajah", 847, 108),
    Among::new("injah", 847, 114),
    Among::new("irah", 847, 100),
    Among::new("urah", 847, 105),
    Among::new("tah", 847, 113),
    Among::new("avah", 847, 97),
    Among::new("evah", 847, 96),
    Among::new("ivah", 847, 98),
    Among::new("ovah", 847, 76),
    Among::new("uvah", 847, 99),
    Among::new("ačah", 847, 102),
    Among::new("ih", -1, 116),
    Among::new("acih", 862, 124),
    Among::new("ecih", 862, 125),
    Among::new("ucih", 862, 126),
    Among::new("lucih", 865, 121),
    Among::new("anjijih", 862, 84),
    Among::new("enjijih", 862, 85),
    Among::new("snjijih", 862, 122),
    Among::new("šnjijih", 862, 86),
    Among::new("kijih", 862, 95),
    Among::new("skijih", 871, 1),
    Among::new("škijih", 871, 2),
    Among::new("elijih", 862, 83),
    Among::new("nijih", 862, 13),
    Among::new("osijih", 862, 123),
    Among::new("atijih", 862, 120),
    Among::new("evitijih", 862, 92),
    Among::new("ovitijih", 862, 93),
    Among::new("astijih", 862, 94),
    Among::new("avijih", 862, 77),
    Among::new("evijih", 862, 78),
    Among::new("ivijih", 862, 79),
    Among::new("ovijih", 862, 80),
    Among::new("ošijih", 862, 91),
    Among::new("anjih", 862, 84),
    Among::new("enjih", 862, 85),
    Among::new("snjih", 862, 122),
    Among::new("šnjih", 862, 86),
    Among::new("kih", 862, 95),
    Among::new("skih", 890, 1),
    Among::new("ških", 890, 2),
    Among::new("elih", 862, 83),
    Among::new("nih", 862, 13),
    Among::new("cinih", 894, 137),
    Among::new("činih", 894, 89),
    Among::new("osih", 862, 123),
    Among::new("rosih", 897, 127),
    Among::new("atih", 862, 120),
    Among::new("jetih", 862, 118),
    Among::new("evitih", 862, 92),
    Among::new("ovitih", 862, 93),
    Among::new("astih", 862, 94),
    Among::new("avih", 862, 77),
    Among::new("evih", 862, 78),
    Among::new("ivih", 862, 79),
    Among::new("ovih", 862, 80),
    Among::new("aćih", 862, 14),
    Among::new("ećih", 862, 15),
    Among::new("ućih", 862, 16),
    Among::new("ačih", 862, 101),
    Among::new("lučih", 862, 117),
    Among::new("oših", 862, 91),
    Among::new("roših", 913, 90),
    Among::new("astadoh", -1, 110),
    Among::new("istadoh", -1, 111),
    Among::new("ostadoh", -1, 112),
    Among::new("acuh", -1, 124),
    Among::new("ecuh", -1, 125),
    Among::new("ucuh", -1, 126),
    Among::new("aćuh", -1, 14),
    Among::new("ećuh", -1, 15),
    Among::new("ućuh", -1, 16),
    Among::new("aci", -1, 124),
    Among::new("aceci", -1, 124),
    Among::new("ieci", -1, 162),
    Among::new("ajuci", -1, 161),
    Among::new("irajuci", 927, 155),
    Among::new("urajuci", 927, 156),
    Among::new("astajuci", 927, 138),
    Among::new("istajuci", 927, 139),
    Among::new("ostajuci", 927, 140),
    Among::new("avajuci", 927, 144),
    Among::new("evajuci", 927, 145),
    Among::new("ivajuci", 927, 146),
    Among::new("uvajuci", 927, 147),
    Among::new("ujuci", -1, 157),
    Among::new("lucujuci", 937, 121),
    Among::new("irujuci", 937, 155),
    Among::new("luci", -1, 121),
    Among::new("nuci", -1, 164),
    Among::new("etuci", -1, 153),
    Among::new("astuci", -1, 136),
    Among::new("gi", -1, 20),
    Among::new("ugi", 944, 18),
    Among::new("aji", -1, 109),
    Among::new("caji", 946, 26),
    Among::new("laji", 946, 30),
    Among::new("raji", 946, 31),
    Among::new("ćaji", 946, 28),
    Among::new("čaji", 946, 27),
    Among::new("đaji", 946, 29),
    Among::new("biji", -1, 32),
    Among::new("ciji", -1, 33),
    Among::new("diji", -1, 34),
    Among::new("fiji", -1, 40),
    Among::new("giji", -1, 39),
    Among::new("anjiji", -1, 84),
    Among::new("enjiji", -1, 85),
    Among::new("snjiji", -1, 122),
    Among::new("šnjiji", -1, 86),
    Among::new("kiji", -1, 95),
    Among::new("skiji", 962, 1),
    Among::new("škiji", 962, 2),
    Among::new("liji", -1, 35),
    Among::new("eliji", 965, 83),
    Among::new("miji", -1, 37),
    Among::new("niji", -1, 13),
    Among::new("ganiji", 968, 9),
    Among::new("maniji", 968, 6),
    Among::new("paniji", 968, 7),
    Among::new("raniji", 968, 8),
    Among::new("taniji", 968, 5),
    Among::new("piji", -1, 41),
    Among::new("riji", -1, 42),
    Among::new("siji", -1, 43),
    Among::new("osiji", 976, 123),
    Among::new("tiji", -1, 44),
    Among::new("atiji", 978, 120),
    Among::new("evitiji", 978, 92),
    Among::new("ovitiji", 978, 93),
    Among::new("astiji", 978, 94),
    Among::new("aviji", -1, 77),
    Among::new("eviji", -1, 78),
    Among::new("iviji", -1, 79),
    Among::new("oviji", -1, 80),
    Among::new("ziji", -1, 45),
    Among::new("ošiji", -1, 91),
    Among::new("žiji", -1, 38),
    Among::new("anji", -1, 84),
    Among::new("enji", -1, 85),
    Among::new("snji", -1, 122),
    Among::new("šnji", -1, 86),
    Among::new("ki", -1, 95),
    Among::new("ski", 994, 1),
    Among::new("ški", 994, 2),
    Among::new("ali", -1, 104),
    Among::new("acali", 997, 128),
    Among::new("astajali", 997, 106),
    Among::new("istajali", 997, 107),
    Among::new("ostajali", 997, 108),
    Among::new("ijali", 997, 47),
    Among::new("injali", 997, 114),
    Among::new("nali", 997, 46),
    Among::new("irali", 997, 100),
    Among::new("urali", 997, 105),
    Among::new("tali", 997, 113),
    Among::new("astali", 1007, 110),
    Among::new("istali", 1007, 111),
    Among::new("ostali", 1007, 112),
    Among::new("avali", 997, 97),
    Among::new("evali", 997, 96),
    Among::new("ivali", 997, 98),
    Among::new("ovali", 997, 76),
    Among::new("uvali", 997, 99),
    Among::new("ačali", 997, 102),
    Among::new("eli", -1, 83),
    Among::new("ili", -1, 116),
    Among::new("acili", 1018, 124),
    Among::new("lucili", 1018, 121),
    Among::new("nili", 1018, 103),
    Among::new("rosili", 1018, 127),
    Among::new("jetili", 1018, 118),
    Among::new("ozili", 1018, 48),
    Among::new("ačili", 1018, 101),
    Among::new("lučili", 1018, 117),
    Among::new("rošili", 1018, 90),
    Among::new("oli", -1, 50),
    Among::new("asli", -1, 115),
    Among::new("nuli", -1, 13),
    Among::new("rami", -1, 52),
    Among::new("lemi", -1, 51),
    Among::new("ni", -1, 13),
    Among::new("ani", 1033, 10),
    Among::new("acani", 1034, 128),
    Among::new("urani", 1034, 105),
    Among::new("tani", 1034, 113),
    Among::new("avani", 1034, 97),
    Among::new("evani", 1034, 96),
    Among::new("ivani", 1034, 98),
    Among::new("uvani", 1034, 99),
    Among::new("ačani", 1034, 102),
    Among::new("aceni", 1033, 124),
    Among::new("luceni", 1033, 121),
    Among::new("ačeni", 1033, 101),
    Among::new("lučeni", 1033, 117),
    Among::new("ini", 1033, 11),
    Among::new("cini", 1047, 137),
    Among::new("čini", 1047, 89),
    Among::new("oni", 1033, 12),
    Among::new("ari", -1, 53),
    Among::new("dri", -1, 54),
    Among::new("eri", -1, 55),
    Among::new("ori", -1, 56),
    Among::new("basi", -1, 135),
    Among::new("gasi", -1, 131),
    Among::new("jasi", -1, 129),
    Among::new("kasi", -1, 133),
    Among::new("nasi", -1, 132),
    Among::new("tasi", -1, 130),
    Among::new("vasi", -1, 134),
    Among::new("esi", -1, 152),
    Among::new("isi", -1, 154),
    Among::new("osi", -1, 123),
    Among::new("avsi", -1, 161),
    Among::new("acavsi", 1065, 128),
    Among::new("iravsi", 1065, 155),
    Among::new("tavsi", 1065, 160),
    Among::new("etavsi", 1068, 153),
    Among::new("astavsi", 1068, 141),
    Among::new("istavsi", 1068, 142),
    Among::new("ostavsi", 1068, 143),
    Among::new("ivsi", -1, 162),
    Among::new("nivsi", 1073, 158),
    Among::new("rosivsi", 1073, 127),
    Among::new("nuvsi", -1, 164),
    Among::new("ati", -1, 104),
    Among::new("acati", 1077, 128),
    Among::new("astajati", 1077, 106),
    Among::new("istajati", 1077, 107),
    Among::new("ostajati", 1077, 108),
    Among::new("injati", 1077, 114),
    Among::new("ikati", 1077, 68),
    Among::new("lati", 1077, 69),
    Among::new("irati", 1077, 100),
    Among::new("urati", 1077, 105),
    Among::new("tati", 1077, 113),
    Among::new("astati", 1087, 110),
    Among::new("istati", 1087, 111),
    Among::new("ostati", 1087, 112),
    Among::new("avati", 1077, 97),
    Among::new("evati", 1077, 96),
    Among::new("ivati", 1077, 98),
    Among::new("ovati", 1077, 76),
    Among::new("uvati", 1077, 99),
    Among::new("ačati", 1077, 102),
    Among::new("eti", -1, 70),
    Among::new("iti", -1, 116),
    Among::new("aciti", 1098, 124),
    Among::new("luciti", 1098, 121),
    Among::new("niti", 1098, 103),
    Among::new("rositi", 1098, 127),
    Among::new("jetiti", 1098, 118),
    Among::new("eviti", 1098, 92),
    Among::new("oviti", 1098, 93),
    Among::new("ačiti", 1098, 101),
    Among::new("lučiti", 1098, 117),
    Among::new("rošiti", 1098, 90),
    Among::new("asti", -1, 94),
    Among::new("esti", -1, 71),
    Among::new("isti", -1, 72),
    Among::new("ksti", -1, 73),
    Among::new("osti", -1, 74),
    Among::new("nuti", -1, 13),
    Among::new("avi", -1, 77),
    Among::new("evi", -1, 78),
    Among::new("ajevi", 1116, 109),
    Among::new("cajevi", 1117, 26),
    Among::new("lajevi", 1117, 30),
    Among::new("rajevi", 1117, 31),
    Among::new("ćajevi", 1117, 28),
    Among::new("čajevi", 1117, 27),
    Among::new("đajevi", 1117, 29),
    Among::new("ivi", -1, 79),
    Among::new("ovi", -1, 80),
    Among::new("govi", 1125, 20),
    Among::new("ugovi", 1126, 17),
    Among::new("lovi", 1125, 82),
    Among::new("olovi", 1128, 49),
    Among::new("movi", 1125, 81),
    Among::new("onovi", 1125, 12),
    Among::new("ieći", -1, 116),
    Among::new("ačeći", -1, 101),
    Among::new("ajući", -1, 104),
    Among::new("irajući", 1134, 100),
    Among::new("urajući", 1134, 105),
    Among::new("astajući", 1134, 106),
    Among::new("istajući", 1134, 107),
    Among::new("ostajući", 1134, 108),
    Among::new("avajući", 1134, 97),
    Among::new("evajući", 1134, 96),
    Among::new("ivajući", 1134, 98),
    Among::new("uvajući", 1134, 99),
    Among::new("ujući", -1, 25),
    Among::new("irujući", 1144, 100),
    Among::new("lučujući", 1144, 117),
    Among::new("nući", -1, 13),
    Among::new("etući", -1, 70),
    Among::new("astući", -1, 115),
    Among::new("ači", -1, 101),
    Among::new("luči", -1, 117),
    Among::new("baši", -1, 63),
    Among::new("gaši", -1, 64),
    Among::new("jaši", -1, 61),
    Among::new("kaši", -1, 62),
    Among::new("naši", -1, 60),
    Among::new("taši", -1, 59),
    Among::new("vaši", -1, 65),
    Among::new("eši", -1, 66),
    Among::new("iši", -1, 67),
    Among::new("oši", -1, 91),
    Among::new("avši", -1, 104),
    Among::new("iravši", 1162, 100),
    Among::new("tavši", 1162, 113),
    Among::new("etavši", 1164, 70),
    Among::new("astavši", 1164, 110),
    Among::new("istavši", 1164, 111),
    Among::new("ostavši", 1164, 112),
    Among::new("ačavši", 1162, 102),
    Among::new("ivši", -1, 116),
    Among::new("nivši", 1170, 103),
    Among::new("rošivši", 1170, 90),
    Among::new("nuvši", -1, 13),
    Among::new("aj", -1, 104),
    Among::new("uraj", 1174, 105),
    Among::new("taj", 1174, 113),
    Among::new("avaj", 1174, 97),
    Among::new("evaj", 1174, 96),
    Among::new("ivaj", 1174, 98),
    Among::new("uvaj", 1174, 99),
    Among::new("ij", -1, 116),
    Among::new("acoj", -1, 124),
    Among::new("ecoj", -1, 125),
    Among::new("ucoj", -1, 126),
    Among::new("anjijoj", -1, 84),
    Among::new("enjijoj", -1, 85),
    Among::new("snjijoj", -1, 122),
    Among::new("šnjijoj", -1, 86),
    Among::new("kijoj", -1, 95),
    Among::new("skijoj", 1189, 1),
    Among::new("škijoj", 1189, 2),
    Among::new("elijoj", -1, 83),
    Among::new("nijoj", -1, 13),
    Among::new("osijoj", -1, 123),
    Among::new("evitijoj", -1, 92),
    Among::new("ovitijoj", -1, 93),
    Among::new("astijoj", -1, 94),
    Among::new("avijoj", -1, 77),
    Among::new("evijoj", -1, 78),
    Among::new("ivijoj", -1, 79),
    Among::new("ovijoj", -1, 80),
    Among::new("ošijoj", -1, 91),
    Among::new("anjoj", -1, 84),
    Among::new("enjoj", -1, 85),
    Among::new("snjoj", -1, 122),
    Among::new("šnjoj", -1, 86),
    Among::new("koj", -1, 95),
    Among::new("skoj", 1207, 1),
    Among::new("škoj", 1207, 2),
    Among::new("aloj", -1, 104),
    Among::new("eloj", -1, 83),
    Among::new("noj", -1, 13),
    Among::new("cinoj", 1212, 137),
    Among::new("činoj", 1212, 89),
    Among::new("osoj", -1, 123),
    Among::new("atoj", -1, 120),
    Among::new("evitoj", -1, 92),
    Among::new("ovitoj", -1, 93),
    Among::new("astoj", -1, 94),
    Among::new("avoj", -1, 77),
    Among::new("evoj", -1, 78),
    Among::new("ivoj", -1, 79),
    Among::new("ovoj", -1, 80),
    Among::new("aćoj", -1, 14),
    Among::new("ećoj", -1, 15),
    Among::new("ućoj", -1, 16),
    Among::new("ošoj", -1, 91),
    Among::new("lucuj", -1, 121),
    Among::new("iruj", -1, 100),
    Among::new("lučuj", -1, 117),
    Among::new("al", -1, 104),
    Among::new("iral", 1231, 100),
    Among::new("ural", 1231, 105),
    Among::new("el", -1, 119),
    Among::new("il", -1, 116),
    Among::new("am", -1, 104),
    Among::new("acam", 1236, 128),
    Among::new("iram", 1236, 100),
    Among::new("uram", 1236, 105),
    Among::new("tam", 1236, 113),
    Among::new("avam", 1236, 97),
    Among::new("evam", 1236, 96),
    Among::new("ivam", 1236, 98),
    Among::new("uvam", 1236, 99),
    Among::new("ačam", 1236, 102),
    Among::new("em", -1, 119),
    Among::new("acem", 1246, 124),
    Among::new("ecem", 1246, 125),
    Among::new("ucem", 1246, 126),
    Among::new("astadem", 1246, 110),
    Among::new("istadem", 1246, 111),
    Among::new("ostadem", 1246, 112),
    Among::new("ajem", 1246, 104),
    Among::new("cajem", 1253, 26),
    Among::new("lajem", 1253, 30),
    Among::new("rajem", 1253, 31),
    Among::new("astajem", 1253, 106),
    Among::new("istajem", 1253, 107),
    Among::new("ostajem", 1253, 108),
    Among::new("ćajem", 1253, 28),
    Among::new("čajem", 1253, 27),
    Among::new("đajem", 1253, 29),
    Among::new("ijem", 1246, 116),
    Among::new("anjijem", 1263, 84),
    Among::new("enjijem", 1263, 85),
    Among::new("snjijem", 1263, 123),
    Among::new("šnjijem", 1263, 86),
    Among::new("kijem", 1263, 95),
    Among::new("skijem", 1268, 1),
    Among::new("škijem", 1268, 2),
    Among::new("lijem", 1263, 24),
    Among::new("elijem", 1271, 83),
    Among::new("nijem", 1263, 13),
    Among::new("rarijem", 1263, 21),
    Among::new("sijem", 1263, 23),
    Among::new("osijem", 1275, 123),
    Among::new("atijem", 1263, 120),
    Among::new("evitijem", 1263, 92),
    Among::new("ovitijem", 1263, 93),
    Among::new("otijem", 1263, 22),
    Among::new("astijem", 1263, 94),
    Among::new("avijem", 1263, 77),
    Among::new("evijem", 1263, 78),
    Among::new("ivijem", 1263, 79),
    Among::new("ovijem", 1263, 80),
    Among::new("ošijem", 1263, 91),
    Among::new("anjem", 1246, 84),
    Among::new("enjem", 1246, 85),
    Among::new("injem", 1246, 114),
    Among::new("snjem", 1246, 122),
    Among::new("šnjem", 1246, 86),
    Among::new("ujem", 1246, 25),
    Among::new("lucujem", 1292, 121),
    Among::new("irujem", 1292, 100),
    Among::new("lučujem", 1292, 117),
    Among::new("kem", 1246, 95),
    Among::new("skem", 1296, 1),
    Among::new("škem", 1296, 2),
    Among::new("elem", 1246, 83),
    Among::new("nem", 1246, 13),
    Among::new("anem", 1300, 10),
    Among::new("astanem", 1301, 110),
    Among::new("istanem", 1301, 111),
    Among::new("ostanem", 1301, 112),
    Among::new("enem", 1300, 87),
    Among::new("snem", 1300, 159),
    Among::new("šnem", 1300, 88),
    Among::new("basem", 1246, 135),
    Among::new("gasem", 1246, 131),
    Among::new("jasem", 1246, 129),
    Among::new("kasem", 1246, 133),
    Among::new("nasem", 1246, 132),
    Among::new("tasem", 1246, 130),
    Among::new("vasem", 1246, 134),
    Among::new("esem", 1246, 152),
    Among::new("isem", 1246, 154),
    Among::new("osem", 1246, 123),
    Among::new("atem", 1246, 120),
    Among::new("etem", 1246, 70),
    Among::new("evitem", 1246, 92),
    Among::new("ovitem", 1246, 93),
    Among::new("astem", 1246, 94),
    Among::new("istem", 1246, 151),
    Among::new("ištem", 1246, 75),
    Among::new("avem", 1246, 77),
    Among::new("evem", 1246, 78),
    Among::new("ivem", 1246, 79),
    Among::new("aćem", 1246, 14),
    Among::new("ećem", 1246, 15),
    Among::new("ućem", 1246, 16),
    Among::new("bašem", 1246, 63),
    Among::new("gašem", 1246, 64),
    Among::new("jašem", 1246, 61),
    Among::new("kašem", 1246, 62),
    Among::new("našem", 1246, 60),
    Among::new("tašem", 1246, 59),
    Among::new("vašem", 1246, 65),
    Among::new("ešem", 1246, 66),
    Among::new("išem", 1246, 67),
    Among::new("ošem", 1246, 91),
    Among::new("im", -1, 116),
    Among::new("acim", 1341, 124),
    Among::new("ecim", 1341, 125),
    Among::new("ucim", 1341, 126),
    Among::new("lucim", 1344, 121),
    Among::new("anjijim", 1341, 84),
    Among::new("enjijim", 1341, 85),
    Among::new("snjijim", 1341, 122),
    Among::new("šnjijim", 1341, 86),
    Among::new("kijim", 1341, 95),
    Among::new("skijim", 1350, 1),
    Among::new("škijim", 1350, 2),
    Among::new("elijim", 1341, 83),
    Among::new("nijim", 1341, 13),
    Among::new("osijim", 1341, 123),
    Among::new("atijim", 1341, 120),
    Among::new("evitijim", 1341, 92),
    Among::new("ovitijim", 1341, 93),
    Among::new("astijim", 1341, 94),
    Among::new("avijim", 1341, 77),
    Among::new("evijim", 1341, 78),
    Among::new("ivijim", 1341, 79),
    Among::new("ovijim", 1341, 80),
    Among::new("ošijim", 1341, 91),
    Among::new("anjim", 1341, 84),
    Among::new("enjim", 1341, 85),
    Among::new("snjim", 1341, 122),
    Among::new("šnjim", 1341, 86),
    Among::new("kim", 1341, 95),
    Among::new("skim", 1369, 1),
    Among::new("škim", 1369, 2),
    Among::new("elim", 1341, 83),
    Among::new("nim", 1341, 13),
    Among::new("cinim", 1373, 137),
    Among::new("činim", 1373, 89),
    Among::new("osim", 1341, 123),
    Among::new("rosim", 1376, 127),
    Among::new("atim", 1341, 120),
    Among::new("jetim", 1341, 118),
    Among::new("evitim", 1341, 92),
    Among::new("ovitim", 1341, 93),
    Among::new("astim", 1341, 94),
    Among::new("avim", 1341, 77),
    Among::new("evim", 1341, 78),
    Among::new("ivim", 1341, 79),
    Among::new("ovim", 1341, 80),
    Among::new("aćim", 1341, 14),
    Among::new("ećim", 1341, 15),
    Among::new("ućim", 1341, 16),
    Among::new("ačim", 1341, 101),
    Among::new("lučim", 1341, 117),
    Among::new("ošim", 1341, 91),
    Among::new("rošim", 1392, 90),
    Among::new("acom", -1, 124),
    Among::new("ecom", -1, 125),
    Among::new("ucom", -1, 126),
    Among::new("gom", -1, 20),
    Among::new("logom", 1397, 19),
    Among::new("ugom", 1397, 18),
    Among::new("bijom", -1, 32),
    Among::new("cijom", -1, 33),
    Among::new("dijom", -1, 34),
    Among::new("fijom", -1, 40),
    Among::new("gijom", -1, 39),
    Among::new("lijom", -1, 35),
    Among::new("mijom", -1, 37),
    Among::new("nijom", -1, 36),
    Among::new("ganijom", 1407, 9),
    Among::new("manijom", 1407, 6),
    Among::new("panijom", 1407, 7),
    Among::new("ranijom", 1407, 8),
    Among::new("tanijom", 1407, 5),
    Among::new("pijom", -1, 41),
    Among::new("rijom", -1, 42),
    Among::new("sijom", -1, 43),
    Among::new("tijom", -1, 44),
    Among::new("zijom", -1, 45),
    Among::new("žijom", -1, 38),
    Among::new("anjom", -1, 84),
    Among::new("enjom", -1, 85),
    Among::new("snjom", -1, 122),
    Among::new("šnjom", -1, 86),
    Among::new("kom", -1, 95),
    Among::new("skom", 1423, 1),
    Among::new("škom", 1423, 2),
    Among::new("alom", -1, 104),
    Among::new("ijalom", 1426, 47),
    Among::new("nalom", 1426, 46),
    Among::new("elom", -1, 83),
    Among::new("ilom", -1, 116),
    Among::new("ozilom", 1430, 48),
    Among::new("olom", -1, 50),
    Among::new("ramom", -1, 52),
    Among::new("lemom", -1, 51),
    Among::new("nom", -1, 13),
    Among::new("anom", 1435, 10),
    Among::new("inom", 1435, 11),
    Among::new("cinom", 1437, 137),
    Among::new("aninom", 1437, 10),
    Among::new("činom", 1437, 89),
    Among::new("onom", 1435, 12),
    Among::new("arom", -1, 53),
    Among::new("drom", -1, 54),
    Among::new("erom", -1, 55),
    Among::new("orom", -1, 56),
    Among::new("basom", -1, 135),
    Among::new("gasom", -1, 131),
    Among::new("jasom", -1, 129),
    Among::new("kasom", -1, 133),
    Among::new("nasom", -1, 132),
    Among::new("tasom", -1, 130),
    Among::new("vasom", -1, 134),
    Among::new("esom", -1, 57),
    Among::new("isom", -1, 58),
    Among::new("osom", -1, 123),
    Among::new("atom", -1, 120),
    Among::new("ikatom", 1456, 68),
    Among::new("latom", 1456, 69),
    Among::new("etom", -1, 70),
    Among::new("evitom", -1, 92),
    Among::new("ovitom", -1, 93),
    Among::new("astom", -1, 94),
    Among::new("estom", -1, 71),
    Among::new("istom", -1, 72),
    Among::new("kstom", -1, 73),
    Among::new("ostom", -1, 74),
    Among::new("avom", -1, 77),
    Among::new("evom", -1, 78),
    Among::new("ivom", -1, 79),
    Among::new("ovom", -1, 80),
    Among::new("lovom", 1470, 82),
    Among::new("movom", 1470, 81),
    Among::new("stvom", -1, 3),
    Among::new("štvom", -1, 4),
    Among::new("aćom", -1, 14),
    Among::new("ećom", -1, 15),
    Among::new("ućom", -1, 16),
    Among::new("bašom", -1, 63),
    Among::new("gašom", -1, 64),
    Among::new("jašom", -1, 61),
    Among::new("kašom", -1, 62),
    Among::new("našom", -1, 60),
    Among::new("tašom", -1, 59),
    Among::new("vašom", -1, 65),
    Among::new("ešom", -1, 66),
    Among::new("išom", -1, 67),
    Among::new("ošom", -1, 91),
    Among::new("an", -1, 104),
    Among::new("acan", 1488, 128),
    Among::new("iran", 1488, 100),
    Among::new("uran", 1488, 105),
    Among::new("tan", 1488, 113),
    Among::new("avan", 1488, 97),
    Among::new("evan", 1488, 96),
    Among::new("ivan", 1488, 98),
    Among::new("uvan", 1488, 99),
    Among::new("ačan", 1488, 102),
    Among::new("acen", -1, 124),
    Among::new("lucen", -1, 121),
    Among::new("ačen", -1, 101),
    Among::new("lučen", -1, 117),
    Among::new("anin", -1, 10),
    Among::new("ao", -1, 104),
    Among::new("acao", 1503, 128),
    Among::new("astajao", 1503, 106),
    Among::new("istajao", 1503, 107),
    Among::new("ostajao", 1503, 108),
    Among::new("injao", 1503, 114),
    Among::new("irao", 1503, 100),
    Among::new("urao", 1503, 105),
    Among::new("tao", 1503, 113),
    Among::new("astao", 1511, 110),
    Among::new("istao", 1511, 111),
    Among::new("ostao", 1511, 112),
    Among::new("avao", 1503, 97),
    Among::new("evao", 1503, 96),
    Among::new("ivao", 1503, 98),
    Among::new("ovao", 1503, 76),
    Among::new("uvao", 1503, 99),
    Among::new("ačao", 1503, 102),
    Among::new("go", -1, 20),
    Among::new("ugo", 1521, 18),
    Among::new("io", -1, 116),
    Among::new("acio", 1523, 124),
    Among::new("lucio", 1523, 121),
    Among::new("lio", 1523, 24),
    Among::new("nio", 1523, 103),
    Among::new("rario", 1523, 21),
    Among::new("sio", 1523, 23),
    Among::new("rosio", 1529, 127),
    Among::new("jetio", 1523, 118),
    Among::new("otio", 1523, 22),
    Among::new("ačio", 1523, 101),
    Among::new("lučio", 1523, 117),
    Among::new("rošio", 1523, 90),
    Among::new("bijo", -1, 32),
    Among::new("cijo", -1, 33),
    Among::new("dijo", -1, 34),
    Among::new("fijo", -1, 40),
    Among::new("gijo", -1, 39),
    Among::new("lijo", -1, 35),
    Among::new("mijo", -1, 37),
    Among::new("nijo", -1, 36),
    Among::new("pijo", -1, 41),
    Among::new("rijo", -1, 42),
    Among::new("sijo", -1, 43),
    Among::new("tijo", -1, 44),
    Among::new("zijo", -1, 45),
    Among::new("žijo", -1, 38),
    Among::new("anjo", -1, 84),
    Among::new("enjo", -1, 85),
    Among::new("snjo", -1, 122),
    Among::new("šnjo", -1, 86),
    Among::new("ko", -1, 95),
    Among::new("sko", 1554, 1),
    Among::new("ško", 1554, 2),
    Among::new("alo", -1, 104),
    Among::new("acalo", 1557, 128),
    Among::new("astajalo", 1557, 106),
    Among::new("istajalo", 1557, 107),
    Among::new("ostajalo", 1557, 108),
    Among::new("ijalo", 1557, 47),
    Among::new("injalo", 1557, 114),
    Among::new("nalo", 1557, 46),
    Among::new("iralo", 1557, 100),
    Among::new("uralo", 1557, 105),
    Among::new("talo", 1557, 113),
    Among::new("astalo", 1567, 110),
    Among::new("istalo", 1567, 111),
    Among::new("ostalo", 1567, 112),
    Among::new("avalo", 1557, 97),
    Among::new("evalo", 1557, 96),
    Among::new("ivalo", 1557, 98),
    Among::new("ovalo", 1557, 76),
    Among::new("uvalo", 1557, 99),
    Among::new("ačalo", 1557, 102),
    Among::new("elo", -1, 83),
    Among::new("ilo", -1, 116),
    Among::new("acilo", 1578, 124),
    Among::new("lucilo", 1578, 121),
    Among::new("nilo", 1578, 103),
    Among::new("rosilo", 1578, 127),
    Among::new("jetilo", 1578, 118),
    Among::new("ačilo", 1578, 101),
    Among::new("lučilo", 1578, 117),
    Among::new("rošilo", 1578, 90),
    Among::new("aslo", -1, 115),
    Among::new("nulo", -1, 13),
    Among::new("amo", -1, 104),
    Among::new("acamo", 1589, 128),
    Among::new("ramo", 1589, 52),
    Among::new("iramo", 1591, 100),
    Among::new("uramo", 1591, 105),
    Among::new("tamo", 1589, 113),
    Among::new("avamo", 1589, 97),
    Among::new("evamo", 1589, 96),
    Among::new("ivamo", 1589, 98),
    Among::new("uvamo", 1589, 99),
    Among::new("ačamo", 1589, 102),
    Among::new("emo", -1, 119),
    Among::new("astademo", 1600, 110),
    Among::new("istademo", 1600, 111),
    Among::new("ostademo", 1600, 112),
    Among::new("astajemo", 1600, 106),
    Among::new("istajemo", 1600, 107),
    Among::new("ostajemo", 1600, 108),
    Among::new("ijemo", 1600, 116),
    Among::new("injemo", 1600, 114),
    Among::new("ujemo", 1600, 25),
    Among::new("lucujemo", 1609, 121),
    Among::new("irujemo", 1609, 100),
    Among::new("lučujemo", 1609, 117),
    Among::new("lemo", 1600, 51),
    Among::new("nemo", 1600, 13),
    Among::new("astanemo", 1614, 110),
    Among::new("istanemo", 1614, 111),
    Among::new("ostanemo", 1614, 112),
    Among::new("etemo", 1600, 70),
    Among::new("astemo", 1600, 115),
    Among::new("imo", -1, 116),
    Among::new("acimo", 1620, 124),
    Among::new("lucimo", 1620, 121),
    Among::new("nimo", 1620, 13),
    Among::new("astanimo", 1623, 110),
    Among::new("istanimo", 1623, 111),
    Among::new("ostanimo", 1623, 112),
    Among::new("rosimo", 1620, 127),
    Among::new("etimo", 1620, 70),
    Among::new("jetimo", 1628, 118),
    Among::new("astimo", 1620, 115),
    Among::new("ačimo", 1620, 101),
    Among::new("lučimo", 1620, 117),
    Among::new("rošimo", 1620, 90),
    Among::new("ajmo", -1, 104),
    Among::new("urajmo", 1634, 105),
    Among::new("tajmo", 1634, 113),
    Among::new("astajmo", 1636, 106),
    Among::new("istajmo", 1636, 107),
    Among::new("ostajmo", 1636, 108),
    Among::new("avajmo", 1634, 97),
    Among::new("evajmo", 1634, 96),
    Among::new("ivajmo", 1634, 98),
    Among::new("uvajmo", 1634, 99),
    Among::new("ijmo", -1, 116),
    Among::new("ujmo", -1, 25),
    Among::new("lucujmo", 1645, 121),
    Among::new("irujmo", 1645, 100),
    Among::new("lučujmo", 1645, 117),
    Among::new("asmo", -1, 104),
    Among::new("acasmo", 1649, 128),
    Among::new("astajasmo", 1649, 106),
    Among::new("istajasmo", 1649, 107),
    Among::new("ostajasmo", 1649, 108),
    Among::new("injasmo", 1649, 114),
    Among::new("irasmo", 1649, 100),
    Among::new("urasmo", 1649, 105),
    Among::new("tasmo", 1649, 113),
    Among::new("avasmo", 1649, 97),
    Among::new("evasmo", 1649, 96),
    Among::new("ivasmo", 1649, 98),
    Among::new("ovasmo", 1649, 76),
    Among::new("uvasmo", 1649, 99),
    Among::new("ačasmo", 1649, 102),
    Among::new("ismo", -1, 116),
    Among::new("acismo", 1664, 124),
    Among::new("lucismo", 1664, 121),
    Among::new("nismo", 1664, 103),
    Among::new("rosismo", 1664, 127),
    Among::new("jetismo", 1664, 118),
    Among::new("ačismo", 1664, 101),
    Among::new("lučismo", 1664, 117),
    Among::new("rošismo", 1664, 90),
    Among::new("astadosmo", -1, 110),
    Among::new("istadosmo", -1, 111),
    Among::new("ostadosmo", -1, 112),
    Among::new("nusmo", -1, 13),
    Among::new("no", -1, 13),
    Among::new("ano", 1677, 104),
    Among::new("acano", 1678, 128),
    Among::new("urano", 1678, 105),
    Among::new("tano", 1678, 113),
    Among::new("avano", 1678, 97),
    Among::new("evano", 1678, 96),
    Among::new("ivano", 1678, 98),
    Among::new("uvano", 1678, 99),
    Among::new("ačano", 1678, 102),
    Among::new("aceno", 1677, 124),
    Among::new("luceno", 1677, 121),
    Among::new("ačeno", 1677, 101),
    Among::new("lučeno", 1677, 117),
    Among::new("ino", 1677, 11),
    Among::new("cino", 1691, 137),
    Among::new("čino", 1691, 89),
    Among::new("ato", -1, 120),
    Among::new("ikato", 1694, 68),
    Among::new("lato", 1694, 69),
    Among::new("eto", -1, 70),
    Among::new("evito", -1, 92),
    Among::new("ovito", -1, 93),
    Among::new("asto", -1, 94),
    Among::new("esto", -1, 71),
    Among::new("isto", -1, 72),
    Among::new("ksto", -1, 73),
    Among::new("osto", -1, 74),
    Among::new("nuto", -1, 13),
    Among::new("nuo", -1, 13),
    Among::new("avo", -1, 77),
    Among::new("evo", -1, 78),
    Among::new("ivo", -1, 79),
    Among::new("ovo", -1, 80),
    Among::new("stvo", -1, 3),
    Among::new("štvo", -1, 4),
    Among::new("as", -1, 161),
    Among::new("acas", 1713, 128),
    Among::new("iras", 1713, 155),
    Among::new("uras", 1713, 156),
    Among::new("tas", 1713, 160),
    Among::new("avas", 1713, 144),
    Among::new("evas", 1713, 145),
    Among::new("ivas", 1713, 146),
    Among::new("uvas", 1713, 147),
    Among::new("es", -1, 163),
    Among::new("astades", 1722, 141),
    Among::new("istades", 1722, 142),
    Among::new("ostades", 1722, 143),
    Among::new("astajes", 1722, 138),
    Among::new("istajes", 1722, 139),
    Among::new("ostajes", 1722, 140),
    Among::new("ijes", 1722, 162),
    Among::new("injes", 1722, 150),
    Among::new("ujes", 1722, 157),
    Among::new("lucujes", 1731, 121),
    Among::new("irujes", 1731, 155),
    Among::new("nes", 1722, 164),
    Among::new("astanes", 1734, 141),
    Among::new("istanes", 1734, 142),
    Among::new("ostanes", 1734, 143),
    Among::new("etes", 1722, 153),
    Among::new("astes", 1722, 136),
    Among::new("is", -1, 162),
    Among::new("acis", 1740, 124),
    Among::new("lucis", 1740, 121),
    Among::new("nis", 1740, 158),
    Among::new("rosis", 1740, 127),
    Among::new("jetis", 1740, 149),
    Among::new("at", -1, 104),
    Among::new("acat", 1746, 128),
    Among::new("astajat", 1746, 106),
    Among::new("istajat", 1746, 107),
    Among::new("ostajat", 1746, 108),
    Among::new("injat", 1746, 114),
    Among::new("irat", 1746, 100),
    Among::new("urat", 1746, 105),
    Among::new("tat", 1746, 113),
    Among::new("astat", 1754, 110),
    Among::new("istat", 1754, 111),
    Among::new("ostat", 1754, 112),
    Among::new("avat", 1746, 97),
    Among::new("evat", 1746, 96),
    Among::new("ivat", 1746, 98),
    Among::new("irivat", 1760, 100),
    Among::new("ovat", 1746, 76),
    Among::new("uvat", 1746, 99),
    Among::new("ačat", 1746, 102),
    Among::new("it", -1, 116),
    Among::new("acit", 1765, 124),
    Among::new("lucit", 1765, 121),
    Among::new("rosit", 1765, 127),
    Among::new("jetit", 1765, 118),
    Among::new("ačit", 1765, 101),
    Among::new("lučit", 1765, 117),
    Among::new("rošit", 1765, 90),
    Among::new("nut", -1, 13),
    Among::new("astadu", -1, 110),
    Among::new("istadu", -1, 111),
    Among::new("ostadu", -1, 112),
    Among::new("gu", -1, 20),
    Among::new("logu", 1777, 19),
    Among::new("ugu", 1777, 18),
    Among::new("ahu", -1, 104),
    Among::new("acahu", 1780, 128),
    Among::new("astajahu", 1780, 106),
    Among::new("istajahu", 1780, 107),
    Among::new("ostajahu", 1780, 108),
    Among::new("injahu", 1780, 114),
    Among::new("irahu", 1780, 100),
    Among::new("urahu", 1780, 105),
    Among::new("avahu", 1780, 97),
    Among::new("evahu", 1780, 96),
    Among::new("ivahu", 1780, 98),
    Among::new("ovahu", 1780, 76),
    Among::new("uvahu", 1780, 99),
    Among::new("ačahu", 1780, 102),
    Among::new("aju", -1, 104),
    Among::new("caju", 1794, 26),
    Among::new("acaju", 1795, 128),
    Among::new("laju", 1794, 30),
    Among::new("raju", 1794, 31),
    Among::new("iraju", 1798, 100),
    Among::new("uraju", 1798, 105),
    Among::new("taju", 1794, 113),
    Among::new("astaju", 1801, 106),
    Among::new("istaju", 1801, 107),
    Among::new("ostaju", 1801, 108),
    Among::new("avaju", 1794, 97),
    Among::new("evaju", 1794, 96),
    Among::new("ivaju", 1794, 98),
    Among::new("uvaju", 1794, 99),
    Among::new("ćaju", 1794, 28),
    Among::new("čaju", 1794, 27),
    Among::new("ačaju", 1810, 102),
    Among::new("đaju", 1794, 29),
    Among::new("iju", -1, 116),
    Among::new("biju", 1813, 32),
    Among::new("ciju", 1813, 33),
    Among::new("diju", 1813, 34),
    Among::new("fiju", 1813, 40),
    Among::new("giju", 1813, 39),
    Among::new("anjiju", 1813, 84),
    Among::new("enjiju", 1813, 85),
    Among::new("snjiju", 1813, 122),
    Among::new("šnjiju", 1813, 86),
    Among::new("kiju", 1813, 95),
    Among::new("liju", 1813, 24),
    Among::new("eliju", 1824, 83),
    Among::new("miju", 1813, 37),
    Among::new("niju", 1813, 13),
    Among::new("ganiju", 1827, 9),
    Among::new("maniju", 1827, 6),
    Among::new("paniju", 1827, 7),
    Among::new("raniju", 1827, 8),
    Among::new("taniju", 1827, 5),
    Among::new("piju", 1813, 41),
    Among::new("riju", 1813, 42),
    Among::new("rariju", 1834, 21),
    Among::new("siju", 1813, 23),
    Among::new("osiju", 1836, 123),
    Among::new("tiju", 1813, 44),
    Among::new("atiju", 1838, 120),
    Among::new("otiju", 1838, 22),
    Among::new("aviju", 1813, 77),
    Among::new("eviju", 1813, 78),
    Among::new("iviju", 1813, 79),
    Among::new("oviju", 1813, 80),
    Among::new("ziju", 1813, 45),
    Among::new("ošiju", 1813, 91),
    Among::new("žiju", 1813, 38),
    Among::new("anju", -1, 84),
    Among::new("enju", -1, 85),
    Among::new("snju", -1, 122),
    Among::new("šnju", -1, 86),
    Among::new("uju", -1, 25),
    Among::new("lucuju", 1852, 121),
    Among::new("iruju", 1852, 100),
    Among::new("lučuju", 1852, 117),
    Among::new("ku", -1, 95),
    Among::new("sku", 1856, 1),
    Among::new("šku", 1856, 2),
    Among::new("alu", -1, 104),
    Among::new("ijalu", 1859, 47),
    Among::new("nalu", 1859, 46),
    Among::new("elu", -1, 83),
    Among::new("ilu", -1, 116),
    Among::new("ozilu", 1863, 48),
    Among::new("olu", -1, 50),
    Among::new("ramu", -1, 52),
    Among::new("acemu", -1, 124),
    Among::new("ecemu", -1, 125),
    Among::new("ucemu", -1, 126),
    Among::new("anjijemu", -1, 84),
    Among::new("enjijemu", -1, 85),
    Among::new("snjijemu", -1, 122),
    Among::new("šnjijemu", -1, 86),
    Among::new("kijemu", -1, 95),
    Among::new("skijemu", 1874, 1),
    Among::new("škijemu", 1874, 2),
    Among::new("elijemu", -1, 83),
    Among::new("nijemu", -1, 13),
    Among::new("osijemu", -1, 123),
    Among::new("atijemu", -1, 120),
    Among::new("evitijemu", -1, 92),
    Among::new("ovitijemu", -1, 93),
    Among::new("astijemu", -1, 94),
    Among::new("avijemu", -1, 77),
    Among::new("evijemu", -1, 78),
    Among::new("ivijemu", -1, 79),
    Among::new("ovijemu", -1, 80),
    Among::new("ošijemu", -1, 91),
    Among::new("anjemu", -1, 84),
    Among::new("enjemu", -1, 85),
    Among::new("snjemu", -1, 122),
    Among::new("šnjemu", -1, 86),
    Among::new("kemu", -1, 95),
    Among::new("skemu", 1893, 1),
    Among::new("škemu", 1893, 2),
    Among::new("lemu", -1, 51),
    Among::new("elemu", 1896, 83),
    Among::new("nemu", -1, 13),
    Among::new("anemu", 1898, 10),
    Among::new("enemu", 1898, 87),
    Among::new("snemu", 1898, 159),
    Among::new("šnemu", 1898, 88),
    Among::new("osemu", -1, 123),
    Among::new("atemu", -1, 120),
    Among::new("evitemu", -1, 92),
    Among::new("ovitemu", -1, 93),
    Among::new("astemu", -1, 94),
    Among::new("avemu", -1, 77),
    Among::new("evemu", -1, 78),
    Among::new("ivemu", -1, 79),
    Among::new("ovemu", -1, 80),
    Among::new("aćemu", -1, 14),
    Among::new("ećemu", -1, 15),
    Among::new("ućemu", -1, 16),
    Among::new("ošemu", -1, 91),
    Among::new("acomu", -1, 124),
    Among::new("ecomu", -1, 125),
    Among::new("ucomu", -1, 126),
    Among::new("anjomu", -1, 84),
    Among::new("enjomu", -1, 85),
    Among::new("snjomu", -1, 122),
    Among::new("šnjomu", -1, 86),
    Among::new("komu", -1, 95),
    Among::new("skomu", 1923, 1),
    Among::new("škomu", 1923, 2),
    Among::new("elomu", -1, 83),
    Among::new("nomu", -1, 13),
    Among::new("cinomu", 1927, 137),
    Among::new("činomu", 1927, 89),
    Among::new("osomu", -1, 123),
    Among::new("atomu", -1, 120),
    Among::new("evitomu", -1, 92),
    Among::new("ovitomu", -1, 93),
    Among::new("astomu", -1, 94),
    Among::new("avomu", -1, 77),
    Among::new("evomu", -1, 78),
    Among::new("ivomu", -1, 79),
    Among::new("ovomu", -1, 80),
    Among::new("aćomu", -1, 14),
    Among::new("ećomu", -1, 15),
    Among::new("ućomu", -1, 16),
    Among::new("ošomu", -1, 91),
    Among::new("nu", -1, 13),
    Among::new("anu", 1943, 10),
    Among::new("astanu", 1944, 110),
    Among::new("istanu", 1944, 111),
    Among::new("ostanu", 1944, 112),
    Among::new("inu", 1943, 11),
    Among::new("cinu", 1948, 137),
    Among::new("aninu", 1948, 10),
    Among::new("činu", 1948, 89),
    Among::new("onu", 1943, 12),
    Among::new("aru", -1, 53),
    Among::new("dru", -1, 54),
    Among::new("eru", -1, 55),
    Among::new("oru", -1, 56),
    Among::new("basu", -1, 135),
    Among::new("gasu", -1, 131),
    Among::new("jasu", -1, 129),
    Among::new("kasu", -1, 133),
    Among::new("nasu", -1, 132),
    Among::new("tasu", -1, 130),
    Among::new("vasu", -1, 134),
    Among::new("esu", -1, 57),
    Among::new("isu", -1, 58),
    Among::new("osu", -1, 123),
    Among::new("atu", -1, 120),
    Among::new("ikatu", 1967, 68),
    Among::new("latu", 1967, 69),
    Among::new("etu", -1, 70),
    Among::new("evitu", -1, 92),
    Among::new("ovitu", -1, 93),
    Among::new("astu", -1, 94),
    Among::new("estu", -1, 71),
    Among::new("istu", -1, 72),
    Among::new("kstu", -1, 73),
    Among::new("ostu", -1, 74),
    Among::new("ištu", -1, 75),
    Among::new("avu", -1, 77),
    Among::new("evu", -1, 78),
    Among::new("ivu", -1, 79),
    Among::new("ovu", -1, 80),
    Among::new("lovu", 1982, 82),
    Among::new("movu", 1982, 81),
    Among::new("stvu", -1, 3),
    Among::new("štvu", -1, 4),
    Among::new("bašu", -1, 63),
    Among::new("gašu", -1, 64),
    Among::new("jašu", -1, 61),
    Among::new("kašu", -1, 62),
    Among::new("našu", -1, 60),
    Among::new("tašu", -1, 59),
    Among::new("vašu", -1, 65),
    Among::new("ešu", -1, 66),
    Among::new("išu", -1, 67),
    Among::new("ošu", -1, 91),
    Among::new("avav", -1, 97),
    Among::new("evav", -1, 96),
    Among::new("ivav", -1, 98),
    Among::new("uvav", -1, 99),
    Among::new("kov", -1, 95),
    Among::new("aš", -1, 104),
    Among::new("iraš", 2002, 100),
    Among::new("uraš", 2002, 105),
    Among::new("taš", 2002, 113),
    Among::new("avaš", 2002, 97),
    Among::new("evaš", 2002, 96),
    Among::new("ivaš", 2002, 98),
    Among::new("uvaš", 2002, 99),
    Among::new("ačaš", 2002, 102),
    Among::new("eš", -1, 119),
    Among::new("astadeš", 2011, 110),
    Among::new("istadeš", 2011, 111),
    Among::new("ostadeš", 2011, 112),
    Among::new("astaješ", 2011, 106),
    Among::new("istaješ", 2011, 107),
    Among::new("ostaješ", 2011, 108),
    Among::new("iješ", 2011, 116),
    Among::new("inješ", 2011, 114),
    Among::new("uješ", 2011, 25),
    Among::new("iruješ", 2020, 100),
    Among::new("lučuješ", 2020, 117),
    Among::new("neš", 2011, 13),
    Among::new("astaneš", 2023, 110),
    Among::new("istaneš", 2023, 111),
    Among::new("ostaneš", 2023, 112),
    Among::new("eteš", 2011, 70),
    Among::new("asteš", 2011, 115),
    Among::new("iš", -1, 116),
    Among::new("niš", 2029, 103),
    Among::new("jetiš", 2029, 118),
    Among::new("ačiš", 2029, 101),
    Among::new("lučiš", 2029, 117),
    Among::new("rošiš", 2029, 90),
];

const A_3: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("oga", 0, 1),
    Among::new("ama", 0, 1),
    Among::new("ima", 0, 1),
    Among::new("ena", 0, 1),
    Among::new("e", -1, 1),
    Among::new("og", -1, 1),
    Among::new("anog", 6, 1),
    Among::new("enog", 6, 1),
    Among::new("anih", -1, 1),
    Among::new("enih", -1, 1),
    Among::new("i", -1, 1),
    Among::new("ani", 11, 1),
    Among::new("eni", 11, 1),
    Among::new("anoj", -1, 1),
    Among::new("enoj", -1, 1),
    Among::new("anim", -1, 1),
    Among::new("enim", -1, 1),
    Among::new("om", -1, 1),
    Among::new("enom", 18, 1),
    Among::new("o", -1, 1),
    Among::new("ano", 20, 1),
    Among::new("eno", 20, 1),
    Among::new("ost", -1, 1),
    Among::new("u", -1, 1),
    Among::new("enu", 24, 1),
];

const G_V: &[u8] = &[17, 65, 16];

const G_SA: &[u8] = &[65, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 128];

const G_CA: &[u8] = &[
    119, 95, 23, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 136, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 128, 0, 0, 0, 16,
];

const G_RG: &[u8] = &[1];

/// The Snowball Serbian stemmer, Lucene's
/// `org.tartarus.snowball.ext.SerbianStemmer`.
#[derive(Clone, Debug)]
pub struct SerbianStemmer {
    program: Program,
    i_p1: isize,
    b_no_diacritics: bool,
}

impl SerbianStemmer {
    /// Creates the stemmer, as `new SerbianStemmer()`.
    pub fn new() -> Self {
        SerbianStemmer {
            program: Program::new(),
            i_p1: 0,
            b_no_diacritics: false,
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
        self.r_cyr_to_lat();
        self.r_prelude();
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_step_1();
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.r_step_2() {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_step_3() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_2);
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

    /// Lucene's `r_R1`.
    fn r_r1(&mut self) -> bool {
        return self.i_p1 <= self.program.cursor();
    }

    /// Lucene's `r_Step_1`.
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
                self.program.slice_from("loga");
            }
            2 => {
                self.program.slice_from("peh");
            }
            3 => {
                self.program.slice_from("vojka");
            }
            4 => {
                self.program.slice_from("bojka");
            }
            5 => {
                self.program.slice_from("jak");
            }
            6 => {
                self.program.slice_from("čajni");
            }
            7 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("cajni");
            }
            8 => {
                self.program.slice_from("erni");
            }
            9 => {
                self.program.slice_from("larni");
            }
            10 => {
                self.program.slice_from("esni");
            }
            11 => {
                self.program.slice_from("anjca");
            }
            12 => {
                self.program.slice_from("ajca");
            }
            13 => {
                self.program.slice_from("ljca");
            }
            14 => {
                self.program.slice_from("ejca");
            }
            15 => {
                self.program.slice_from("ojca");
            }
            16 => {
                self.program.slice_from("ajka");
            }
            17 => {
                self.program.slice_from("ojka");
            }
            18 => {
                self.program.slice_from("šca");
            }
            19 => {
                self.program.slice_from("ing");
            }
            20 => {
                self.program.slice_from("tvenik");
            }
            21 => {
                self.program.slice_from("tetika");
            }
            22 => {
                self.program.slice_from("nstva");
            }
            23 => {
                self.program.slice_from("nik");
            }
            24 => {
                self.program.slice_from("tik");
            }
            25 => {
                self.program.slice_from("zik");
            }
            26 => {
                self.program.slice_from("snik");
            }
            27 => {
                self.program.slice_from("kusi");
            }
            28 => {
                self.program.slice_from("kusni");
            }
            29 => {
                self.program.slice_from("kustva");
            }
            30 => {
                self.program.slice_from("dušni");
            }
            31 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("dusni");
            }
            32 => {
                self.program.slice_from("antni");
            }
            33 => {
                self.program.slice_from("bilni");
            }
            34 => {
                self.program.slice_from("tilni");
            }
            35 => {
                self.program.slice_from("avilni");
            }
            36 => {
                self.program.slice_from("silni");
            }
            37 => {
                self.program.slice_from("gilni");
            }
            38 => {
                self.program.slice_from("rilni");
            }
            39 => {
                self.program.slice_from("nilni");
            }
            40 => {
                self.program.slice_from("alni");
            }
            41 => {
                self.program.slice_from("ozni");
            }
            42 => {
                self.program.slice_from("ravi");
            }
            43 => {
                self.program.slice_from("stavni");
            }
            44 => {
                self.program.slice_from("pravni");
            }
            45 => {
                self.program.slice_from("tivni");
            }
            46 => {
                self.program.slice_from("sivni");
            }
            47 => {
                self.program.slice_from("atni");
            }
            48 => {
                self.program.slice_from("enta");
            }
            49 => {
                self.program.slice_from("tetni");
            }
            50 => {
                self.program.slice_from("pletni");
            }
            51 => {
                self.program.slice_from("šavi");
            }
            52 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("savi");
            }
            53 => {
                self.program.slice_from("anta");
            }
            54 => {
                self.program.slice_from("ačka");
            }
            55 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("acka");
            }
            56 => {
                self.program.slice_from("uška");
            }
            57 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("uska");
            }
            58 => {
                self.program.slice_from("atka");
            }
            59 => {
                self.program.slice_from("etka");
            }
            60 => {
                self.program.slice_from("itka");
            }
            61 => {
                self.program.slice_from("otka");
            }
            62 => {
                self.program.slice_from("utka");
            }
            63 => {
                self.program.slice_from("eskna");
            }
            64 => {
                self.program.slice_from("tični");
            }
            65 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ticni");
            }
            66 => {
                self.program.slice_from("ojska");
            }
            67 => {
                self.program.slice_from("esma");
            }
            68 => {
                self.program.slice_from("metra");
            }
            69 => {
                self.program.slice_from("centra");
            }
            70 => {
                self.program.slice_from("istra");
            }
            71 => {
                self.program.slice_from("osti");
            }
            72 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("osti");
            }
            73 => {
                self.program.slice_from("dba");
            }
            74 => {
                self.program.slice_from("čka");
            }
            75 => {
                self.program.slice_from("mca");
            }
            76 => {
                self.program.slice_from("nca");
            }
            77 => {
                self.program.slice_from("voljni");
            }
            78 => {
                self.program.slice_from("anki");
            }
            79 => {
                self.program.slice_from("vca");
            }
            80 => {
                self.program.slice_from("sca");
            }
            81 => {
                self.program.slice_from("rca");
            }
            82 => {
                self.program.slice_from("alca");
            }
            83 => {
                self.program.slice_from("elca");
            }
            84 => {
                self.program.slice_from("olca");
            }
            85 => {
                self.program.slice_from("njca");
            }
            86 => {
                self.program.slice_from("ekta");
            }
            87 => {
                self.program.slice_from("izma");
            }
            88 => {
                self.program.slice_from("jebi");
            }
            89 => {
                self.program.slice_from("baci");
            }
            90 => {
                self.program.slice_from("ašni");
            }
            91 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("asni");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_2`.
    fn r_step_2(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        match among_var {
            1 => {
                self.program.slice_from("sk");
            }
            2 => {
                self.program.slice_from("šk");
            }
            3 => {
                self.program.slice_from("stv");
            }
            4 => {
                self.program.slice_from("štv");
            }
            5 => {
                self.program.slice_from("tanij");
            }
            6 => {
                self.program.slice_from("manij");
            }
            7 => {
                self.program.slice_from("panij");
            }
            8 => {
                self.program.slice_from("ranij");
            }
            9 => {
                self.program.slice_from("ganij");
            }
            10 => {
                self.program.slice_from("an");
            }
            11 => {
                self.program.slice_from("in");
            }
            12 => {
                self.program.slice_from("on");
            }
            13 => {
                self.program.slice_from("n");
            }
            14 => {
                self.program.slice_from("ać");
            }
            15 => {
                self.program.slice_from("eć");
            }
            16 => {
                self.program.slice_from("uć");
            }
            17 => {
                self.program.slice_from("ugov");
            }
            18 => {
                self.program.slice_from("ug");
            }
            19 => {
                self.program.slice_from("log");
            }
            20 => {
                self.program.slice_from("g");
            }
            21 => {
                self.program.slice_from("rari");
            }
            22 => {
                self.program.slice_from("oti");
            }
            23 => {
                self.program.slice_from("si");
            }
            24 => {
                self.program.slice_from("li");
            }
            25 => {
                self.program.slice_from("uj");
            }
            26 => {
                self.program.slice_from("caj");
            }
            27 => {
                self.program.slice_from("čaj");
            }
            28 => {
                self.program.slice_from("ćaj");
            }
            29 => {
                self.program.slice_from("đaj");
            }
            30 => {
                self.program.slice_from("laj");
            }
            31 => {
                self.program.slice_from("raj");
            }
            32 => {
                self.program.slice_from("bij");
            }
            33 => {
                self.program.slice_from("cij");
            }
            34 => {
                self.program.slice_from("dij");
            }
            35 => {
                self.program.slice_from("lij");
            }
            36 => {
                self.program.slice_from("nij");
            }
            37 => {
                self.program.slice_from("mij");
            }
            38 => {
                self.program.slice_from("žij");
            }
            39 => {
                self.program.slice_from("gij");
            }
            40 => {
                self.program.slice_from("fij");
            }
            41 => {
                self.program.slice_from("pij");
            }
            42 => {
                self.program.slice_from("rij");
            }
            43 => {
                self.program.slice_from("sij");
            }
            44 => {
                self.program.slice_from("tij");
            }
            45 => {
                self.program.slice_from("zij");
            }
            46 => {
                self.program.slice_from("nal");
            }
            47 => {
                self.program.slice_from("ijal");
            }
            48 => {
                self.program.slice_from("ozil");
            }
            49 => {
                self.program.slice_from("olov");
            }
            50 => {
                self.program.slice_from("ol");
            }
            51 => {
                self.program.slice_from("lem");
            }
            52 => {
                self.program.slice_from("ram");
            }
            53 => {
                self.program.slice_from("ar");
            }
            54 => {
                self.program.slice_from("dr");
            }
            55 => {
                self.program.slice_from("er");
            }
            56 => {
                self.program.slice_from("or");
            }
            57 => {
                self.program.slice_from("es");
            }
            58 => {
                self.program.slice_from("is");
            }
            59 => {
                self.program.slice_from("taš");
            }
            60 => {
                self.program.slice_from("naš");
            }
            61 => {
                self.program.slice_from("jaš");
            }
            62 => {
                self.program.slice_from("kaš");
            }
            63 => {
                self.program.slice_from("baš");
            }
            64 => {
                self.program.slice_from("gaš");
            }
            65 => {
                self.program.slice_from("vaš");
            }
            66 => {
                self.program.slice_from("eš");
            }
            67 => {
                self.program.slice_from("iš");
            }
            68 => {
                self.program.slice_from("ikat");
            }
            69 => {
                self.program.slice_from("lat");
            }
            70 => {
                self.program.slice_from("et");
            }
            71 => {
                self.program.slice_from("est");
            }
            72 => {
                self.program.slice_from("ist");
            }
            73 => {
                self.program.slice_from("kst");
            }
            74 => {
                self.program.slice_from("ost");
            }
            75 => {
                self.program.slice_from("išt");
            }
            76 => {
                self.program.slice_from("ova");
            }
            77 => {
                self.program.slice_from("av");
            }
            78 => {
                self.program.slice_from("ev");
            }
            79 => {
                self.program.slice_from("iv");
            }
            80 => {
                self.program.slice_from("ov");
            }
            81 => {
                self.program.slice_from("mov");
            }
            82 => {
                self.program.slice_from("lov");
            }
            83 => {
                self.program.slice_from("el");
            }
            84 => {
                self.program.slice_from("anj");
            }
            85 => {
                self.program.slice_from("enj");
            }
            86 => {
                self.program.slice_from("šnj");
            }
            87 => {
                self.program.slice_from("en");
            }
            88 => {
                self.program.slice_from("šn");
            }
            89 => {
                self.program.slice_from("čin");
            }
            90 => {
                self.program.slice_from("roši");
            }
            91 => {
                self.program.slice_from("oš");
            }
            92 => {
                self.program.slice_from("evit");
            }
            93 => {
                self.program.slice_from("ovit");
            }
            94 => {
                self.program.slice_from("ast");
            }
            95 => {
                self.program.slice_from("k");
            }
            96 => {
                self.program.slice_from("eva");
            }
            97 => {
                self.program.slice_from("ava");
            }
            98 => {
                self.program.slice_from("iva");
            }
            99 => {
                self.program.slice_from("uva");
            }
            100 => {
                self.program.slice_from("ir");
            }
            101 => {
                self.program.slice_from("ač");
            }
            102 => {
                self.program.slice_from("ača");
            }
            103 => {
                self.program.slice_from("ni");
            }
            104 => {
                self.program.slice_from("a");
            }
            105 => {
                self.program.slice_from("ur");
            }
            106 => {
                self.program.slice_from("astaj");
            }
            107 => {
                self.program.slice_from("istaj");
            }
            108 => {
                self.program.slice_from("ostaj");
            }
            109 => {
                self.program.slice_from("aj");
            }
            110 => {
                self.program.slice_from("asta");
            }
            111 => {
                self.program.slice_from("ista");
            }
            112 => {
                self.program.slice_from("osta");
            }
            113 => {
                self.program.slice_from("ta");
            }
            114 => {
                self.program.slice_from("inj");
            }
            115 => {
                self.program.slice_from("as");
            }
            116 => {
                self.program.slice_from("i");
            }
            117 => {
                self.program.slice_from("luč");
            }
            118 => {
                self.program.slice_from("jeti");
            }
            119 => {
                self.program.slice_from("e");
            }
            120 => {
                self.program.slice_from("at");
            }
            121 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("luc");
            }
            122 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("snj");
            }
            123 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("os");
            }
            124 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ac");
            }
            125 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ec");
            }
            126 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("uc");
            }
            127 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("rosi");
            }
            128 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("aca");
            }
            129 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("jas");
            }
            130 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("tas");
            }
            131 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("gas");
            }
            132 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("nas");
            }
            133 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("kas");
            }
            134 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("vas");
            }
            135 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("bas");
            }
            136 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("as");
            }
            137 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("cin");
            }
            138 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("astaj");
            }
            139 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("istaj");
            }
            140 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ostaj");
            }
            141 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("asta");
            }
            142 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ista");
            }
            143 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("osta");
            }
            144 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ava");
            }
            145 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("eva");
            }
            146 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("iva");
            }
            147 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("uva");
            }
            148 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ova");
            }
            149 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("jeti");
            }
            150 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("inj");
            }
            151 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ist");
            }
            152 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("es");
            }
            153 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("et");
            }
            154 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("is");
            }
            155 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ir");
            }
            156 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ur");
            }
            157 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("uj");
            }
            158 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ni");
            }
            159 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("sn");
            }
            160 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("ta");
            }
            161 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("a");
            }
            162 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("i");
            }
            163 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("e");
            }
            164 => {
                if !self.b_no_diacritics {
                    return false;
                }
                self.program.slice_from("n");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_Step_3`.
    fn r_step_3(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_3) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        self.program.slice_from("");
        return true;
    }

    /// Lucene's `r_cyr_to_lat`.
    fn r_cyr_to_lat(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    'golab2: loop {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab3: {
                            self.program.set_bra();
                            among_var = self.program.find_among(A_0);
                            if among_var == 0 {
                                break 'lab3;
                            }
                            self.program.set_ket();
                            match among_var {
                                1 => {
                                    self.program.slice_from("a");
                                }
                                2 => {
                                    self.program.slice_from("b");
                                }
                                3 => {
                                    self.program.slice_from("v");
                                }
                                4 => {
                                    self.program.slice_from("g");
                                }
                                5 => {
                                    self.program.slice_from("d");
                                }
                                6 => {
                                    self.program.slice_from("đ");
                                }
                                7 => {
                                    self.program.slice_from("e");
                                }
                                8 => {
                                    self.program.slice_from("ž");
                                }
                                9 => {
                                    self.program.slice_from("z");
                                }
                                10 => {
                                    self.program.slice_from("i");
                                }
                                11 => {
                                    self.program.slice_from("j");
                                }
                                12 => {
                                    self.program.slice_from("k");
                                }
                                13 => {
                                    self.program.slice_from("l");
                                }
                                14 => {
                                    self.program.slice_from("lj");
                                }
                                15 => {
                                    self.program.slice_from("m");
                                }
                                16 => {
                                    self.program.slice_from("n");
                                }
                                17 => {
                                    self.program.slice_from("nj");
                                }
                                18 => {
                                    self.program.slice_from("o");
                                }
                                19 => {
                                    self.program.slice_from("p");
                                }
                                20 => {
                                    self.program.slice_from("r");
                                }
                                21 => {
                                    self.program.slice_from("s");
                                }
                                22 => {
                                    self.program.slice_from("t");
                                }
                                23 => {
                                    self.program.slice_from("ć");
                                }
                                24 => {
                                    self.program.slice_from("u");
                                }
                                25 => {
                                    self.program.slice_from("f");
                                }
                                26 => {
                                    self.program.slice_from("h");
                                }
                                27 => {
                                    self.program.slice_from("c");
                                }
                                28 => {
                                    self.program.slice_from("č");
                                }
                                29 => {
                                    self.program.slice_from("dž");
                                }
                                30 => {
                                    self.program.slice_from("š");
                                }
                                _ => {}
                            }
                            self.program.set_cursor(v_3);
                            break 'golab2;
                        }
                        self.program.set_cursor(v_3);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab1;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop1;
                }
                self.program.set_cursor(v_2);
                break;
            }
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.b_no_diacritics = true;
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            if !self.program.go_out_grouping(G_SA, 263, 382) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.b_no_diacritics = false;
        }
        self.program.set_cursor(v_1);
        self.i_p1 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.cursor();
        'lab1: {
            if !self.program.go_out_grouping(G_V, 97, 117) {
                break 'lab1;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if self.i_p1 >= 2 {
                break 'lab1;
            }
            if !self.program.go_in_grouping(G_V, 97, 117) {
                break 'lab1;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
        }
        self.program.set_cursor(v_2);
        #[allow(unused_mut)]
        let mut v_3: isize = self.program.cursor();
        'lab2: {
            'golab3: loop {
                'lab4: {
                    if !(self.program.eq_s("r")) {
                        break 'lab4;
                    }
                    break 'golab3;
                }
                if self.program.cursor() >= self.program.limit() {
                    break 'lab2;
                }
                self.program.inc_cursor();
            }
            'lab5: {
                #[allow(unused_mut)]
                let mut v_4: isize = self.program.cursor();
                'lab6: {
                    if self.program.cursor() < 2 {
                        break 'lab6;
                    }
                    break 'lab5;
                }
                self.program.set_cursor(v_4);
                if !self.program.go_in_grouping(G_RG, 114, 114) {
                    break 'lab2;
                }
                self.program.inc_cursor();
            }
            if (self.i_p1 - self.program.cursor()) <= 1 {
                break 'lab2;
            }
            self.i_p1 = self.program.cursor();
        }
        self.program.set_cursor(v_3);
        return true;
    }

    /// Lucene's `r_prelude`.
    fn r_prelude(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            '__loop1: loop {
                #[allow(unused_mut)]
                let mut v_2: isize = self.program.cursor();
                'lab1: {
                    'golab2: loop {
                        #[allow(unused_mut)]
                        let mut v_3: isize = self.program.cursor();
                        'lab3: {
                            if !(self.program.in_grouping(G_CA, 98, 382)) {
                                break 'lab3;
                            }
                            self.program.set_bra();
                            if !(self.program.eq_s("ije")) {
                                break 'lab3;
                            }
                            self.program.set_ket();
                            if !(self.program.in_grouping(G_CA, 98, 382)) {
                                break 'lab3;
                            }
                            self.program.slice_from("e");
                            self.program.set_cursor(v_3);
                            break 'golab2;
                        }
                        self.program.set_cursor(v_3);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab1;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop1;
                }
                self.program.set_cursor(v_2);
                break;
            }
        }
        self.program.set_cursor(v_1);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.cursor();
        'lab4: {
            '__loop2: loop {
                #[allow(unused_mut)]
                let mut v_5: isize = self.program.cursor();
                'lab5: {
                    'golab6: loop {
                        #[allow(unused_mut)]
                        let mut v_6: isize = self.program.cursor();
                        'lab7: {
                            if !(self.program.in_grouping(G_CA, 98, 382)) {
                                break 'lab7;
                            }
                            self.program.set_bra();
                            if !(self.program.eq_s("je")) {
                                break 'lab7;
                            }
                            self.program.set_ket();
                            if !(self.program.in_grouping(G_CA, 98, 382)) {
                                break 'lab7;
                            }
                            self.program.slice_from("e");
                            self.program.set_cursor(v_6);
                            break 'golab6;
                        }
                        self.program.set_cursor(v_6);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab5;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop2;
                }
                self.program.set_cursor(v_5);
                break;
            }
        }
        self.program.set_cursor(v_4);
        #[allow(unused_mut)]
        let mut v_7: isize = self.program.cursor();
        'lab8: {
            '__loop3: loop {
                #[allow(unused_mut)]
                let mut v_8: isize = self.program.cursor();
                'lab9: {
                    'golab10: loop {
                        #[allow(unused_mut)]
                        let mut v_9: isize = self.program.cursor();
                        'lab11: {
                            self.program.set_bra();
                            if !(self.program.eq_s("dj")) {
                                break 'lab11;
                            }
                            self.program.set_ket();
                            self.program.slice_from("đ");
                            self.program.set_cursor(v_9);
                            break 'golab10;
                        }
                        self.program.set_cursor(v_9);
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab9;
                        }
                        self.program.inc_cursor();
                    }
                    continue '__loop3;
                }
                self.program.set_cursor(v_8);
                break;
            }
        }
        self.program.set_cursor(v_7);
        return true;
    }
}

impl Default for SerbianStemmer {
    fn default() -> Self {
        SerbianStemmer::new()
    }
}
