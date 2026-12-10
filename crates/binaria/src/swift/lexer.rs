// A Swift lexer: enough of the language to read real apps reliably
// (strings with interpolation, multi-line and raw strings, nested comments,
// attributes, operators), keeping line numbers for reports.

use crate::js;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ident,
    Keyword,
    Number,
    Str,
    Punct,
    Attr,
    Directive,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Ident => "ident",
            Kind::Keyword => "keyword",
            Kind::Number => "number",
            Kind::Str => "string",
            Kind::Punct => "punct",
            Kind::Attr => "attr",
            Kind::Directive => "directive",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    /// For strings: the literal's source text, quotes included.
    pub text: String,
    pub line: usize,
    /// For strings without interpolation: the decoded value.
    pub value: Option<String>,
    /// For strings: whether it's a `"""` multi-line string.
    pub multiline: Option<bool>,
}

impl Token {
    pub fn is(&self, kind: Kind, text: &str) -> bool {
        self.kind == kind && self.text == text
    }
    pub fn punct(&self, text: &str) -> bool {
        self.is(Kind::Punct, text)
    }
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "kind": self.kind.name(), "text": self.text, "line": self.line });
        if self.kind == Kind::Str {
            let o = v.as_object_mut().unwrap();
            if let Some(val) = &self.value {
                o.insert("value".into(), Value::String(val.clone()));
            }
            o.insert(
                "multiline".into(),
                Value::Bool(self.multiline.unwrap_or(false)),
            );
        }
        v
    }
}

pub fn tokens_json(ts: &[Token]) -> Value {
    Value::Array(ts.iter().map(Token::to_json).collect())
}

const KEYWORDS: &[&str] = &[
    "associatedtype",
    "class",
    "deinit",
    "enum",
    "extension",
    "fileprivate",
    "func",
    "import",
    "init",
    "inout",
    "internal",
    "let",
    "open",
    "operator",
    "private",
    "protocol",
    "public",
    "rethrows",
    "static",
    "struct",
    "subscript",
    "typealias",
    "var",
    "break",
    "case",
    "continue",
    "default",
    "defer",
    "do",
    "else",
    "fallthrough",
    "for",
    "guard",
    "if",
    "in",
    "repeat",
    "return",
    "switch",
    "where",
    "while",
    "as",
    "catch",
    "false",
    "is",
    "nil",
    "self",
    "Self",
    "super",
    "throw",
    "throws",
    "true",
    "try",
    "await",
    "async",
    "some",
    "any",
    "mutating",
    "final",
    "override",
    "lazy",
    "weak",
    "convenience",
    "required",
    "nonisolated",
    "actor",
];

// Longest first, so "..<" wins over ".." and "===" over "==".
const PUNCT: &[&str] = &[
    "...", "..<", "===", "!==", "&&=", "||=", "<<=", ">>=", "->", "==", "!=", "<=", ">=", "&&",
    "||", "+=", "-=", "*=", "/=", "%=", "??", "?.", "<<", ">>", "&+", "&-", "(", ")", "[", "]",
    "{", "}", ",", ":", ";", ".", "=", "+", "-", "*", "/", "%", "<", ">", "!", "?", "&", "|", "^",
    "~",
];

fn is_id_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$' || c as u32 >= 0xC0
}

fn is_id(c: char) -> bool {
    is_id_start(c) || c.is_ascii_digit()
}

fn starts(s: &[char], i: usize, pat: &str) -> bool {
    pat.chars().enumerate().all(|(k, p)| s.get(i + k) == Some(&p))
}

fn count(s: &[char], i: usize, ok: impl Fn(char) -> bool) -> usize {
    s[i.min(s.len())..].iter().take_while(|c| ok(**c)).count()
}

