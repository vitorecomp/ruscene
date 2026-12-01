//! Translates a Snowball-generated Java stemmer (Lucene's
//! `org.tartarus.snowball.ext.*Stemmer`) into a Rust module for
//! `ruscene::analysis::snowball_gen`.
//!
//! Usage: translate <ClassName> <snake_name> <input.java> <output.rs>
//!
//! The generated Java is extremely regular (one statement per line, a fixed API
//! surface), so this is a small recursive-descent translator over a Java subset
//! rather than a general Java compiler. Anything it cannot parse is reported
//! loudly.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::exit;

fn fail(msg: &str) -> ! {
    eprintln!("translate: {msg}");
    exit(1);
}

// ---------------------------------------------------------------- model

struct AmongRow {
    s: String,
    substring_i: String,
    result: String,
    method: Option<String>,
}

struct Stemmer {
    class: String,
    snake: String,
    groups: Vec<(String, Vec<u8>)>,
    tables: Vec<(String, Vec<AmongRow>)>,
    ints: Vec<String>,
    bools: Vec<String>,
    slices: BTreeSet<String>,
    methods: BTreeMap<String, String>,
    callbacks: BTreeSet<String>,
    direct: BTreeSet<String>,
}

// ---------------------------------------------------------------- decoding

fn java_decode(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let hex: String = (0..4).filter_map(|_| chars.next()).collect();
                let code = u32::from_str_radix(&hex, 16).unwrap_or_else(|_| fail("bad \\u escape"));
                out.push(char::from_u32(code).unwrap_or_else(|| fail("bad \\u code point")));
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Escapes a decoded string back into a Rust string literal body.
fn rust_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

/// The Rust constant name for a Java `a_N` table or `g_x` grouping.
fn const_name(java: &str) -> String {
    java.to_uppercase()
}

/// The Rust identifier for a Java method or field name.
fn ident(name: &str) -> String {
    name.to_lowercase()
}

// ---------------------------------------------------------------- scanning

/// Splits `text` at the argument list of every `new Among(...)`, returning the
/// argument strings.
fn among_arguments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    let needle: Vec<char> = "new Among(".chars().collect();
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if bytes[i..i + needle.len()] == needle[..] {
            let mut depth = 1;
            let mut j = i + needle.len();
            let mut arg = String::new();
            let mut in_str = false;
            while j < bytes.len() {
                let c = bytes[j];
                if in_str {
                    arg.push(c);
                    if c == '"' && bytes[j - 1] != '\\' {
                        in_str = false;
                    }
                } else {
                    match c {
                        '"' => {
                            in_str = true;
                            arg.push(c);
                        }
                        '(' => {
                            depth += 1;
                            arg.push(c);
                        }
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                            arg.push(c);
                        }
                        _ => arg.push(c),
                    }
                }
                j += 1;
            }
            out.push(arg);
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Splits a call's argument string on top-level commas.
fn split_args(arg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut in_str = false;
    let mut cur = String::new();
    let mut prev = '\0';
    for c in arg.chars() {
        if in_str {
            cur.push(c);
            if c == '"' && prev != '\\' {
                in_str = false;
            }
        } else {
            match c {
                '"' => {
                    in_str = true;
                    cur.push(c);
                }
                '(' | '[' => {
                    depth += 1;
                    cur.push(c);
                }
                ')' | ']' => {
                    depth -= 1;
                    cur.push(c);
                }
                ',' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur = String::new();
                }
                _ => cur.push(c),
            }
        }
        prev = c;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Reads the `{ ... }` body starting at the `{` in `line` (or the following
/// lines), returning the joined text and the index after the closing `};`.
fn collect_braced(lines: &[String], start: usize) -> (String, usize) {
    let mut text = String::new();
    let mut depth = 0;
    let mut started = false;
    let mut i = start;
    while i < lines.len() {
        let line = &lines[i];
        for c in line.chars() {
            if !started {
                if c == '{' {
                    started = true;
                    depth = 1;
                }
                continue;
            }
            match c {
                '{' => {
                    depth += 1;
                    text.push(c);
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (text, i + 1);
                    }
                    text.push(c);
                }
                _ => text.push(c),
            }
        }
        if started {
            text.push('\n');
        }
        i += 1;
    }
    fail("unterminated braced block");
}

fn parse_among_row(arg: &str) -> AmongRow {
    let args = split_args(arg);
    let s = java_decode(args[0].trim_matches('"'));
    let method = args.get(3).map(|m| m.trim_matches('"').to_string());
    AmongRow {
        s,
        substring_i: args[1].clone(),
        result: args[2].clone(),
        method,
    }
}

fn stems_method(line: &str) -> Option<(String, bool)> {
    // `  private boolean r_xxx() {` / `  public boolean stem() {`
    let t = line.trim_end();
    if !t.ends_with("() {") {
        return None;
    }
    let t = t.trim_start();
    let rest = t
        .strip_prefix("private boolean ")
        .or_else(|| t.strip_prefix("public boolean "))?;
    let name = rest.strip_suffix("() {")?;
    if name == "equals" || name == "hashCode" {
        return None;
    }
    Some((name.to_string(), t.starts_with("public")))
}

fn parse(src: &str, class: &str, snake: &str) -> Stemmer {
    let lines: Vec<String> = src.lines().map(|l| l.to_string()).collect();
    let mut st = Stemmer {
        class: class.to_string(),
        snake: snake.to_string(),
        groups: Vec::new(),
        tables: Vec::new(),
        ints: Vec::new(),
        bools: Vec::new(),
        slices: BTreeSet::new(),
        methods: BTreeMap::new(),
        callbacks: BTreeSet::new(),
        direct: BTreeSet::new(),
    };
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim().to_string();
        if t.starts_with("private static final char[] g_") {
            let name = t
                .split_whitespace()
                .nth(4)
                .map(|w| w.trim_end_matches(" =").to_string())
                .unwrap_or_else(|| fail("bad grouping declaration"));
            let (body, next) = collect_braced(&lines, i);
            let values: Vec<u8> = body
                .split(',')
                .filter_map(|v| {
                    let v = v.trim();
                    if v.is_empty() {
                        None
                    } else {
                        Some(
                            v.parse::<u8>()
                                .unwrap_or_else(|_| fail("bad grouping value")),
                        )
                    }
                })
                .collect();
            st.groups.push((name, values));
            i = next;
            continue;
        }
        if t.starts_with("private static final Among[] a_") {
            let name = t
                .split_whitespace()
                .nth(4)
                .map(|w| w.trim_end_matches(" =").to_string())
                .unwrap_or_else(|| fail("bad among declaration"));
            let (body, next) = collect_braced(&lines, i);
            let rows: Vec<AmongRow> = among_arguments(&body)
                .iter()
                .map(|a| parse_among_row(a))
                .collect();
            for row in &rows {
                if let Some(m) = &row.method {
                    st.callbacks.insert(m.clone());
                }
            }
            st.tables.push((name, rows));
            i = next;
            continue;
        }
        if let Some(rest) = t.strip_prefix("private int ") {
            if let Some(name) = rest.strip_suffix(';') {
                if name.starts_with("I_") {
                    st.ints.push(name.to_string());
                }
            }
        }
        if let Some(rest) = t.strip_prefix("private boolean ") {
            if let Some(name) = rest.strip_suffix(';') {
                st.bools.push(name.to_string());
            }
        }
        if let Some(rest) = t.strip_prefix("private char[] ") {
            if let Some(name) = rest.split_whitespace().next() {
                st.slices.insert(name.to_string());
            }
        }
        if let Some((name, _public)) = stems_method(&lines[i]) {
            let (_, next) = collect_braced(&lines, i);
            let body = lines[i + 1..next - 1].join("\n");
            st.methods.insert(name, body);
            i = next;
            continue;
        }
        i += 1;
    }
    if st.methods.is_empty() {
        fail("no methods found");
    }
    // A method is also called directly (not only through an `Among` callback)
    // when `name()` occurs more than once — once in its declaration.
    let names: Vec<String> = st.methods.keys().cloned().collect();
    for name in names {
        if src.matches(&format!("{name}()")).count() > 1 {
            st.direct.insert(name);
        }
    }
    st
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        fail("usage: translate <ClassName> <snake_name> <input.java> <output.rs>");
    }
    let src = fs::read_to_string(&args[3]).unwrap_or_else(|e| fail(&format!("read: {e}")));
    let st = parse(&src, &args[1], &args[2]);
    let out = emit(&st);
    fs::write(&args[4], out).unwrap_or_else(|e| fail(&format!("write: {e}")));
    eprintln!(
        "translate: {} -> {} ({} tables, {} groups, {} methods, {} callbacks)",
        st.class,
        args[4],
        st.tables.len(),
        st.groups.len(),
        st.methods.len(),
        st.callbacks.len()
    );
}

