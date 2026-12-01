//! The Snowball Catalan stemmer, Lucene's
//! `org.tartarus.snowball.ext.CatalanStemmer`.
//!
//! Generated from Lucene's `CatalanStemmer.java` (itself generated from
//! Snowball 3.0.0), in `analysis::snowball_gen::catalan`. The `Among`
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
    Among::new("", -1, 7),
    Among::new("·", 0, 6),
    Among::new("à", 0, 1),
    Among::new("á", 0, 1),
    Among::new("è", 0, 2),
    Among::new("é", 0, 2),
    Among::new("ì", 0, 3),
    Among::new("í", 0, 3),
    Among::new("ï", 0, 3),
    Among::new("ò", 0, 4),
    Among::new("ó", 0, 4),
    Among::new("ú", 0, 5),
    Among::new("ü", 0, 5),
];

const A_1: &[Among] = &[
    Among::new("la", -1, 1),
    Among::new("-la", 0, 1),
    Among::new("sela", 0, 1),
    Among::new("le", -1, 1),
    Among::new("me", -1, 1),
    Among::new("-me", 4, 1),
    Among::new("se", -1, 1),
    Among::new("-te", -1, 1),
    Among::new("hi", -1, 1),
    Among::new("'hi", 8, 1),
    Among::new("li", -1, 1),
    Among::new("-li", 10, 1),
    Among::new("'l", -1, 1),
    Among::new("'m", -1, 1),
    Among::new("-m", -1, 1),
    Among::new("'n", -1, 1),
    Among::new("-n", -1, 1),
    Among::new("ho", -1, 1),
    Among::new("'ho", 17, 1),
    Among::new("lo", -1, 1),
    Among::new("selo", 19, 1),
    Among::new("'s", -1, 1),
    Among::new("las", -1, 1),
    Among::new("selas", 22, 1),
    Among::new("les", -1, 1),
    Among::new("-les", 24, 1),
    Among::new("'ls", -1, 1),
    Among::new("-ls", -1, 1),
    Among::new("'ns", -1, 1),
    Among::new("-ns", -1, 1),
    Among::new("ens", -1, 1),
    Among::new("los", -1, 1),
    Among::new("selos", 31, 1),
    Among::new("nos", -1, 1),
    Among::new("-nos", 33, 1),
    Among::new("vos", -1, 1),
    Among::new("us", -1, 1),
    Among::new("-us", 36, 1),
    Among::new("'t", -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ica", -1, 4),
    Among::new("lógica", 0, 3),
    Among::new("enca", -1, 1),
    Among::new("ada", -1, 2),
    Among::new("ancia", -1, 1),
    Among::new("encia", -1, 1),
    Among::new("ència", -1, 1),
    Among::new("ícia", -1, 1),
    Among::new("logia", -1, 3),
    Among::new("inia", -1, 1),
    Among::new("íinia", 9, 1),
    Among::new("eria", -1, 1),
    Among::new("ària", -1, 1),
    Among::new("atòria", -1, 1),
    Among::new("alla", -1, 1),
    Among::new("ella", -1, 1),
    Among::new("ívola", -1, 1),
    Among::new("ima", -1, 1),
    Among::new("íssima", 17, 1),
    Among::new("quíssima", 18, 5),
    Among::new("ana", -1, 1),
    Among::new("ina", -1, 1),
    Among::new("era", -1, 1),
    Among::new("sfera", 22, 1),
    Among::new("ora", -1, 1),
    Among::new("dora", 24, 1),
    Among::new("adora", 25, 1),
    Among::new("adura", -1, 1),
    Among::new("esa", -1, 1),
    Among::new("osa", -1, 1),
    Among::new("assa", -1, 1),
    Among::new("essa", -1, 1),
    Among::new("issa", -1, 1),
    Among::new("eta", -1, 1),
    Among::new("ita", -1, 1),
    Among::new("ota", -1, 1),
    Among::new("ista", -1, 1),
    Among::new("ialista", 36, 1),
    Among::new("ionista", 36, 1),
    Among::new("iva", -1, 1),
    Among::new("ativa", 39, 1),
    Among::new("nça", -1, 1),
    Among::new("logía", -1, 3),
    Among::new("ic", -1, 4),
    Among::new("ístic", 43, 1),
    Among::new("enc", -1, 1),
    Among::new("esc", -1, 1),
    Among::new("ud", -1, 1),
    Among::new("atge", -1, 1),
    Among::new("ble", -1, 1),
    Among::new("able", 49, 1),
    Among::new("ible", 49, 1),
    Among::new("isme", -1, 1),
    Among::new("ialisme", 52, 1),
    Among::new("ionisme", 52, 1),
    Among::new("ivisme", 52, 1),
    Among::new("aire", -1, 1),
    Among::new("icte", -1, 1),
    Among::new("iste", -1, 1),
    Among::new("ici", -1, 1),
    Among::new("íci", -1, 1),
    Among::new("logi", -1, 3),
    Among::new("ari", -1, 1),
    Among::new("tori", -1, 1),
    Among::new("al", -1, 1),
    Among::new("il", -1, 1),
    Among::new("all", -1, 1),
    Among::new("ell", -1, 1),
    Among::new("ívol", -1, 1),
    Among::new("isam", -1, 1),
    Among::new("issem", -1, 1),
    Among::new("ìssem", -1, 1),
    Among::new("íssem", -1, 1),
    Among::new("íssim", -1, 1),
    Among::new("quíssim", 73, 5),
    Among::new("amen", -1, 1),
    Among::new("ìssin", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("ificar", 77, 1),
    Among::new("egar", 77, 1),
    Among::new("ejar", 77, 1),
    Among::new("itar", 77, 1),
    Among::new("itzar", 77, 1),
    Among::new("fer", -1, 1),
    Among::new("or", -1, 1),
    Among::new("dor", 84, 1),
    Among::new("dur", -1, 1),
    Among::new("doras", -1, 1),
    Among::new("ics", -1, 4),
    Among::new("lógics", 88, 3),
    Among::new("uds", -1, 1),
    Among::new("nces", -1, 1),
    Among::new("ades", -1, 2),
    Among::new("ancies", -1, 1),
    Among::new("encies", -1, 1),
    Among::new("ències", -1, 1),
    Among::new("ícies", -1, 1),
    Among::new("logies", -1, 3),
    Among::new("inies", -1, 1),
    Among::new("ínies", -1, 1),
    Among::new("eries", -1, 1),
    Among::new("àries", -1, 1),
    Among::new("atòries", -1, 1),
    Among::new("bles", -1, 1),
    Among::new("ables", 103, 1),
    Among::new("ibles", 103, 1),
    Among::new("imes", -1, 1),
    Among::new("íssimes", 106, 1),
    Among::new("quíssimes", 107, 5),
    Among::new("formes", -1, 1),
    Among::new("ismes", -1, 1),
    Among::new("ialismes", 110, 1),
    Among::new("ines", -1, 1),
    Among::new("eres", -1, 1),
    Among::new("ores", -1, 1),
    Among::new("dores", 114, 1),
    Among::new("idores", 115, 1),
    Among::new("dures", -1, 1),
    Among::new("eses", -1, 1),
    Among::new("oses", -1, 1),
    Among::new("asses", -1, 1),
    Among::new("ictes", -1, 1),
    Among::new("ites", -1, 1),
    Among::new("otes", -1, 1),
    Among::new("istes", -1, 1),
    Among::new("ialistes", 124, 1),
    Among::new("ionistes", 124, 1),
    Among::new("iques", -1, 4),
    Among::new("lógiques", 127, 3),
    Among::new("ives", -1, 1),
    Among::new("atives", 129, 1),
    Among::new("logíes", -1, 3),
    Among::new("allengües", -1, 1),
    Among::new("icis", -1, 1),
    Among::new("ícis", -1, 1),
    Among::new("logis", -1, 3),
    Among::new("aris", -1, 1),
    Among::new("toris", -1, 1),
    Among::new("ls", -1, 1),
    Among::new("als", 138, 1),
    Among::new("ells", 138, 1),
    Among::new("ims", -1, 1),
    Among::new("íssims", 141, 1),
    Among::new("quíssims", 142, 5),
    Among::new("ions", -1, 1),
    Among::new("cions", 144, 1),
    Among::new("acions", 145, 2),
    Among::new("esos", -1, 1),
    Among::new("osos", -1, 1),
    Among::new("assos", -1, 1),
    Among::new("issos", -1, 1),
    Among::new("ers", -1, 1),
    Among::new("ors", -1, 1),
    Among::new("dors", 152, 1),
    Among::new("adors", 153, 1),
    Among::new("idors", 153, 1),
    Among::new("ats", -1, 1),
    Among::new("itats", 156, 1),
    Among::new("bilitats", 157, 1),
    Among::new("ivitats", 157, 1),
    Among::new("ativitats", 159, 1),
    Among::new("ïtats", 156, 1),
    Among::new("ets", -1, 1),
    Among::new("ants", -1, 1),
    Among::new("ents", -1, 1),
    Among::new("ments", 164, 1),
    Among::new("aments", 165, 1),
    Among::new("ots", -1, 1),
    Among::new("uts", -1, 1),
    Among::new("ius", -1, 1),
    Among::new("trius", 169, 1),
    Among::new("atius", 169, 1),
    Among::new("ès", -1, 1),
    Among::new("és", -1, 1),
    Among::new("ís", -1, 1),
    Among::new("dís", 174, 1),
    Among::new("ós", -1, 1),
    Among::new("itat", -1, 1),
    Among::new("bilitat", 177, 1),
    Among::new("ivitat", 177, 1),
    Among::new("ativitat", 179, 1),
    Among::new("ïtat", -1, 1),
    Among::new("et", -1, 1),
    Among::new("ant", -1, 1),
    Among::new("ent", -1, 1),
    Among::new("ient", 184, 1),
    Among::new("ment", 184, 1),
    Among::new("ament", 186, 1),
    Among::new("isament", 187, 1),
    Among::new("ot", -1, 1),
    Among::new("isseu", -1, 1),
    Among::new("ìsseu", -1, 1),
    Among::new("ísseu", -1, 1),
    Among::new("triu", -1, 1),
    Among::new("íssiu", -1, 1),
    Among::new("atiu", -1, 1),
    Among::new("ó", -1, 1),
    Among::new("ió", 196, 1),
    Among::new("ció", 197, 1),
    Among::new("ació", 198, 1),
];

const A_3: &[Among] = &[
    Among::new("aba", -1, 1),
    Among::new("esca", -1, 1),
    Among::new("isca", -1, 1),
    Among::new("ïsca", -1, 1),
    Among::new("ada", -1, 1),
    Among::new("ida", -1, 1),
    Among::new("uda", -1, 1),
    Among::new("ïda", -1, 1),
    Among::new("ia", -1, 1),
    Among::new("aria", 8, 1),
    Among::new("iria", 8, 1),
    Among::new("ara", -1, 1),
    Among::new("iera", -1, 1),
    Among::new("ira", -1, 1),
    Among::new("adora", -1, 1),
    Among::new("ïra", -1, 1),
    Among::new("ava", -1, 1),
    Among::new("ixa", -1, 1),
    Among::new("itza", -1, 1),
    Among::new("ía", -1, 1),
    Among::new("aría", 19, 1),
    Among::new("ería", 19, 1),
    Among::new("iría", 19, 1),
    Among::new("ïa", -1, 1),
    Among::new("isc", -1, 1),
    Among::new("ïsc", -1, 1),
    Among::new("ad", -1, 1),
    Among::new("ed", -1, 1),
    Among::new("id", -1, 1),
    Among::new("ie", -1, 1),
    Among::new("re", -1, 1),
    Among::new("dre", 30, 1),
    Among::new("ase", -1, 1),
    Among::new("iese", -1, 1),
    Among::new("aste", -1, 1),
    Among::new("iste", -1, 1),
    Among::new("ii", -1, 1),
    Among::new("ini", -1, 1),
    Among::new("esqui", -1, 1),
    Among::new("eixi", -1, 1),
    Among::new("itzi", -1, 1),
    Among::new("am", -1, 1),
    Among::new("em", -1, 1),
    Among::new("arem", 42, 1),
    Among::new("irem", 42, 1),
    Among::new("àrem", 42, 1),
    Among::new("írem", 42, 1),
    Among::new("àssem", 42, 1),
    Among::new("éssem", 42, 1),
    Among::new("iguem", 42, 1),
    Among::new("ïguem", 42, 1),
    Among::new("avem", 42, 1),
    Among::new("àvem", 42, 1),
    Among::new("ávem", 42, 1),
    Among::new("irìem", 42, 1),
    Among::new("íem", 42, 1),
    Among::new("aríem", 55, 1),
    Among::new("iríem", 55, 1),
    Among::new("assim", -1, 1),
    Among::new("essim", -1, 1),
    Among::new("issim", -1, 1),
    Among::new("àssim", -1, 1),
    Among::new("èssim", -1, 1),
    Among::new("éssim", -1, 1),
    Among::new("íssim", -1, 1),
    Among::new("ïm", -1, 1),
    Among::new("an", -1, 1),
    Among::new("aban", 66, 1),
    Among::new("arian", 66, 1),
    Among::new("aran", 66, 1),
    Among::new("ieran", 66, 1),
    Among::new("iran", 66, 1),
    Among::new("ían", 66, 1),
    Among::new("arían", 72, 1),
    Among::new("erían", 72, 1),
    Among::new("irían", 72, 1),
    Among::new("en", -1, 1),
    Among::new("ien", 76, 1),
    Among::new("arien", 77, 1),
    Among::new("irien", 77, 1),
    Among::new("aren", 76, 1),
    Among::new("eren", 76, 1),
    Among::new("iren", 76, 1),
    Among::new("àren", 76, 1),
    Among::new("ïren", 76, 1),
    Among::new("asen", 76, 1),
    Among::new("iesen", 76, 1),
    Among::new("assen", 76, 1),
    Among::new("essen", 76, 1),
    Among::new("issen", 76, 1),
    Among::new("éssen", 76, 1),
    Among::new("ïssen", 76, 1),
    Among::new("esquen", 76, 1),
    Among::new("isquen", 76, 1),
    Among::new("ïsquen", 76, 1),
    Among::new("aven", 76, 1),
    Among::new("ixen", 76, 1),
    Among::new("eixen", 96, 1),
    Among::new("ïxen", 76, 1),
    Among::new("ïen", 76, 1),
    Among::new("in", -1, 1),
    Among::new("inin", 100, 1),
    Among::new("sin", 100, 1),
    Among::new("isin", 102, 1),
    Among::new("assin", 102, 1),
    Among::new("essin", 102, 1),
    Among::new("issin", 102, 1),
    Among::new("ïssin", 102, 1),
    Among::new("esquin", 100, 1),
    Among::new("eixin", 100, 1),
    Among::new("aron", -1, 1),
    Among::new("ieron", -1, 1),
    Among::new("arán", -1, 1),
    Among::new("erán", -1, 1),
    Among::new("irán", -1, 1),
    Among::new("iïn", -1, 1),
    Among::new("ado", -1, 1),
    Among::new("ido", -1, 1),
    Among::new("ando", -1, 2),
    Among::new("iendo", -1, 1),
    Among::new("io", -1, 1),
    Among::new("ixo", -1, 1),
    Among::new("eixo", 121, 1),
    Among::new("ïxo", -1, 1),
    Among::new("itzo", -1, 1),
    Among::new("ar", -1, 1),
    Among::new("tzar", 125, 1),
    Among::new("er", -1, 1),
    Among::new("eixer", 127, 1),
    Among::new("ir", -1, 1),
    Among::new("ador", -1, 1),
    Among::new("as", -1, 1),
    Among::new("abas", 131, 1),
    Among::new("adas", 131, 1),
    Among::new("idas", 131, 1),
    Among::new("aras", 131, 1),
    Among::new("ieras", 131, 1),
    Among::new("ías", 131, 1),
    Among::new("arías", 137, 1),
    Among::new("erías", 137, 1),
    Among::new("irías", 137, 1),
    Among::new("ids", -1, 1),
    Among::new("es", -1, 1),
    Among::new("ades", 142, 1),
    Among::new("ides", 142, 1),
    Among::new("udes", 142, 1),
    Among::new("ïdes", 142, 1),
    Among::new("atges", 142, 1),
    Among::new("ies", 142, 1),
    Among::new("aries", 148, 1),
    Among::new("iries", 148, 1),
    Among::new("ares", 142, 1),
    Among::new("ires", 142, 1),
    Among::new("adores", 142, 1),
    Among::new("ïres", 142, 1),
    Among::new("ases", 142, 1),
    Among::new("ieses", 142, 1),
    Among::new("asses", 142, 1),
    Among::new("esses", 142, 1),
    Among::new("isses", 142, 1),
    Among::new("ïsses", 142, 1),
    Among::new("ques", 142, 1),
    Among::new("esques", 161, 1),
    Among::new("ïsques", 161, 1),
    Among::new("aves", 142, 1),
    Among::new("ixes", 142, 1),
    Among::new("eixes", 165, 1),
    Among::new("ïxes", 142, 1),
    Among::new("ïes", 142, 1),
    Among::new("abais", -1, 1),
    Among::new("arais", -1, 1),
    Among::new("ierais", -1, 1),
    Among::new("íais", -1, 1),
    Among::new("aríais", 172, 1),
    Among::new("eríais", 172, 1),
    Among::new("iríais", 172, 1),
    Among::new("aseis", -1, 1),
    Among::new("ieseis", -1, 1),
    Among::new("asteis", -1, 1),
    Among::new("isteis", -1, 1),
    Among::new("inis", -1, 1),
    Among::new("sis", -1, 1),
    Among::new("isis", 181, 1),
    Among::new("assis", 181, 1),
    Among::new("essis", 181, 1),
    Among::new("issis", 181, 1),
    Among::new("ïssis", 181, 1),
    Among::new("esquis", -1, 1),
    Among::new("eixis", -1, 1),
    Among::new("itzis", -1, 1),
    Among::new("áis", -1, 1),
    Among::new("aréis", -1, 1),
    Among::new("eréis", -1, 1),
    Among::new("iréis", -1, 1),
    Among::new("ams", -1, 1),
    Among::new("ados", -1, 1),
    Among::new("idos", -1, 1),
    Among::new("amos", -1, 1),
    Among::new("ábamos", 197, 1),
    Among::new("áramos", 197, 1),
    Among::new("iéramos", 197, 1),
    Among::new("íamos", 197, 1),
    Among::new("aríamos", 201, 1),
    Among::new("eríamos", 201, 1),
    Among::new("iríamos", 201, 1),
    Among::new("aremos", -1, 1),
    Among::new("eremos", -1, 1),
    Among::new("iremos", -1, 1),
    Among::new("ásemos", -1, 1),
    Among::new("iésemos", -1, 1),
    Among::new("imos", -1, 1),
    Among::new("adors", -1, 1),
    Among::new("ass", -1, 1),
    Among::new("erass", 212, 1),
    Among::new("ess", -1, 1),
    Among::new("ats", -1, 1),
    Among::new("its", -1, 1),
    Among::new("ents", -1, 1),
    Among::new("às", -1, 1),
    Among::new("aràs", 218, 1),
    Among::new("iràs", 218, 1),
    Among::new("arás", -1, 1),
    Among::new("erás", -1, 1),
    Among::new("irás", -1, 1),
    Among::new("és", -1, 1),
    Among::new("arés", 224, 1),
    Among::new("ís", -1, 1),
    Among::new("iïs", -1, 1),
    Among::new("at", -1, 1),
    Among::new("it", -1, 1),
    Among::new("ant", -1, 1),
    Among::new("ent", -1, 1),
    Among::new("int", -1, 1),
    Among::new("ut", -1, 1),
    Among::new("ït", -1, 1),
    Among::new("au", -1, 1),
    Among::new("erau", 235, 1),
    Among::new("ieu", -1, 1),
    Among::new("ineu", -1, 1),
    Among::new("areu", -1, 1),
    Among::new("ireu", -1, 1),
    Among::new("àreu", -1, 1),
    Among::new("íreu", -1, 1),
    Among::new("asseu", -1, 1),
    Among::new("esseu", -1, 1),
    Among::new("eresseu", 244, 1),
    Among::new("àsseu", -1, 1),
    Among::new("ésseu", -1, 1),
    Among::new("igueu", -1, 1),
    Among::new("ïgueu", -1, 1),
    Among::new("àveu", -1, 1),
    Among::new("áveu", -1, 1),
    Among::new("itzeu", -1, 1),
    Among::new("ìeu", -1, 1),
    Among::new("irìeu", 253, 1),
    Among::new("íeu", -1, 1),
    Among::new("aríeu", 255, 1),
    Among::new("iríeu", 255, 1),
    Among::new("assiu", -1, 1),
    Among::new("issiu", -1, 1),
    Among::new("àssiu", -1, 1),
    Among::new("èssiu", -1, 1),
    Among::new("éssiu", -1, 1),
    Among::new("íssiu", -1, 1),
    Among::new("ïu", -1, 1),
    Among::new("ix", -1, 1),
    Among::new("eix", 265, 1),
    Among::new("ïx", -1, 1),
    Among::new("itz", -1, 1),
    Among::new("ià", -1, 1),
    Among::new("arà", -1, 1),
    Among::new("irà", -1, 1),
    Among::new("itzà", -1, 1),
    Among::new("ará", -1, 1),
    Among::new("erá", -1, 1),
    Among::new("irá", -1, 1),
    Among::new("irè", -1, 1),
    Among::new("aré", -1, 1),
    Among::new("eré", -1, 1),
    Among::new("iré", -1, 1),
    Among::new("í", -1, 1),
    Among::new("iï", -1, 1),
    Among::new("ió", -1, 1),
];

const A_4: &[Among] = &[
    Among::new("a", -1, 1),
    Among::new("e", -1, 1),
    Among::new("i", -1, 1),
    Among::new("ïn", -1, 1),
    Among::new("o", -1, 1),
    Among::new("ir", -1, 1),
    Among::new("s", -1, 1),
    Among::new("is", 6, 1),
    Among::new("os", 6, 1),
    Among::new("ïs", 6, 1),
    Among::new("it", -1, 1),
    Among::new("eu", -1, 1),
    Among::new("iu", -1, 1),
    Among::new("iqu", -1, 2),
    Among::new("itz", -1, 1),
    Among::new("à", -1, 1),
    Among::new("á", -1, 1),
    Among::new("é", -1, 1),
    Among::new("ì", -1, 1),
    Among::new("í", -1, 1),
    Among::new("ï", -1, 1),
    Among::new("ó", -1, 1),
];

const G_V: &[u8] = &[
    17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 129, 81, 6, 10,
];

/// The Snowball Catalan stemmer, Lucene's
/// `org.tartarus.snowball.ext.CatalanStemmer`.
#[derive(Clone, Debug)]
pub struct CatalanStemmer {
    program: Program,
    i_p2: isize,
    i_p1: isize,
}

impl CatalanStemmer {
    /// Creates the stemmer, as `new CatalanStemmer()`.
    pub fn new() -> Self {
        CatalanStemmer {
            program: Program::new(),
            i_p2: 0,
            i_p1: 0,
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
        self.r_mark_regions();
        self.program.set_limit_backward(self.program.cursor());
        self.program.set_cursor(self.program.limit());
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.limit() - self.program.cursor();
        self.r_attached_pronoun();
        self.program.set_cursor(self.program.limit() - v_1);
        #[allow(unused_mut)]
        let mut v_2: isize = self.program.limit() - self.program.cursor();
        'lab0: {
            'lab1: {
                #[allow(unused_mut)]
                let mut v_3: isize = self.program.limit() - self.program.cursor();
                'lab2: {
                    if !self.r_standard_suffix() {
                        break 'lab2;
                    }
                    break 'lab1;
                }
                self.program.set_cursor(self.program.limit() - v_3);
                if !self.r_verb_suffix() {
                    break 'lab0;
                }
            }
        }
        self.program.set_cursor(self.program.limit() - v_2);
        #[allow(unused_mut)]
        let mut v_4: isize = self.program.limit() - self.program.cursor();
        self.r_residual_suffix();
        self.program.set_cursor(self.program.limit() - v_4);
        self.program.set_cursor(self.program.limit_backward());
        #[allow(unused_mut)]
        let mut v_5: isize = self.program.cursor();
        self.r_cleaning();
        self.program.set_cursor(v_5);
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

    /// Lucene's `r_R2`.
    fn r_r2(&mut self) -> bool {
        return self.i_p2 <= self.program.cursor();
    }

    /// Lucene's `r_attached_pronoun`.
    fn r_attached_pronoun(&mut self) -> bool {
        self.program.set_ket();
        if self.program.find_among_b(A_1) == 0 {
            return false;
        }
        self.program.set_bra();
        if !self.r_r1() {
            return false;
        }
        self.program.slice_del();
        return true;
    }

    /// Lucene's `r_cleaning`.
    fn r_cleaning(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        '__loop1: loop {
            #[allow(unused_mut)]
            let mut v_1: isize = self.program.cursor();
            'lab0: {
                self.program.set_bra();
                among_var = self.program.find_among(A_0);
                self.program.set_ket();
                match among_var {
                    1 => {
                        self.program.slice_from("a");
                    }
                    2 => {
                        self.program.slice_from("e");
                    }
                    3 => {
                        self.program.slice_from("i");
                    }
                    4 => {
                        self.program.slice_from("o");
                    }
                    5 => {
                        self.program.slice_from("u");
                    }
                    6 => {
                        self.program.slice_from(".");
                    }
                    7 => {
                        if self.program.cursor() >= self.program.limit() {
                            break 'lab0;
                        }
                        self.program.inc_cursor();
                    }
                    _ => {}
                }
                continue '__loop1;
            }
            self.program.set_cursor(v_1);
            break;
        }
        return true;
    }

    /// Lucene's `r_mark_regions`.
    fn r_mark_regions(&mut self) -> bool {
        self.i_p1 = self.program.limit();
        self.i_p2 = self.program.limit();
        #[allow(unused_mut)]
        let mut v_1: isize = self.program.cursor();
        'lab0: {
            if !self.program.go_out_grouping(G_V, 97, 252) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 252) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p1 = self.program.cursor();
            if !self.program.go_out_grouping(G_V, 97, 252) {
                break 'lab0;
            }
            self.program.inc_cursor();
            if !self.program.go_in_grouping(G_V, 97, 252) {
                break 'lab0;
            }
            self.program.inc_cursor();
            self.i_p2 = self.program.cursor();
        }
        self.program.set_cursor(v_1);
        return true;
    }

    /// Lucene's `r_residual_suffix`.
    fn r_residual_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_4);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("ic");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_standard_suffix`.
    fn r_standard_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_2);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            3 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("log");
            }
            4 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_from("ic");
            }
            5 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_from("c");
            }
            _ => {}
        }
        return true;
    }

    /// Lucene's `r_verb_suffix`.
    fn r_verb_suffix(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut among_var: isize = 0;
        self.program.set_ket();
        among_var = self.program.find_among_b(A_3);
        if among_var == 0 {
            return false;
        }
        self.program.set_bra();
        match among_var {
            1 => {
                if !self.r_r1() {
                    return false;
                }
                self.program.slice_del();
            }
            2 => {
                if !self.r_r2() {
                    return false;
                }
                self.program.slice_del();
            }
            _ => {}
        }
        return true;
    }
}

impl Default for CatalanStemmer {
    fn default() -> Self {
        CatalanStemmer::new()
    }
}