/// Length of the number literal at `i`: 12, 1_000, 0.5, 1e-3, 0xFF, 0b1, 0o7.
fn number_len(s: &[char], i: usize) -> usize {
    let at = |k: usize| s.get(k).copied().unwrap_or('\0');
    let hex = |c: char| c.is_ascii_hexdigit() || c == '_';
    let dec = |c: char| c.is_ascii_digit() || c == '_';
    if at(i) == '0' && at(i + 1) == 'x' {
        let h = count(s, i + 2, hex);
        if h > 0 {
            let mut j = i + 2 + h;
            if at(j) == '.' {
                let f = count(s, j + 1, hex);
                if f > 0 {
                    j += 1 + f;
                }
            }
            if at(j) == 'p' || at(j) == 'P' {
                let mut k = j + 1;
                if at(k) == '+' || at(k) == '-' {
                    k += 1;
                }
                let d = count(s, k, |c| c.is_ascii_digit());
                if d > 0 {
                    j = k + d;
                }
            }
            return j - i;
        }
    }
    if at(i) == '0' && at(i + 1) == 'b' {
        let b = count(s, i + 2, |c| c == '0' || c == '1' || c == '_');
        if b > 0 {
            return 2 + b;
        }
    }
    if at(i) == '0' && at(i + 1) == 'o' {
        let o = count(s, i + 2, |c| ('0'..='7').contains(&c) || c == '_');
        if o > 0 {
            return 2 + o;
        }
    }
    let mut j = i + 1 + count(s, i + 1, dec);
    if at(j) == '.' && at(j + 1).is_ascii_digit() {
        j += 2 + count(s, j + 2, dec);
    }
    if at(j) == 'e' || at(j) == 'E' {
        let mut k = j + 1;
        if at(k) == '+' || at(k) == '-' {
            k += 1;
        }
        let d = count(s, k, |c| c.is_ascii_digit());
        if d > 0 {
            j = k + d;
        }
    }
    j - i
}