fn emit(st: &Stemmer) -> String {
    let class = &st.class;
    let mut out = String::new();

    out.push_str(&format!(
        "//! The Snowball {class} stemmer, Lucene's\n\
         //! `org.tartarus.snowball.ext.{class}Stemmer`.\n\
         //!\n\
         //! Generated from Lucene's `{class}Stemmer.java` (itself generated from\n\
         //! Snowball 3.0.0), in `analysis::snowball_gen::{snake}`. The `Among`\n\
         //! tables are transcribed verbatim; the rule methods keep the generated\n\
         //! control flow.\n\
         #![allow(\n    clippy::needless_return,\n    clippy::collapsible_if,\n    clippy::collapsible_else_if,\n    clippy::collapsible_match,\n    clippy::single_match,\n    clippy::match_same_arms,\n    clippy::too_many_lines,\n    unused_assignments,\n    unused_mut,\n    unused_labels\n)]\n\n\
         use super::{{Among, Program}};\n\n",
        snake = st.snake
    ));

    for (name, rows) in &st.tables {
        out.push_str(&format!("const {}: &[Among] = &[\n", const_name(name)));
        for row in rows {
            let s = rust_escape(&row.s);
            match &row.method {
                None => out.push_str(&format!(
                    "    Among::new(\"{s}\", {}, {}),\n",
                    row.substring_i, row.result
                )),
                Some(m) => out.push_str(&format!(
                    "    Among::with_method(\"{s}\", {}, {}, {}),\n",
                    row.substring_i,
                    row.result,
                    ident(m)
                )),
            }
        }
        out.push_str("];\n\n");
    }

    for (name, values) in &st.groups {
        let joined: Vec<String> = values.iter().map(|v| v.to_string()).collect();
        out.push_str(&format!(
            "const {}: &[u8] = &[{}];\n\n",
            const_name(name),
            joined.join(", ")
        ));
    }

    out.push_str(&format!(
        "/// The Snowball {class} stemmer, Lucene's\n\
         /// `org.tartarus.snowball.ext.{class}Stemmer`.\n\
         #[derive(Clone, Debug)]\n\
         pub struct {class}Stemmer {{\n    program: Program,\n"
    ));
    for f in &st.ints {
        out.push_str(&format!("    {}: isize,\n", ident(f)));
    }
    for f in &st.bools {
        out.push_str(&format!("    {}: bool,\n", ident(f)));
    }
    out.push_str("}\n\n");

    out.push_str(&format!(
        "impl {class}Stemmer {{\n\
         \x20   /// Creates the stemmer, as `new {class}Stemmer()`.\n\
         \x20   pub fn new() -> Self {{\n\
         \x20       {class}Stemmer {{\n            program: Program::new(),\n"
    ));
    for f in &st.ints {
        out.push_str(&format!("            {}: 0,\n", ident(f)));
    }
    for f in &st.bools {
        out.push_str(&format!("            {}: false,\n", ident(f)));
    }
    out.push_str(
        "        }\n    }\n\n\
         \x20   /// Loads `word`, as `SnowballStemmer.setCurrent`.\n\
         \x20   pub fn set_current(&mut self, word: &str) {\n\
         \x20       self.program.set_current(word);\n    }\n\n\
         \x20   /// The stemmed word, as `SnowballStemmer.getCurrent`.\n\
         \x20   pub fn get_current(&self) -> String {\n\
         \x20       self.program.current_string()\n    }\n\n",
    );

    let stem = st.methods.get("stem").unwrap_or_else(|| fail("no stem()"));
    out.push_str("    /// Stems the current word, as `SnowballStemmer.stem`.\n");
    out.push_str("    pub fn stem(&mut self) -> bool {\n");
    out.push_str(&translate_body(st, stem, "self", 8));
    out.push_str("    }\n\n");

    out.push_str(
        "    /// Loads `term`, stems it, and returns the stem, as `SnowballFilter` does.\n\
         \x20   pub fn stem_str(term: &str) -> String {\n\
         \x20       let mut stemmer = Self::new();\n\
         \x20       stemmer.set_current(term);\n\
         \x20       stemmer.stem();\n\
         \x20       stemmer.get_current()\n    }\n",
    );

    for (name, body) in &st.methods {
        if name == "stem" {
            continue;
        }
        if st.callbacks.contains(name) {
            if st.direct.contains(name) {
                out.push_str(&format!(
                    "\n    /// Lucene's `{name}`.\n\
                     \x20   fn {}(&mut self) -> bool {{\n\
                     \x20       {}(&mut self.program)\n    }}\n",
                    ident(name),
                    ident(name)
                ));
            }
            continue;
        }
        out.push_str(&format!(
            "\n    /// Lucene's `{name}`.\n    fn {}(&mut self) -> bool {{\n",
            ident(name)
        ));
        out.push_str(&translate_body(st, body, "self", 8));
        out.push_str("    }\n");
    }

    out.push_str("}\n");

    out.push_str(&format!(
        "\nimpl Default for {class}Stemmer {{\n\
         \x20   fn default() -> Self {{\n        {class}Stemmer::new()\n    }}\n}}\n"
    ));

    for (name, body) in &st.methods {
        if name == "stem" || !st.callbacks.contains(name) {
            continue;
        }
        out.push_str(&format!(
            "\n/// Lucene's `{name}`, used as an `Among` callback.\n\
             fn {}(program: &mut Program) -> bool {{\n",
            ident(name)
        ));
        out.push_str(&translate_body(st, body, "program", 4));
        out.push_str("}\n");
    }

    out
}

/// Rewrites the two idioms the generated code uses that have no direct Rust
/// shape: the `substring` capture (`slice_check`/`copyOfRange`/`arraycopy`) and
/// `new CharArraySequence(...)`.
fn preprocess(body: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        let indent: String = lines[i].chars().take_while(|c| c.is_whitespace()).collect();
        if t.starts_with("if (S_") && t.ends_with(".length < ket - bra) {") {
            let name = t["if (".len()..t.len() - ".length < ket - bra) {".len()].to_string();
            i += 5;
            if i < lines.len() && lines[i].trim().starts_with("LS_") {
                i += 1;
            }
            out.push_str(&format!("{indent}SNAP {name};\n"));
            continue;
        }
        if t.starts_with("LS_") || t.starts_with("System.arraycopy(") {
            i += 1;
            continue;
        }
        if t.starts_with("S_") && t.contains("Arrays.copyOfRange(") {
            let name = t.split_whitespace().next().unwrap_or("").to_string();
            out.push_str(&format!("{indent}SNAP {name};\n"));
            i += 1;
            continue;
        }
        let mut line = rewrite_charseq(lines[i]);
        if line.trim() == "slice_check();" {
            // `slice_check` is only ever the preamble of the capture idiom.
            line = String::new();
        }
        out.push_str(line.trim_end());
        out.push('\n');
        i += 1;
    }
    out
}