pub fn lex(src: &str) -> Vec<Token> {
    let s: Vec<char> = src.chars().collect();
    let n = s.len();
    let text = |a: usize, b: usize| -> String { s[a.min(n)..b.min(n)].iter().collect() };
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let tok = |kind: Kind, text: String, line: usize| Token {
        kind,
        text,
        line,
        value: None,
        multiline: None,
    };

    while i < n {
        let c = s[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            continue;
        }

        // Comments (block comments nest in Swift).
        if c == '/' && s.get(i + 1) == Some(&'/') {
            while i < n && s[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && s.get(i + 1) == Some(&'*') {
            let mut depth = 1;
            i += 2;
            while i < n && depth > 0 {
                if s[i] == '/' && s.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if s[i] == '*' && s.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if s[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }

        // Strings: #"raw"#, """multi""", "plain", with \( interpolation ).
        let raw = c == '#'
            && (1..8)
                .any(|h| (0..h).all(|k| s.get(i + k) == Some(&'#')) && s.get(i + h) == Some(&'"'));
        if c == '"' || raw {
            let (start, start_line) = (i, line);
            let mut hashes = 0;
            while s.get(i) == Some(&'#') {
                hashes += 1;
                i += 1;
            }
            let multi = starts(&s, i, "\"\"\"");
            let quote = if multi { "\"\"\"" } else { "\"" };
            i += quote.len();
            let close = format!("{quote}{}", "#".repeat(hashes));
            let escape = format!("\\{}", "#".repeat(hashes));
            let esc_len = escape.chars().count();
            let mut value = String::new();
            let mut interpolated = false;
            while i < n && !starts(&s, i, &close) {
                if starts(&s, i, &escape) {
                    let j = i + esc_len;
                    let e = s.get(j).copied();
                    if e == Some('(') {
                        // Interpolation: skip the balanced expression.
                        interpolated = true;
                        let (mut depth, mut k) = (1, j + 1);
                        while k < n && depth > 0 {
                            match s[k] {
                                '(' => depth += 1,
                                ')' => depth -= 1,
                                '\n' => line += 1,
                                _ => {}
                            }
                            k += 1;
                        }
                        i = k;
                        continue;
                    }
                    if e == Some('u') && s.get(j + 1) == Some(&'{') {
                        let end = (j..n).find(|&k| s[k] == '}').unwrap_or(n);
                        let hex = text(j + 2, end);
                        value.push(
                            u32::from_str_radix(&hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                                .unwrap_or('\u{fffd}'),
                        );
                        i = end + 1;
                        continue;
                    }
                    if e == Some('\n') && multi {
                        // Line continuation.
                        line += 1;
                        i = j + 1;
                        continue;
                    }
                    match e {
                        Some('n') => value.push('\n'),
                        Some('t') => value.push('\t'),
                        Some('r') => value.push('\r'),
                        Some('0') => value.push('\0'),
                        Some(x) => value.push(x),
                        None => {}
                    }
                    i = j + 1;
                    continue;
                }
                // Swift reads a CRLF line ending inside a literal as "\n".
                if s[i] == '\r' && s.get(i + 1) == Some(&'\n') {
                    i += 1;
                    continue;
                }
                if s[i] == '\n' {
                    line += 1;
                }
                value.push(s[i]);
                i += 1;
            }
            i += close.len();
            if multi {
                value = dedent_multiline(&value);
            }
            out.push(Token {
                kind: Kind::Str,
                text: text(start, i),
                line: start_line,
                value: if interpolated { None } else { Some(value) },
                multiline: Some(multi),
            });
            continue;
        }

        if c.is_ascii_digit() {
            let len = number_len(&s, i);
            out.push(tok(Kind::Number, text(i, i + len), line));
            i += len;
            continue;
        }

        // Attributes (@State, @MainActor) and directives (#if, #expect, #Preview).
        if (c == '@' || c == '#') && s.get(i + 1).is_some_and(|x| is_id_start(*x)) {
            let mut j = i + 1;
            while j < n && is_id(s[j]) {
                j += 1;
            }
            out.push(tok(
                if c == '@' {
                    Kind::Attr
                } else {
                    Kind::Directive
                },
                text(i, j),
                line,
            ));
            i = j;
            continue;
        }

        // Identifiers, keywords, `escaped` identifiers, $0 shorthand.
        if is_id_start(c) || c == '`' {
            let mut j = i;
            if c == '`' {
                j = ((i + 1)..n)
                    .find(|&k| s[k] == '`')
                    .map(|k| k + 1)
                    .unwrap_or(n);
            } else {
                while j < n && is_id(s[j]) {
                    j += 1;
                }
            }
            let t: String = text(i, j).replace('`', "");
            let kind = if c != '`' && KEYWORDS.contains(&t.as_str()) {
                Kind::Keyword
            } else {
                Kind::Ident
            };
            out.push(tok(kind, t, line));
            i = j;
            continue;
        }

        match PUNCT.iter().find(|op| starts(&s, i, op)) {
            Some(p) => {
                out.push(tok(Kind::Punct, p.to_string(), line));
                i += p.len();
            }
            None => {
                out.push(tok(Kind::Punct, c.to_string(), line));
                i += 1;
            }
        }
    }
    out
}

// Swift strips the closing delimiter's indentation from every line of a
// multi-line string, and the newlines right after the opening and before
// the closing quotes.
fn dedent_multiline(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.split('\n').collect();
    if js::trim(lines[0]).is_empty() {
        lines.remove(0);
    }
    let Some(last) = lines.last().copied() else {
        return String::new();
    };
    let blank = last.chars().all(js::is_space);
    let indent = if blank { last.chars().count() } else { 0 };
    if blank {
        lines.pop();
    }
    lines
        .iter()
        .map(|l| {
            let lead = l.chars().count() - js::trim_start(l).chars().count();
            l.chars().skip(indent.min(lead)).collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Index of the token closing the bracket opened at `open`.
pub fn matching(tokens: &[Token], open: usize) -> usize {
    let last = tokens.len().saturating_sub(1);
    let Some(o) = tokens.get(open) else {
        return last;
    };
    let want = match o.text.as_str() {
        "(" => Some(")"),
        "[" => Some("]"),
        "{" => Some("}"),
        _ => None,
    };
    let mut depth = 0;
    for (k, t) in tokens.iter().enumerate().skip(open) {
        if t.kind != Kind::Punct {
            continue;
        }
        if t.text == o.text {
            depth += 1;
        } else if Some(t.text.as_str()) == want {
            depth -= 1;
            if depth == 0 {
                return k;
            }
        }
    }
    last
}

pub fn opens(t: &Token) -> bool {
    t.kind == Kind::Punct && "([{".contains(t.text.as_str())
}

pub fn closes(t: &Token) -> bool {
    t.kind == Kind::Punct && ")]}".contains(t.text.as_str())
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub label: Option<String>,
    pub tokens: Vec<Token>,
}

/// Splits a call's arguments (tokens between its brackets) at top-level commas, with labels.
pub fn split_args(tokens: &[Token], open: usize) -> Vec<Arg> {
    let close = matching(tokens, open);
    let mut args = Vec::new();
    let mut cur: Vec<Token> = Vec::new();
    let mut depth = 0i32;
    for t in tokens.iter().take(close).skip(open + 1) {
        if opens(t) {
            depth += 1;
        }
        if closes(t) {
            depth -= 1;
        }
        if depth == 0 && t.punct(",") {
            args.push(labelled(std::mem::take(&mut cur)));
            continue;
        }
        cur.push(t.clone());
    }
    if !cur.is_empty() {
        args.push(labelled(cur));
    }
    args
}

fn labelled(ts: Vec<Token>) -> Arg {
    if ts.len() > 2 && matches!(ts[0].kind, Kind::Ident | Kind::Keyword) && ts[1].punct(":") {
        return Arg {
            label: Some(ts[0].text.clone()),
            tokens: ts[2..].to_vec(),
        };
    }
    Arg {
        label: None,
        tokens: ts,
    }
}

/// Source-like text of a token run, for reports.
pub fn show(ts: &[Token]) -> String {
    let mut s = String::new();
    for (k, t) in ts.iter().enumerate() {
        let tight = k == 0
            || ([".", "(", "[", "?.", "!"].contains(&ts[k - 1].text.as_str())
                && ts[k - 1].kind == Kind::Punct)
            || (t.kind == Kind::Punct
                && [".", ",", ")", "]", "(", "[", ":", "?", "!", "?."].contains(&t.text.as_str()));
        if !tight {
            s.push(' ');
        }
        s.push_str(&t.text);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_line_strings_are_dedented_like_swift() {
        let t = lex("let line = \"\"\"\n        {\"type\":\"user\"}\n        \"\"\"\nlet x = 1");
        let s = t.iter().find(|x| x.kind == Kind::Str).unwrap();
        assert_eq!(s.value.as_deref(), Some("{\"type\":\"user\"}"));
        assert_eq!(s.multiline, Some(true));
        assert_eq!(t.last().unwrap().line, 4);
    }

    #[test]
    fn interpolation_has_no_plain_value_and_escapes_decode() {
        let t = lex(r#""in \(n) min" "a\tb\u{2014}""#);
        let strs: Vec<_> = t.iter().filter(|x| x.kind == Kind::Str).collect();
        assert_eq!(strs[0].value, None);
        assert_eq!(strs[1].value.as_deref(), Some("a\tb\u{2014}"));
    }

    #[test]
    fn raw_strings_nested_comments_attributes_and_labels() {
        let t = lex("/* a /* b */ c */ @State var x = #\"\\d+\"#\nf(fromLine: s, 2)");
        assert_eq!(t[0].text, "@State");
        assert_eq!(
            t.iter()
                .find(|x| x.kind == Kind::Str)
                .unwrap()
                .value
                .as_deref(),
            Some("\\d+")
        );
        let call = t.iter().position(|x| x.text == "(").unwrap();
        let labels: Vec<_> = split_args(&t, call).into_iter().map(|a| a.label).collect();
        assert_eq!(labels, vec![Some("fromLine".to_string()), None]);
    }

    #[test]
    fn crlf_line_endings_read_as_swift_reads_them() {
        let t = lex("let s = \"\"\"\r\n    a\r\n    b\r\n    \"\"\"\r\nlet x = 1\r\n");
        assert_eq!(t[3].value.as_deref(), Some("a\nb"));
        assert_eq!(t.last().unwrap().line, 5);
    }

    #[test]
    fn operators_lex_longest_first() {
        let texts: Vec<_> = lex("a?.b ?? 0..<3").into_iter().map(|t| t.text).collect();
        assert_eq!(texts, ["a", "?.", "b", "??", "0", "..<", "3"]);
    }
}