fn rewrite_charseq(line: &str) -> String {
    let needle = "new CharArraySequence(";
    let mut out = String::new();
    let mut rest = line;
    while let Some(pos) = rest.find(needle) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + needle.len()..];
        let end = after.find(')').unwrap_or(after.len());
        let first = after[..end].split(',').next().unwrap_or("").trim();
        out.push_str(&format!("SEQ_{first}"));
        rest = &after[(end + 1).min(after.len())..];
    }
    out.push_str(rest);
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Num(String),
    Str(String),
    P(String),
}

fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            let mut raw = String::new();
            while j < cs.len() {
                if cs[j] == '\\' && j + 1 < cs.len() {
                    raw.push(cs[j]);
                    raw.push(cs[j + 1]);
                    j += 2;
                    continue;
                }
                if cs[j] == '"' {
                    break;
                }
                raw.push(cs[j]);
                j += 1;
            }
            out.push(Tok::Str(java_decode(&raw)));
            i = j + 1;
            continue;
        }
        if c.is_ascii_digit() {
            let mut n = String::new();
            while i < cs.len() && cs[i].is_ascii_digit() {
                n.push(cs[i]);
                i += 1;
            }
            out.push(Tok::Num(n));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut n = String::new();
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                n.push(cs[i]);
                i += 1;
            }
            out.push(Tok::Id(n));
            continue;
        }
        let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
        if ["==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "++", "--"].contains(&two.as_str()) {
            out.push(Tok::P(two));
            i += 2;
            continue;
        }
        out.push(Tok::P(c.to_string()));
        i += 1;
    }
    out
}

struct Tr<'a> {
    toks: Vec<Tok>,
    pos: usize,
    receiver: &'a str,
    st: &'a Stemmer,
    /// Method-local variables: the generated stemmers declare a handful of
    /// `int`/`boolean` locals (some named `B_*`, e.g. Dutch's `B_stemmed`), which
    /// shadow nothing but must not become struct fields.
    locals: BTreeSet<String>,
    /// Labels of the loops currently open, innermost last, so `continue` can
    /// name the loop it belongs to (Rust forbids unlabeled `continue` across a
    /// labeled block).
    loops: Vec<String>,
    loop_seq: usize,
    out: String,
    indent: usize,
    pending: Option<String>,
}

/// The `int`/`boolean` locals a method declares, as the generated Java writes
/// them (`    int among_var;`, `      boolean B_x = false;`).
fn locals_of(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in body.lines() {
        let t = line.trim();
        for kw in ["int ", "boolean "] {
            if let Some(rest) = t.strip_prefix(kw) {
                let name = rest.split(['=', ';', ',']).next().unwrap_or("").trim();
                if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    out.insert(name.to_string());
                }
            }
        }
    }
    out
}

fn translate_body(st: &Stemmer, body: &str, receiver: &str, base: usize) -> String {
    let pre = preprocess(body);
    let toks = lex(&pre);
    let mut tr = Tr {
        toks,
        pos: 0,
        receiver,
        st,
        locals: locals_of(body),
        loops: Vec::new(),
        loop_seq: 0,
        out: String::new(),
        indent: base,
        pending: None,
    };
    while tr.pos < tr.toks.len() {
        tr.stmt(false);
    }
    tr.out
}

impl<'a> Tr<'a> {
    fn prog(&self) -> &'static str {
        if self.receiver == "self" {
            "self.program"
        } else {
            "program"
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.toks.get(self.pos + n)
    }

    fn next(&mut self) -> Tok {
        let t = self
            .toks
            .get(self.pos)
            .cloned()
            .unwrap_or_else(|| fail("unexpected eof"));
        self.pos += 1;
        t
    }

    fn is_p(&self, p: &str) -> bool {
        matches!(self.peek(), Some(Tok::P(x)) if x == p)
    }

    fn is_id(&self, id: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == id)
    }

    fn expect_p(&mut self, p: &str) {
        if !self.is_p(p) {
            fail(&format!("expected `{p}`, found {:?}", self.peek()));
        }
        self.pos += 1;
    }

    fn emit(&mut self, line: &str) {
        let prefix = self.pending.take().unwrap_or_default();
        let pad = " ".repeat(self.indent);
        if line.is_empty() {
            self.out.push('\n');
            return;
        }
        self.out.push_str(&format!("{pad}{prefix}{line}\n"));
    }

    fn block(&mut self) {
        self.expect_p("{");
        self.emit("{");
        self.indent += 4;
        while !self.is_p("}") {
            self.stmt(false);
        }
        self.indent -= 4;
        self.expect_p("}");
        self.emit("}");
    }

    /// Parses the body of a control structure, consuming its braces.
    fn body(&mut self) {
        if self.is_p("{") {
            self.expect_p("{");
            while !self.is_p("}") {
                self.stmt(false);
            }
            self.expect_p("}");
        } else {
            self.stmt(false);
        }
    }

    fn stmt(&mut self, in_case: bool) {
        let label = match (self.peek(), self.peek_at(1)) {
            (Some(Tok::Id(name)), Some(Tok::P(c))) if c == ":" => Some(name.clone()),
            _ => None,
        };
        if let Some(name) = label {
            self.pos += 2;
            self.pending = Some(format!("'{name}: "));
            self.stmt(in_case);
            return;
        }
        let t = self
            .peek()
            .cloned()
            .unwrap_or_else(|| fail("statement eof"));
        match &t {
            Tok::P(p) if p == "{" => self.block(),
            Tok::P(p) if p == ";" => self.pos += 1,
            Tok::Id(id) => match id.as_str() {
                "if" => self.if_stmt(),
                "while" => self.while_stmt(),
                "for" => self.for_stmt(),
                "switch" => self.switch_stmt(),
                "break" => {
                    self.pos += 1;
                    if self.is_p(";") {
                        self.pos += 1;
                        if !in_case {
                            self.emit("break;");
                        }
                    } else {
                        let lab = match self.next() {
                            Tok::Id(l) => l,
                            _ => fail("bad break label"),
                        };
                        self.expect_p(";");
                        self.emit(&format!("break '{lab};"));
                    }
                }
                "continue" => {
                    self.pos += 1;
                    self.expect_p(";");
                    let label = match self.loops.last() {
                        Some(l) => l.clone(),
                        None => fail("`continue` outside a loop"),
                    };
                    self.emit(&format!("continue {label};"));
                }
                "return" => {
                    self.pos += 1;
                    if self.is_p(";") {
                        self.pos += 1;
                        self.emit("return;");
                    } else {
                        let e = self.expr();
                        self.expect_p(";");
                        self.emit(&format!("return {e};"));
                    }
                }
                "int" => self.decl(false),
                "boolean" => self.decl(true),
                "SNAP" => {
                    self.pos += 1;
                    let name = match self.next() {
                        Tok::Id(n) => n,
                        _ => fail("bad SNAP"),
                    };
                    self.expect_p(";");
                    self.emit(&format!(
                        "let {} = {}.slice_chars();",
                        ident(&name),
                        self.prog()
                    ));
                }
                _ => self.assign_or_call(),
            },
            other => fail(&format!("unexpected statement {other:?}")),
        }
    }

    fn if_stmt(&mut self) {
        self.pos += 1;
        self.expect_p("(");
        let cond = self.expr();
        self.expect_p(")");
        self.emit(&format!("if {cond} {{"));
        self.indent += 4;
        self.body();
        self.indent -= 4;
        if self.is_id("else") {
            self.pos += 1;
            self.emit("} else {");
            self.indent += 4;
            self.body();
            self.indent -= 4;
        }
        self.emit("}");
    }

    /// The label to give a loop, and the label text to emit before it. Uses the
    /// label pending from an enclosing `labN:` if one is there (the generated
    /// code always writes `labN:\nwhile (true) {`), else mints a fresh one.
    fn loop_label(&mut self) -> (String, String) {
        match self.pending.take() {
            Some(p) => (p.trim_end_matches(": ").to_string(), p),
            None => {
                self.loop_seq += 1;
                let label = format!("'__loop{}", self.loop_seq);
                (label.clone(), format!("{label}: "))
            }
        }
    }

    fn while_stmt(&mut self) {
        self.pos += 1;
        self.expect_p("(");
        let cond = self.expr();
        self.expect_p(")");
        let (label, prefix) = self.loop_label();
        self.pending = Some(prefix);
        if cond == "true" {
            // `clippy::while_true` would reject `while true`.
            self.emit("loop {");
        } else {
            self.emit(&format!("while {cond} {{"));
        }
        self.indent += 4;
        self.loops.push(label);
        self.body();
        self.loops.pop();
        self.indent -= 4;
        self.emit("}");
    }

    fn for_stmt(&mut self) {
        self.pos += 1;
        self.expect_p("(");
        self.pos += 1; // int
        let name = match self.next() {
            Tok::Id(n) => n,
            _ => fail("bad for variable"),
        };
        self.expect_p("=");
        let init = self.expr();
        self.expect_p(";");
        let cond = self.expr();
        self.expect_p(";");
        self.pos += 1; // repeated variable
        self.expect_p("--");
        self.expect_p(")");
        self.emit(&format!(
            "#[allow(unused_mut)] let mut {}: isize = {init};",
            ident(&name)
        ));
        let (label, prefix) = self.loop_label();
        self.pending = Some(prefix);
        self.emit(&format!("while {cond} {{"));
        self.indent += 4;
        self.loops.push(label);
        let mark = self.out.len();
        self.body();
        if self.out[mark..].contains("continue ") {
            fail("`continue` inside a for loop would skip the update");
        }
        self.emit(&format!("{} -= 1;", ident(&name)));
        self.loops.pop();
        self.indent -= 4;
        self.emit("}");
    }

    fn switch_stmt(&mut self) {
        self.pos += 1;
        self.expect_p("(");
        let scrutinee = self.expr();
        self.expect_p(")");
        self.expect_p("{");
        self.emit(&format!("match {scrutinee} {{"));
        self.indent += 4;
        let mut seen_default = false;
        while !self.is_p("}") {
            if self.is_id("default") {
                self.pos += 2;
                seen_default = true;
                self.emit("_ => {");
            } else {
                self.pos += 1; // case
                let n = match self.next() {
                    Tok::Num(n) => n,
                    _ => fail("bad case label"),
                };
                self.expect_p(":");
                self.emit(&format!("{n} => {{"));
            }
            self.indent += 4;
            while !self.is_p("}") && !self.is_id("case") && !self.is_id("default") {
                if self.is_id("break") && matches!(self.peek_at(1), Some(Tok::P(p)) if p == ";") {
                    self.pos += 2;
                    break;
                }
                self.stmt(true);
            }
            self.indent -= 4;
            self.emit("}");
        }
        if !seen_default {
            self.emit("_ => {}");
        }
        self.indent -= 4;
        self.expect_p("}");
        self.emit("}");
    }

    fn decl(&mut self, is_bool: bool) {
        self.pos += 1;
        let name = match self.next() {
            Tok::Id(n) => n,
            _ => fail("bad declaration"),
        };
        let init = if self.is_p("=") {
            self.pos += 1;
            self.expr()
        } else if is_bool {
            "false".to_string()
        } else {
            "0".to_string()
        };
        self.expect_p(";");
        let ty = if is_bool { "bool" } else { "isize" };
        self.emit(&format!(
            "#[allow(unused_mut)] let mut {}: {ty} = {init};",
            ident(&name)
        ));
    }

    fn assign_or_call(&mut self) {
        let name = match self.peek().cloned() {
            Some(Tok::Id(n)) => n,
            other => fail(&format!("unexpected {other:?}")),
        };
        let op = match self.peek_at(1) {
            Some(Tok::P(p)) if p == "=" || p == "+=" || p == "-=" => Some(p.clone()),
            _ => None,
        };
        if let Some(op) = op {
            self.pos += 2;
            if op == "=" && (name == "bra" || name == "ket") {
                if !self.is_id("cursor") {
                    fail("only `bra = cursor`/`ket = cursor` are supported");
                }
                self.pos += 1;
                self.expect_p(";");
                let setter = if name == "bra" { "set_bra" } else { "set_ket" };
                self.emit(&format!("{}.{setter}();", self.prog()));
                return;
            }
            let rhs = self.expr();
            self.expect_p(";");
            match op.as_str() {
                "=" => self.assign(&name, &rhs),
                "+=" => {
                    let lv = self.lvalue(&name);
                    self.emit(&format!("{lv} += {rhs};"));
                }
                "-=" => {
                    let lv = self.lvalue(&name);
                    self.emit(&format!("{lv} -= {rhs};"));
                }
                _ => fail("bad assignment operator"),
            }
            return;
        }
        let incdec = match self.peek_at(1) {
            Some(Tok::P(p)) if p == "++" => Some(true),
            Some(Tok::P(p)) if p == "--" => Some(false),
            _ => None,
        };
        if let Some(inc) = incdec {
            self.pos += 2;
            self.expect_p(";");
            if name == "cursor" {
                let m = if inc { "inc_cursor" } else { "dec_cursor" };
                self.emit(&format!("{}.{m}();", self.prog()));
            } else {
                let lv = self.lvalue(&name);
                self.emit(&format!("{lv} {} 1;", if inc { "+=" } else { "-=" }));
            }
            return;
        }
        self.pos += 1;
        let call = self.call(&name);
        self.expect_p(";");
        self.emit(&format!("{call};"));
    }
    fn assign(&mut self, name: &str, rhs: &str) {
        match name {
            "cursor" => self.emit(&format!("{}.set_cursor({rhs});", self.prog())),
            "limit_backward" => self.emit(&format!("{}.set_limit_backward({rhs});", self.prog())),
            n if self.locals.contains(n) => self.emit(&format!("{} = {rhs};", ident(n))),
            n if n.starts_with("I_") => self.emit(&format!("self.{} = {rhs};", ident(n))),
            n if n.starts_with("B_") => self.emit(&format!("self.{} = {rhs};", ident(n))),
            n if n.starts_with("S_") || n.starts_with("LS_") => fail("unexpected slice assignment"),
            n => self.emit(&format!("{} = {rhs};", ident(n))),
        }
    }

    fn lvalue(&self, name: &str) -> String {
        if self.locals.contains(name) {
            return ident(name);
        }
        match name {
            n if n.starts_with("I_") => format!("self.{}", ident(n)),
            n if n.starts_with("B_") => format!("self.{}", ident(n)),
            n => ident(n),
        }
    }

    fn expr(&mut self) -> String {
        self.or_expr()
    }

    fn or_expr(&mut self) -> String {
        let mut s = self.and_expr();
        while self.is_p("||") {
            self.pos += 1;
            s = format!("{} || {}", s, self.and_expr());
        }
        s
    }

    fn and_expr(&mut self) -> String {
        let mut s = self.cmp_expr();
        while self.is_p("&&") {
            self.pos += 1;
            s = format!("{} && {}", s, self.cmp_expr());
        }
        s
    }

    fn cmp_expr(&mut self) -> String {
        let lhs = self.add_expr();
        for op in ["==", "!=", "<=", ">=", "<", ">"] {
            if self.is_p(op) {
                self.pos += 1;
                let rhs = self.add_expr();
                return format!("{lhs} {op} {rhs}");
            }
        }
        lhs
    }

    fn add_expr(&mut self) -> String {
        let mut s = self.unary();
        while self.is_p("+") || self.is_p("-") {
            let op = if self.is_p("+") { "+" } else { "-" };
            self.pos += 1;
            s = format!("{} {} {}", s, op, self.unary());
        }
        s
    }

    fn unary(&mut self) -> String {
        if self.is_p("!") {
            self.pos += 1;
            return format!("!{}", self.unary());
        }
        self.atom()
    }

    fn atom(&mut self) -> String {
        match self.next() {
            Tok::Num(n) => n,
            Tok::Str(s) => format!("\"{}\"", rust_escape(&s)),
            Tok::P(p) if p == "(" => {
                let e = self.expr();
                self.expect_p(")");
                format!("({e})")
            }
            Tok::Id(name) => {
                if self.is_p("(") {
                    self.call(&name)
                } else {
                    self.name_expr(&name)
                }
            }
            other => fail(&format!("bad expression atom {other:?}")),
        }
    }

    fn name_expr(&self, name: &str) -> String {
        match name {
            "cursor" => format!("{}.cursor()", self.prog()),
            "limit" => format!("{}.limit()", self.prog()),
            "limit_backward" => format!("{}.limit_backward()", self.prog()),
            "length" => format!("{}.length()", self.prog()),
            "bra" => format!("{}.bra()", self.prog()),
            "ket" => format!("{}.ket()", self.prog()),
            n if self.locals.contains(n) => ident(n),
            n if n.starts_with("I_") => match self.receiver {
                "self" => format!("self.{}", ident(n)),
                _ => fail("I_ field used in a callback"),
            },
            n if n.starts_with("B_") => match self.receiver {
                "self" => format!("self.{}", ident(n)),
                _ => fail("B_ field used in a callback"),
            },
            n if n.starts_with("SEQ_") => format!("&{}", ident(&n[4..])),
            "true" | "false" => name.to_string(),
            n => ident(n),
        }
    }

    /// Translates a call, the `(` already consumed.
    fn call(&mut self, name: &str) -> String {
        self.expect_p("(");
        let prog = self.prog();
        match name {
            "find_among" | "find_among_b" => {
                let arg = match self.next() {
                    Tok::Id(n) => const_name(&n),
                    _ => fail("bad find_among argument"),
                };
                self.expect_p(")");
                format!("{prog}.{name}({arg})")
            }
            "in_grouping" | "go_in_grouping" | "in_grouping_b" | "go_in_grouping_b"
            | "out_grouping" | "go_out_grouping" | "out_grouping_b" | "go_out_grouping_b" => {
                let g = match self.next() {
                    Tok::Id(n) => const_name(&n),
                    _ => fail("bad grouping argument"),
                };
                self.expect_p(",");
                let min = self.expr();
                self.expect_p(",");
                let max = self.expr();
                self.expect_p(")");
                format!("{prog}.{name}({g}, {min}, {max})")
            }
            "slice_from" => {
                let s = self.str_arg();
                self.expect_p(")");
                format!("{prog}.slice_from({s})")
            }
            "slice_del" => {
                self.expect_p(")");
                format!("{prog}.slice_del()")
            }
            "slice_check" => {
                self.expect_p(")");
                format!("{prog}.slice_check()")
            }
            "eq_s" | "eq_s_b" => {
                if let Some(seq) = self.seq_arg() {
                    self.expect_p(")");
                    return format!("{prog}.{}_chars(&{})", name, ident(&seq));
                }
                let s = self.str_arg();
                self.expect_p(")");
                format!("{prog}.{name}({s})")
            }
            "insert" => {
                let a = self.expr();
                self.expect_p(",");
                let b = self.expr();
                self.expect_p(",");
                if let Some(seq) = self.seq_arg() {
                    self.expect_p(")");
                    return format!("{prog}.insert_chars({a}, {b}, &{})", ident(&seq));
                }
                let s = self.str_arg();
                self.expect_p(")");
                format!("{prog}.insert({a}, {b}, {s})")
            }
            _ if name.starts_with("r_") => {
                let args = self.expr_list();
                self.expect_p(")");
                format!("self.{}({})", ident(name), args.join(", "))
            }
            other => fail(&format!("unknown call `{other}`")),
        }
    }

    fn seq_arg(&mut self) -> Option<String> {
        match self.peek() {
            Some(Tok::Id(n)) if n.starts_with("SEQ_") => {
                let out = n[4..].to_string();
                self.pos += 1;
                Some(out)
            }
            _ => None,
        }
    }

    fn str_arg(&mut self) -> String {
        match self.next() {
            Tok::Str(s) => format!("\"{}\"", rust_escape(&s)),
            other => fail(&format!("expected a string, found {other:?}")),
        }
    }

    fn expr_list(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        if self.is_p(")") {
            return out;
        }
        out.push(self.expr());
        while self.is_p(",") {
            self.pos += 1;
            out.push(self.expr());
        }
        out
    }
}
