// Tests: Swift test suites (XCTest and Swift Testing) translated to Rust
// tests, case for case. Calls are fitted to the Rust port's real signatures
// when one is given (argument order, Option, &str, parameters the port added);
// otherwise to the Swift declarations. A test that can't be translated is
// still emitted, ignored, with the reason, so the output always compiles
// and shows what's left to do by hand.

use crate::files::{read, rel, walk};
use crate::js;
use crate::rust_sigs::{read_rust, RustFn, RustSigs};
use crate::swift::decls::{decls_of, read_decls, Decls, Func, Param};
use crate::swift::expr::{missing, parse_expr, unsupported, CallArg, Expr, Fail, R};
use crate::swift::lexer::{closes, lex, matching, opens, show, tokens_json, Kind, Token};
use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub struct TestCase {
    pub name: String,
    pub line: usize,
    pub body: Vec<Token>,
    pub swift: String,
}

#[derive(Clone, Debug)]
pub struct Suite {
    pub name: String,
    pub file: String,
    pub tests: Vec<TestCase>,
    pub helpers: Vec<Func>,
    pub props: Vec<(String, Vec<Token>)>,
}

pub fn suites_json(suites: &[Suite]) -> Value {
    Value::Array(
        suites
            .iter()
            .map(|s| {
                json!({
                    "name": s.name,
                    "file": s.file,
                    "tests": s.tests.iter().map(|t| json!({ "name": t.name, "line": t.line, "body": tokens_json(&t.body), "swift": t.swift })).collect::<Vec<_>>(),
                    "helpers": s.helpers.iter().map(Func::to_json).collect::<Vec<_>>(),
                    "props": s.props.iter().map(|(n, ts)| json!({ "name": n, "tokens": tokens_json(ts) })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

pub fn is_test_source(src: &str) -> bool {
    src.contains("import XCTest") || src.contains("import Testing")
}

pub fn extract_tests(root: &Path) -> Vec<Suite> {
    let mut suites: Vec<Suite> = Vec::new();
    for path in walk(root, &[".swift"]) {
        let src = read(&path);
        if !is_test_source(&src) {
            continue;
        }
        let file = rel(root, &path);
        let ts = lex(&src);
        let lines: Vec<&str> = src.split('\n').collect();
        let file_decls = decls_of(&src);
        let file_helpers: Vec<Func> = file_decls
            .all_funcs()
            .filter(|f| f.owner.is_none())
            .cloned()
            .collect();
        let first_suite = suites.len();
        let mut k = 0;
        while k < ts.len() {
            // class X: XCTestCase { … }   |   struct X { @Test func … }   |   @Suite struct X
            if ts[k].kind == Kind::Keyword
                && (ts[k].text == "class" || ts[k].text == "struct")
                && ts.get(k + 1).is_some_and(|x| x.kind == Kind::Ident)
            {
                let Some(open) = (k + 1..ts.len()).find(|&i| ts[i].punct("{")) else {
                    k += 1;
                    continue;
                };
                let close = matching(&ts, open);
                let inner = &ts[open + 1..close.max(open + 1)];
                let is_xc = ts[k..open].iter().any(|x| x.text == "XCTestCase");
                let is_st = inner.iter().any(|x| x.is(Kind::Attr, "@Test"));
                if !is_xc && !is_st {
                    k += 1;
                    continue;
                }
                let mut suite = Suite {
                    name: ts[k + 1].text.clone(),
                    file: file.clone(),
                    tests: vec![],
                    helpers: vec![],
                    props: vec![],
                };
                let decls = decls_of(&show(&ts[k..=close]));
                let mut depth = 0i32;
                let mut j = 0;
                // `depth` is the bracket depth before inner[j]; jumps keep it right
                // because they land on the token closing what they skipped.
                let mut last = 0;
                while j < inner.len() {
                    for x in &inner[last..j] {
                        if opens(x) {
                            depth += 1;
                        } else if closes(x) {
                            depth -= 1;
                        }
                    }
                    last = j;
                    let t = &inner[j];
                    if depth != 0 {
                        j += 1;
                        continue;
                    }
                    if t.is(Kind::Keyword, "func") {
                        let name = inner.get(j + 1).map(|x| x.text.clone()).unwrap_or_default();
                        let body_open = (j + 1..inner.len())
                            .find(|&i| inner[i].punct("{"))
                            .unwrap_or(inner.len());
                        let body_close = if body_open < inner.len() {
                            matching(inner, body_open)
                        } else {
                            inner.len().saturating_sub(1)
                        };
                        let is_test = if is_xc {
                            name.starts_with("test")
                        } else {
                            inner[j.saturating_sub(4)..j]
                                .iter()
                                .any(|x| x.text == "@Test")
                        };
                        let body = inner[(body_open + 1).min(body_close.max(body_open + 1))
                            ..body_close.max(body_open + 1).min(inner.len())]
                            .to_vec();
                        if is_test {
                            let end_line = inner.get(body_close).map(|x| x.line).unwrap_or(t.line);
                            let swift = lines
                                [(t.line - 1).min(lines.len())..end_line.min(lines.len())]
                                .join("\n");
                            suite.tests.push(TestCase {
                                name,
                                line: t.line,
                                body,
                                swift,
                            });
                        } else if !["setUp", "tearDown", "setUpWithError", "tearDownWithError"]
                            .contains(&name.as_str())
                        {
                            if let Some(f) = decls.all_funcs().find(|x| x.name == name) {
                                // Keep the original tokens: they carry the line breaks that end statements.
                                let mut h = f.clone();
                                h.body = Some(body);
                                suite.helpers.push(h);
                            }
                        }
                        j = body_close;
                    } else if t.kind == Kind::Keyword
                        && (t.text == "let" || t.text == "var")
                        && inner.get(j + 2).is_some_and(|x| x.text == "=")
                    {
                        let end = statement_end(inner, j);
                        suite.props.push((
                            inner[j + 1].text.clone(),
                            inner[(j + 3).min(end)..end].to_vec(),
                        ));
                        j = end.saturating_sub(1);
                    }
                    j += 1;
                }
                suites.push(suite);
                k = close;
            }
            k += 1;
        }
        for s in &mut suites[first_suite..] {
            for h in &file_helpers {
                if !s.helpers.iter().any(|x| x.name == h.name) {
                    s.helpers.push(h.clone());
                }
            }
        }
    }
    suites
}

const CONTINUES: &[&str] = &[
    "(", "[", ",", "=", "+", "-", "*", "/", "&&", "||", "??", "==", "!=", "<", ">", "<=", ">=",
    ".", "?.", ":", "->", "in",
];
const LEADS: &[&str] = &[
    ".", "?.", "+", "-", "*", "/", "&&", "||", "??", "==", ")", "]", "}",
];

/// Index just past the statement starting at k.
fn statement_end(ts: &[Token], k: usize) -> usize {
    let mut depth = 0i32;
    for j in k..ts.len() {
        let t = &ts[j];
        if opens(t) {
            depth += 1;
        }
        if closes(t) {
            depth -= 1;
        }
        if depth < 0 {
            return j;
        }
        if depth == 0 && t.punct(";") {
            return j;
        }
        if let Some(next) = ts.get(j + 1) {
            // A line break ends the statement unless this line or the next one continues it.
            // "-" at a line start is more often a new statement's negative number.
            let next_continues =
                next.kind == Kind::Punct && LEADS.contains(&next.text.as_str()) && next.text != "-";
            if depth == 0
                && next.line > t.line
                && !CONTINUES.contains(&t.text.as_str())
                && !next_continues
            {
                return j + 1;
            }
        }
    }
    ts.len()
}

fn statements(ts: &[Token]) -> Vec<&[Token]> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < ts.len() {
        if ts[k].text == ";" {
            k += 1;
            continue;
        }
        let end = statement_end(ts, k).max(k + 1);
        out.push(&ts[k..end]);
        k = end;
    }
    out
}

// --- Names -----------------------------------------------------------------

const RUST_KEYWORDS: &str = "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while abstract become box do final macro override priv try typeof unsized virtual yield";

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(LOWER_UPPER, r"([a-z0-9])([A-Z])");
re!(ACRONYM, r"([A-Z]+)([A-Z][a-z])");
re!(UNDERSCORES, r"_+");
re!(WORD, r"^[A-Za-z0-9_]+$");
re!(PLAIN_NUM, r"^-?[0-9_]+(\.[0-9_]+)?$");
re!(SIMPLE, r"^[A-Za-z0-9_.]+(\(\))?$");
re!(WRAP_FREE, r#"^[A-Za-z0-9_.:"()\[\]&!]+$"#);
re!(TYPE_NAME, r"^[A-Z][A-Za-z0-9_]*$");
re!(
    JSON_IDIOM,
    r"^(?:return )?try ! JSONSerialization \. jsonObject \( with : Data \( ([A-Za-z0-9_]+) \. utf8 \) \)(?: as ! \[ String : Any \])?$"
);

/// camelCase → snake_case, never a Rust keyword (`static` → `static_`).
pub fn snake(s: &str) -> String {
    let a = LOWER_UPPER.replace_all(s, "${1}_${2}");
    let b = ACRONYM.replace_all(&a, "${1}_${2}");
    let out = UNDERSCORES.replace_all(&b, "_").to_lowercase();
    if RUST_KEYWORDS.split(' ').any(|k| k == out) {
        format!("{out}_")
    } else {
        out
    }
}

fn norm(s: &str) -> String {
    s.replace('_', "").to_lowercase()
}

fn pascal(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn upper_first(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// The Rust name among `candidates` matching a Swift name, ignoring case and underscores.
fn pick<'a, I: IntoIterator<Item = &'a String>>(swift: &str, candidates: I) -> Option<String> {
    let n = norm(swift);
    candidates.into_iter().find(|c| norm(c) == n).cloned()
}

// --- Types -----------------------------------------------------------------

/// A Swift type's spelling: Int, Double, String, Date, X?, [X], or "?" unknown.
type Ty = String;

fn rust_prim(t: &str) -> Option<&'static str> {
    Some(match t {
        "Int" => "i64",
        "Double" | "CGFloat" | "TimeInterval" => "f64",
        "Float" => "f32",
        "Bool" => "bool",
        "String" => "String",
        "Date" => "chrono::DateTime<chrono::Utc>",
        _ => return None,
    })
}

/// Apple types with a plain counterpart in a port. Geometry keeps its field names (x, y, width, height).
pub fn canon(t: &str) -> Ty {
    match js::no_space(t).as_str() {
        "NSRect" | "CGRect" => "Rect".into(),
        "NSPoint" | "CGPoint" => "Point".into(),
        "NSSize" | "CGSize" => "Size".into(),
        "[String:Any]" => "JSON".into(),
        "[String:Any]?" => "JSON?".into(),
        _ => t.into(),
    }
}

fn inner_of(t: &str) -> &str {
    // t.slice(1, -1)
    let mut c = t.char_indices();
    let start = c.next().map(|(i, ch)| i + ch.len_utf8()).unwrap_or(0);
    let end = t.char_indices().last().map(|(i, _)| i).unwrap_or(0);
    if end > start {
        &t[start..end]
    } else {
        ""
    }
}

fn rust_type(t: &str, param: bool) -> Option<String> {
    let t = canon(t);
    if t == "JSON" {
        return Some(
            if param {
                "&serde_json::Value"
            } else {
                "serde_json::Value"
            }
            .into(),
        );
    }
    if let Some(inner) = t.strip_suffix('?') {
        return rust_type(inner, false).map(|i| format!("Option<{i}>"));
    }
    if t.starts_with('[') && t.ends_with(']') && !t.contains(':') {
        return rust_type(inner_of(&t), false).map(|i| {
            if param {
                format!("&[{i}]")
            } else {
                format!("Vec<{i}>")
            }
        });
    }
    if t == "String" && param {
        return Some("&str".into());
    }
    if let Some(p) = rust_prim(&t) {
        return Some(p.into());
    }
    if TYPE_NAME.is_match(&t) {
        return Some(t);
    }
    None
}

fn swift_type_of_rust(r: &str) -> Ty {
    let r = js::trim(r);
    let between = |prefix: usize| -> &str {
        let body = &r[prefix..];
        body.strip_suffix(|_: char| true).unwrap_or("")
    };
    if r.starts_with("Option<") {
        return swift_type_of_rust(between(7)) + "?";
    }
    if let Some(rest) = r.strip_prefix('&') {
        return swift_type_of_rust(rest);
    }
    if r.starts_with("Vec<") {
        return format!("[{}]", swift_type_of_rust(between(4)));
    }
    if r == "str" || r == "String" {
        return "String".into();
    }
    if matches!(
        r,
        "i8" | "i16" | "i32" | "i64" | "isize" | "u8" | "u16" | "u32" | "u64" | "usize"
    ) {
        return "Int".into();
    }
    if r == "f64" || r == "f32" {
        return "Double".into();
    }
    if r == "bool" {
        return "Bool".into();
    }
    if r.contains("DateTime") {
        return "Date".into();
    }
    if r == "Value" || r == "serde_json::Value" {
        return "JSON".into();
    }
    r.into()
}

// --- Translation -----------------------------------------------------------

#[derive(Clone, Debug)]
struct Out {
    code: String,
    ty: Ty,
    node: Expr,
}

struct Ctx<'a> {
    decls: &'a Decls,
    rust: Option<&'a RustSigs>,
    locals: IndexMap<String, Ty>,
    helpers: &'a IndexMap<String, Func>,
    props: &'a IndexMap<String, Ty>,
    notes: IndexSet<String>,
}

fn num_lit(text: &str, float: bool) -> String {
    if float && !(text.contains(['.', 'e', 'E']) || text.starts_with("0x")) {
        format!("{text}.0")
    } else {
        text.into()
    }
}

fn str_lit(value: &str, multi: bool) -> String {
    if multi || value.contains('"') || value.contains('\\') {
        let mut hashes = "#".to_string();
        while value.contains(&format!("\"{hashes}")) {
            hashes.push('#');
        }
        return format!("r{hashes}\"{value}\"{hashes}");
    }
    js::quote(value)
}

fn struct_fields(ctx: &Ctx, name: &str) -> Option<IndexMap<String, String>> {
    let name = canon(name);
    if let Some(r) = ctx.rust.and_then(|r| r.structs.get(&name)) {
        return Some(r.clone());
    }
    let s = ctx.decls.structs.get(&name)?;
    let mut out = IndexMap::new();
    for (p, t) in &s.props {
        if !s.computed.contains(p) {
            out.insert(snake(p), rust_type(t, false).unwrap_or_else(|| "?".into()));
        }
    }
    Some(out)
}

fn field_type(ctx: &Ctx, owner: &str, member: &str) -> Ty {
    let base = canon(strip(owner));
    if let Some(r) = ctx.rust.and_then(|r| r.structs.get(&base)) {
        if let Some(f) = pick(member, r.keys()) {
            return swift_type_of_rust(&r[&f]);
        }
    }
    if let Some(s) = ctx.decls.structs.get(&base) {
        if let Some(p) = pick(member, s.props.keys()) {
            return s.props[&p].clone();
        }
    }
    "?".into()
}

fn is_float(t: &str) -> bool {
    matches!(t, "Double" | "CGFloat" | "TimeInterval" | "Float")
}

fn strip(t: &str) -> &str {
    t.strip_suffix('?').unwrap_or(t)
}

fn f64of(c: &str) -> String {
    if PLAIN_NUM.is_match(c) {
        if c.contains('.') {
            c.into()
        } else {
            format!("{c}.0")
        }
    } else if SIMPLE.is_match(c) {
        format!("{c} as f64")
    } else {
        format!("({c}) as f64")
    }
}

fn wrap(c: &str) -> String {
    if WRAP_FREE.is_match(c) && !c.starts_with('-') {
        c.into()
    } else {
        format!("({c})")
    }
}

fn tx_opt(e: Option<&Expr>, ctx: &mut Ctx, want: Option<&str>) -> R<Out> {
    match e {
        Some(e) => tx(e, ctx, want),
        None => missing("k"),
    }
}

fn tx(e: &Expr, ctx: &mut Ctx, want: Option<&str>) -> R<Out> {
    let out = |code: String, ty: &str| -> R<Out> {
        Ok(Out {
            code,
            ty: ty.to_string(),
            node: e.clone(),
        })
    };
    match e {
        Expr::Num(text) => {
            let f = is_float(strip(want.unwrap_or(""))) || text.contains(['.', 'e', 'E']);
            out(
                num_lit(text, f && !text.starts_with("0x")),
                if f { "Double" } else { "Int" },
            )
        }
        Expr::Str { value, multi } => out(str_lit(value, *multi), "String"),
        Expr::Bool(v) => out(v.to_string(), "Bool"),
        Expr::Nil => out("None".into(), "nil"),
        Expr::Id(name) => {
            if let Some(t) = ctx.locals.get(name) {
                return out(snake(name), &t.clone());
            }
            if let Some(t) = ctx.props.get(name) {
                return out(format!("{}()", snake(name)), &t.clone());
            }
            unsupported(format!("unknown name `{name}`"))
        }
        Expr::Implicit(name) => {
            let t = strip(want.unwrap_or("")).to_string();
            if let Some(rust_enum) = ctx.rust.and_then(|r| r.enums.get(&t)) {
                if let Some(c) = pick(name, rust_enum) {
                    return out(format!("{t}::{c}"), &t);
                }
            }
            if ctx.decls.enums.contains_key(&t) {
                return out(format!("{t}::{}", pascal(name)), &t);
            }
            unsupported(format!("`.{name}` without a known enum type"))
        }
        Expr::Un { op, e: inner } => {
            let i = tx(inner, ctx, want)?;
            out(format!("{op}{}", wrap(&i.code)), &i.ty)
        }
        Expr::Unwrap(inner) => {
            let i = tx(inner, ctx, None)?;
            // A local may be unwrapped more than once in Swift; clone so Rust doesn't move it.
            let clone = if WORD.is_match(&i.code) {
                ".clone()"
            } else {
                ""
            };
            out(format!("{}{clone}.unwrap()", wrap(&i.code)), strip(&i.ty))
        }
        Expr::Try { e: inner, mode } => {
            if let Expr::Call { callee, args } = inner.as_ref() {
                if matches!(callee.as_ref(), Expr::Id(n) if n == "XCTUnwrap") {
                    let Some(a) = args.first() else {
                        return missing("e");
                    };
                    let i = tx(&a.e, ctx, None)?;
                    return out(format!("{}.unwrap()", wrap(&i.code)), strip(&i.ty));
                }
            }
            if mode == "?" {
                return unsupported("`try?`");
            }
            tx(inner, ctx, want)
        }
        Expr::Array(items) => {
            let el = want.filter(|w| w.starts_with('[')).map(inner_of);
            let mut outs = Vec::new();
            for i in items {
                outs.push(tx(i, ctx, el)?);
            }
            let ty = format!("[{}]", outs.first().map(|o| o.ty.as_str()).unwrap_or("?"));
            out(
                format!(
                    "vec![{}]",
                    outs.iter()
                        .map(|o| o.code.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                &ty,
            )
        }
        Expr::Index { obj, index } => {
            let o = tx(obj, ctx, None)?;
            let i = tx(index, ctx, Some("Int"))?;
            let ty = if o.ty.starts_with('[') {
                inner_of(&o.ty).to_string()
            } else {
                "?".into()
            };
            out(format!("{}[{} as usize]", wrap(&o.code), i.code), &ty)
        }
        Expr::Bin { op, l, r } => {
            if op == "??" {
                let lo = tx(l, ctx, None)?;
                let ro = tx(r, ctx, Some(strip(&lo.ty)))?;
                return out(format!("{}.unwrap_or({})", wrap(&lo.code), ro.code), &ro.ty);
            }
            if op == "..<" || op == "..." {
                return unsupported("ranges");
            }
            let mut lo = tx(l, ctx, None)?;
            let ro = tx(r, ctx, Some(&lo.ty.clone()))?;
            if is_float(strip(&ro.ty)) && matches!(lo.node, Expr::Num(_)) {
                lo = tx(l, ctx, Some("Double"))?;
            }
            // Int mixed with Double: Swift would refuse too unless literals; coerce literals only.
            let ty = if ["==", "!=", "<", ">", "<=", ">=", "&&", "||"].contains(&op.as_str()) {
                "Bool".to_string()
            } else if is_float(&lo.ty) || is_float(&ro.ty) {
                "Double".to_string()
            } else {
                lo.ty.clone()
            };
            out(format!("{} {op} {}", wrap(&lo.code), wrap(&ro.code)), &ty)
        }
        Expr::Member { obj, name, opt } => member(e, obj, name, *opt, ctx),
        Expr::Call { callee, args } => call(e, callee, args, ctx),
    }
}

fn member(e: &Expr, obj_e: &Expr, name: &str, opt: bool, ctx: &mut Ctx) -> R<Out> {
    let out = |code: String, ty: &str| -> R<Out> {
        Ok(Out {
            code,
            ty: ty.to_string(),
            node: e.clone(),
        })
    };
    // Enum cases and static members: Type.member
    if let Expr::Id(t) = obj_e {
        if upper_first(t) && !ctx.locals.contains_key(t) {
            if let Some(re) = ctx.rust.and_then(|r| r.enums.get(t)) {
                if let Some(c) = pick(name, re) {
                    return out(format!("{t}::{c}"), t);
                }
            }
            return unsupported(format!("static member `{t}.{name}`"));
        }
    }
    let obj = tx(obj_e, ctx, None)?;
    let base = if opt {
        format!("{}.as_ref().unwrap()", wrap(&obj.code))
    } else {
        obj.code.clone()
    };
    let owner_ty = strip(&obj.ty).to_string();
    // Foundation: Date and String/collections.
    if owner_ty == "Date" {
        if name == "timeIntervalSinceReferenceDate" {
            return out(format!("swift_since_ref({base})"), "Double");
        }
        if name == "timeIntervalSince1970" {
            return out(
                format!("({}.timestamp_millis() as f64 / 1000.0)", wrap(&base)),
                "Double",
            );
        }
    }
    if name == "isEmpty" {
        return out(format!("{}.is_empty()", wrap(&base)), "Bool");
    }
    if name == "count" && (owner_ty == "String" || owner_ty.starts_with('[')) {
        return out(format!("({}.len() as i64)", wrap(&base)), "Int");
    }
    if (name == "first" || name == "last") && owner_ty.starts_with('[') {
        return out(
            format!("{}.{name}().cloned()", wrap(&base)),
            &format!("{}?", inner_of(&owner_ty)),
        );
    }
    // Struct field, or a computed property the port made a method.
    let m = ctx
        .rust
        .and_then(|r| r.methods.get(&owner_ty))
        .and_then(|ms| pick(name, ms));
    if let Some(m) = &m {
        let ty = field_type(ctx, &owner_ty, name);
        return out(format!("{}.{m}()", wrap(&base)), &ty);
    }
    let fields = struct_fields(ctx, &owner_ty);
    let f = fields.as_ref().and_then(|fs| pick(name, fs.keys()));
    if fields.is_some() && f.is_none() {
        return unsupported(format!(
            "`{owner_ty}.{name}` has no counterpart in the port"
        ));
    }
    let ty = field_type(ctx, &owner_ty, name);
    if ctx
        .decls
        .structs
        .get(&owner_ty)
        .is_some_and(|s| s.computed.contains(name))
    {
        return unsupported(format!(
            "computed property `{owner_ty}.{name}` has no method in the port"
        ));
    }
    out(
        format!("{}.{}", wrap(&base), f.unwrap_or_else(|| snake(name))),
        &ty,
    )
}

/// Fits a translated argument to the Rust parameter type it's passed as.
fn coerce(a: &Out, rust: &str) -> String {
    let rust = js::trim(rust);
    if let Some(rest) = rust.strip_prefix("Option<") {
        if matches!(a.node, Expr::Nil) {
            return "None".into();
        }
        if a.ty.ends_with('?') {
            return if rust == "Option<&str>" {
                format!("{}.as_deref()", wrap(&a.code))
            } else {
                a.code.clone()
            };
        }
        let inner = rest.strip_suffix(|_: char| true).unwrap_or("");
        return format!("Some({})", coerce(a, inner));
    }
    let is_str = matches!(a.node, Expr::Str { .. });
    if rust == "&str" {
        return if is_str {
            a.code.clone()
        } else {
            format!("&{}", wrap(&a.code))
        };
    }
    if rust == "String" {
        return if is_str {
            format!("{}.to_string()", a.code)
        } else if a.ty == "String" {
            format!("{}.to_string()", wrap(&a.code))
        } else {
            a.code.clone()
        };
    }
    if rust.starts_with('&') {
        return format!("&{}", wrap(&a.code));
    }
    if rust == "f64" && a.ty == "Int" && !matches!(a.node, Expr::Num(_)) {
        return f64of(&a.code);
    }
    a.code.clone()
}

fn default_for(rust: &str) -> Option<String> {
    let rust = js::trim(rust);
    if rust.starts_with("Option<") {
        return Some("None".into());
    }
    Some(match rust {
        "&str" => "\"\"".into(),
        "String" => "String::new()".into(),
        r if r.contains("DateTime") => "chrono::Utc::now()".into(),
        "f64" => "0.0".into(),
        "i8" | "i16" | "i32" | "i64" | "isize" | "u8" | "u16" | "u32" | "u64" | "usize" => {
            "0".into()
        }
        "bool" => "false".into(),
        _ => return None,
    })
}

fn arg0(args: &[CallArg]) -> R<&Expr> {
    match args.first() {
        Some(a) => Ok(&a.e),
        None => missing("e"),
    }
}

fn call(e: &Expr, callee: &Expr, args: &[CallArg], ctx: &mut Ctx) -> R<Out> {
    let out = |code: String, ty: &str| -> R<Out> {
        Ok(Out {
            code,
            ty: ty.to_string(),
            node: e.clone(),
        })
    };
    // Foundation.
    if matches!(callee, Expr::Id(n) if n == "Date") {
        let Some(a) = args.first() else {
            return out("chrono::Utc::now()".into(), "Date");
        };
        let v = tx(&a.e, ctx, Some("Double"))?;
        return match a.label.as_deref() {
            Some("timeIntervalSinceReferenceDate") => {
                out(format!("swift_ref_date({})", f64of(&v.code)), "Date")
            }
            Some("timeIntervalSince1970") => {
                out(format!("swift_epoch_date({})", f64of(&v.code)), "Date")
            }
            Some("timeIntervalSinceNow") => out(
                format!("(chrono::Utc::now() + swift_secs({}))", f64of(&v.code)),
                "Date",
            ),
            l => unsupported(format!("Date({}:)", l.unwrap_or(""))),
        };
    }
    if let Expr::Member {
        obj: obj_e,
        name,
        opt,
    } = callee
    {
        let static_owner = match obj_e.as_ref() {
            Expr::Id(n) if upper_first(n) && !ctx.locals.contains_key(n) => Some(n.clone()),
            _ => None,
        };
        let Some(owner) = static_owner else {
            let obj = tx(obj_e, ctx, None)?;
            let base = if *opt {
                format!("{}.as_ref().unwrap()", wrap(&obj.code))
            } else {
                obj.code.clone()
            };
            let ot = strip(&obj.ty).to_string();
            if ot == "Date" && name == "addingTimeInterval" {
                let v = tx(arg0(args)?, ctx, Some("Double"))?;
                return out(format!("({base} + swift_secs({}))", f64of(&v.code)), "Date");
            }
            if ot == "Date" && name == "timeIntervalSince" {
                let v = tx(arg0(args)?, ctx, None)?;
                return out(
                    format!("(({base} - {}).num_milliseconds() as f64 / 1000.0)", v.code),
                    "Double",
                );
            }
            if ot == "String" && ["hasPrefix", "hasSuffix", "contains"].contains(&name.as_str()) {
                let f = match name.as_str() {
                    "hasPrefix" => "starts_with",
                    "hasSuffix" => "ends_with",
                    _ => "contains",
                };
                let a = tx(arg0(args)?, ctx, None)?;
                let arg = if matches!(a.node, Expr::Str { .. }) {
                    a.code
                } else {
                    format!("&*{}", wrap(&a.code))
                };
                return out(format!("{}.{f}({arg})", wrap(&base)), "Bool");
            }
            if let Some(m) = ctx
                .rust
                .and_then(|r| r.methods.get(&ot))
                .and_then(|ms| pick(name, ms))
            {
                let mut codes = Vec::new();
                for a in args {
                    codes.push(tx(&a.e, ctx, None)?.code);
                }
                return out(format!("{}.{m}({})", wrap(&base), codes.join(", ")), "?");
            }
            let owner = if ot == "?" {
                String::new()
            } else {
                format!("{ot}.")
            };
            return unsupported(format!("method `{owner}{name}(…)`"));
        };
        if let Some(sf) = ctx
            .decls
            .funcs
            .get(&format!("{owner}.{name}"))
            .and_then(|v| v.first())
        {
            let sf = sf.clone();
            let rfn = ctx.rust.and_then(|r| {
                pick(&snake(name), r.fns.keys())
                    .or_else(|| pick(&format!("{}_{}", snake(&owner), snake(name)), r.fns.keys()))
            });
            let ret = sf.ret.clone().unwrap_or_else(|| "?".into());
            if let Some(rfn) = rfn {
                let r = ctx.rust.unwrap().fns[&rfn].clone();
                let a = fit_rust(&r, Some(&sf), args, ctx)?;
                return out(format!("{rfn}({})", a.join(", ")), &ret);
            }
            if ctx.rust.is_some() {
                return unsupported(format!("`{owner}.{name}` has no counterpart in the port"));
            }
            let a = fit_swift(&sf.params, args, ctx)?;
            return out(format!("{owner}::{}({})", snake(name), a.join(", ")), &ret);
        }
        return unsupported(format!("static call `{owner}.{name}(…)`"));
    }
    let Expr::Id(name) = callee else {
        return unsupported("call on an expression");
    };
    if name.starts_with("XCT") {
        return unsupported(format!("`{name}` inside an expression"));
    }

    // A helper defined in the test class.
    if let Some(h) = ctx.helpers.get(name) {
        let (params, ret) = (
            h.params.clone(),
            h.ret.clone().unwrap_or_else(|| "?".into()),
        );
        let a = fit_swift(&params, args, ctx)?;
        return out(format!("{}({})", snake(name), a.join(", ")), &ret);
    }

    // A struct initialiser.
    let fields = if upper_first(name) {
        struct_fields(ctx, name)
    } else {
        None
    };
    if let Some(fields) = fields {
        let mut parts = Vec::new();
        for (f, ft) in &fields {
            let a = args.iter().find(|x| {
                x.label
                    .as_deref()
                    .is_some_and(|l| !l.is_empty() && norm(l) == norm(f))
            });
            if let Some(a) = a {
                let v = tx(&a.e, ctx, Some(&swift_type_of_rust(ft)))?;
                let code = coerce(&v, ft);
                parts.push(if &code == f {
                    f.clone()
                } else {
                    format!("{f}: {code}")
                });
            } else {
                let def = ctx
                    .decls
                    .funcs
                    .get(&format!("{name}.init"))
                    .and_then(|v| v.first())
                    .and_then(|init| init.params.iter().find(|p| norm(&p.name) == norm(f)))
                    .and_then(|p| p.def.clone());
                if let Some(def) = def {
                    let v = tx(&parse_expr(&def)?, ctx, Some(&swift_type_of_rust(ft)))?;
                    parts.push(format!("{f}: {}", coerce(&v, ft)));
                } else {
                    parts.push(format!("{f}: Default::default()"));
                    ctx.notes
                        .insert(format!("`{name}.{f}` not given; used Default::default()"));
                }
            }
        }
        let c = canon(name);
        return out(format!("{c} {{ {} }}", parts.join(", ")), &c);
    }

    // A free function: fitted to the port's signature if there is one.
    let rfn = ctx.rust.and_then(|r| pick(&snake(name), r.fns.keys()));
    let sw = ctx.decls.funcs.get(name).and_then(|v| v.first()).cloned();
    if let Some(rfn) = rfn {
        let r = ctx.rust.unwrap().fns[&rfn].clone();
        let a = fit_rust(&r, sw.as_ref(), args, ctx)?;
        let ty = sw
            .as_ref()
            .and_then(|s| s.ret.clone())
            .unwrap_or_else(|| swift_type_of_rust(r.ret.as_deref().unwrap_or("?")));
        return out(format!("{rfn}({})", a.join(", ")), &ty);
    }
    if ctx.rust.is_some() {
        return unsupported(format!("`{name}` has no counterpart in the port"));
    }
    if let Some(sw) = sw {
        let a = fit_swift(&sw.params, args, ctx)?;
        return out(
            format!("{}({})", snake(name), a.join(", ")),
            sw.ret.as_deref().unwrap_or("?"),
        );
    }
    unsupported(format!("unknown function `{name}`"))
}

/// Arguments for a Swift-declared function, in order, with Swift defaults filled in.
fn fit_swift(params: &[Param], args: &[CallArg], ctx: &mut Ctx) -> R<Vec<String>> {
    let mut used = HashSet::new();
    let mut out = Vec::new();
    for (i, p) in params.iter().enumerate() {
        let mut a = None;
        if p.label.is_some() {
            a = (0..args.len()).find(|j| !used.contains(j) && args[*j].label == p.label);
        }
        if a.is_none() && p.label.is_none() {
            a = (0..args.len()).find(|j| !used.contains(j) && args[*j].label.is_none());
        }
        let rt = rust_type(&p.ty, true).unwrap_or_else(|| "?".into());
        if let Some(a) = a {
            used.insert(a);
            out.push(coerce(&tx(&args[a].e, ctx, Some(&p.ty))?, &rt));
        } else if let Some(def) = &p.def {
            out.push(coerce(&tx(&parse_expr(def)?, ctx, Some(&p.ty))?, &rt));
        } else {
            return unsupported(format!(
                "missing argument `{}` (#{})",
                p.label.as_ref().unwrap_or(&p.name),
                i + 1
            ));
        }
    }
    Ok(out)
}

/// Arguments for the port's Rust function: matched by name, coerced to its types, gaps filled.
fn fit_rust(r: &RustFn, sw: Option<&Func>, args: &[CallArg], ctx: &mut Ctx) -> R<Vec<String>> {
    let sparams: &[Param] = sw.map(|s| &s.params[..]).unwrap_or(&[]);
    let mut used = HashSet::new();
    // The Swift parameter each Rust one stands for: by internal name or label, else by position.
    let by_name: Vec<Option<usize>> = r
        .params
        .iter()
        .map(|(pn, _)| {
            sparams.iter().position(|x| {
                norm(&x.name) == norm(pn)
                    || x.label
                        .as_deref()
                        .is_some_and(|l| !l.is_empty() && norm(l) == norm(pn))
            })
        })
        .collect();
    let mut claimed: HashSet<usize> = by_name.iter().flatten().copied().collect();
    let mut out = Vec::new();
    for (i, (pn, pt)) in r.params.iter().enumerate() {
        let mut sp = by_name[i];
        if sp.is_none()
            && i < sparams.len()
            && !claimed.contains(&i)
            && strip(&swift_type_of_rust(pt)) == strip(&canon(&sparams[i].ty))
        {
            sp = Some(i);
            claimed.insert(i);
        }
        let a = match sp {
            Some(s) => {
                (0..args.len()).find(|j| !used.contains(j) && args[*j].label == sparams[s].label)
            }
            None => (0..args.len())
                .find(|j| {
                    !used.contains(j)
                        && args[*j]
                            .label
                            .as_deref()
                            .is_some_and(|l| norm(l) == norm(pn))
                })
                .or_else(|| {
                    if sw.is_none() {
                        (0..args.len())
                            .find(|j| !used.contains(j) && args[*j].label.is_none() && *j == i)
                    } else {
                        None
                    }
                }),
        };
        if let Some(a) = a {
            used.insert(a);
            let want = sp
                .map(|s| sparams[s].ty.clone())
                .unwrap_or_else(|| swift_type_of_rust(pt));
            out.push(coerce(&tx(&args[a].e, ctx, Some(&want))?, pt));
            continue;
        }
        if let Some(def) = sp.and_then(|s| sparams[s].def.as_ref()) {
            let want = sparams[sp.unwrap()].ty.clone();
            out.push(coerce(&tx(&parse_expr(def)?, ctx, Some(&want))?, pt));
            continue;
        }
        let Some(d) = default_for(pt) else {
            return unsupported(format!("no value for the port's parameter `{pn}: {pt}`"));
        };
        ctx.notes.insert(format!(
            "`{}`: the port's `{pn}` isn't in Swift; filled with {d}",
            r.name
        ));
        out.push(d);
    }
    Ok(out)
}

// --- Statements ------------------------------------------------------------

fn stmt(ts: &[Token], ctx: &mut Ctx) -> R<String> {
    let flat = ts
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    // try! JSONSerialization.jsonObject(with: Data(s.utf8)) as! [String: Any]
    if let Some(m) = JSON_IDIOM.captures(&flat) {
        return Ok(format!(
            "serde_json::from_str::<serde_json::Value>({}).unwrap()",
            snake(&m[1])
        ));
    }
    let Some(first) = ts.first() else {
        return missing("kind");
    };
    if first.kind == Kind::Keyword && (first.text == "let" || first.text == "var") {
        if ts.get(1).is_none_or(|t| t.kind != Kind::Ident) {
            return unsupported("destructuring");
        }
        let mut k = 2;
        let mut declared: Option<String> = None;
        if ts.get(k).is_some_and(|t| t.text == ":") {
            let eq = (k + 1..ts.len()).find(|&i| ts[i].punct("="));
            declared = Some(js::no_space(&show(&ts[k + 1..eq.unwrap_or(ts.len())])));
            k = eq.unwrap_or(ts.len());
        }
        if ts.get(k).is_none_or(|t| t.text != "=") {
            return unsupported("declaration without a value");
        }
        let v = tx(&parse_expr(&ts[k + 1..])?, ctx, declared.as_deref())?;
        let ty = declared.clone().unwrap_or_else(|| v.ty.clone());
        ctx.locals.insert(ts[1].text.clone(), ty);
        let rt = declared.as_deref().and_then(|d| rust_type(d, false));
        let code = match &rt {
            Some(rt) => coerce(&v, rt),
            None => v.code.clone(),
        };
        let mutable = if first.text == "var" { "mut " } else { "" };
        let annot = rt.map(|r| format!(": {r}")).unwrap_or_default();
        return Ok(format!(
            "let {mutable}{}{annot} = {code};",
            snake(&ts[1].text)
        ));
    }
    if first.is(Kind::Keyword, "return") {
        return Ok(tx(&parse_expr(&ts[1..])?, ctx, None)?.code);
    }
    if first.kind == Kind::Ident
        && first.text.starts_with("XCTAssert")
        && ts.get(1).is_some_and(|t| t.text == "(")
    {
        return xct(&first.text, ts, ctx);
    }
    if first.kind == Kind::Directive && (first.text == "#expect" || first.text == "#require") {
        let close = matching(ts, 1);
        let e = parse_expr(&ts[2.min(close)..close.max(2).min(ts.len())])?;
        if let Expr::Bin { op, l, r } = &e {
            if op == "==" {
                let lo = tx(l, ctx, None)?;
                return assert_eq(lo, r, ctx, None);
            }
        }
        return Ok(format!("assert!({});", tx(&e, ctx, None)?.code));
    }
    if first.kind == Kind::Keyword
        && ["if", "guard", "for", "while", "switch", "do"].contains(&first.text.as_str())
    {
        return unsupported(format!("`{}` statement", first.text));
    }
    // A bare expression (a call for its effect, or a helper's implicit return).
    Ok(tx(&parse_expr(ts)?, ctx, None)?.code)
}

fn assert_eq(l: Out, r_e: &Expr, ctx: &mut Ctx, accuracy: Option<&Expr>) -> R<String> {
    let r = tx(r_e, ctx, Some(strip(&l.ty)))?;
    let mut left = l;
    if matches!(left.node, Expr::Num(_)) && is_float(strip(&r.ty)) {
        let node = left.node.clone();
        left = tx(&node, ctx, Some("Double"))?;
    }
    if let Some(acc) = accuracy {
        let a = tx(acc, ctx, Some("Double"))?;
        let (lu, ru) = (unopt(&left), unopt(&r));
        return Ok(format!(
            "assert!(({lu} - {ru}).abs() <= {}, \"{{}} vs {{}}\", {lu}, {ru});",
            a.code
        ));
    }
    // Optional vs a plain value: compare against Some(..).
    if left.ty.ends_with('?') && !r.ty.ends_with('?') && !matches!(r.node, Expr::Nil) {
        let lc = if strip(&left.ty) == "String" {
            format!("{}.as_deref()", wrap(&left.code))
        } else {
            left.code.clone()
        };
        return Ok(format!("assert_eq!({lc}, Some({}));", r.code));
    }
    if !left.ty.ends_with('?') && r.ty.ends_with('?') && !matches!(left.node, Expr::Nil) {
        return Ok(format!("assert_eq!(Some({}), {});", left.code, r.code));
    }
    Ok(format!("assert_eq!({}, {});", left.code, r.code))
}

fn unopt(o: &Out) -> String {
    if o.ty.ends_with('?') {
        let clone = if WORD.is_match(&o.code) {
            ".clone()"
        } else {
            ""
        };
        format!("{}{clone}.unwrap()", wrap(&o.code))
    } else {
        wrap(&o.code)
    }
}

fn xct(name: &str, ts: &[Token], ctx: &mut Ctx) -> R<String> {
    let Expr::Call { args: all, .. } = parse_expr(ts)? else {
        return missing("filter");
    };
    let keep_strings_before = if name.contains("Equal") || name.contains("Than") {
        2
    } else {
        1
    };
    let args: Vec<&CallArg> = all
        .iter()
        .enumerate()
        .filter(|(i, a)| {
            a.label.as_deref() != Some("message")
                && !(matches!(a.e, Expr::Str { .. }) && *i >= keep_strings_before)
        })
        .map(|(_, a)| a)
        .collect();
    let a0 = args.first().map(|a| &a.e);
    let a1 = args.get(1).map(|a| &a.e);
    let acc = all
        .iter()
        .find(|a| a.label.as_deref() == Some("accuracy"))
        .map(|a| &a.e);
    let need = |e: Option<&Expr>| -> R<Expr> {
        match e {
            Some(e) => Ok(e.clone()),
            None => missing("k"),
        }
    };
    match name {
        "XCTAssertEqual" => {
            let l = tx_opt(a0, ctx, None)?;
            assert_eq(l, &need(a1)?, ctx, acc)
        }
        "XCTAssertNotEqual" => {
            let l = tx_opt(a0, ctx, None)?;
            let r = tx_opt(a1, ctx, Some(strip(&l.ty)))?;
            Ok(format!("assert_ne!({}, {});", l.code, r.code))
        }
        "XCTAssertNil" => Ok(format!(
            "assert!({}.is_none());",
            wrap(&tx_opt(a0, ctx, None)?.code)
        )),
        "XCTAssertNotNil" => Ok(format!(
            "assert!({}.is_some());",
            wrap(&tx_opt(a0, ctx, None)?.code)
        )),
        "XCTAssert" | "XCTAssertTrue" => Ok(format!("assert!({});", tx_opt(a0, ctx, None)?.code)),
        "XCTAssertFalse" => Ok(format!("assert!(!{});", wrap(&tx_opt(a0, ctx, None)?.code))),
        "XCTAssertGreaterThan"
        | "XCTAssertGreaterThanOrEqual"
        | "XCTAssertLessThan"
        | "XCTAssertLessThanOrEqual" => {
            let op = match name {
                "XCTAssertGreaterThan" => ">",
                "XCTAssertGreaterThanOrEqual" => ">=",
                "XCTAssertLessThan" => "<",
                _ => "<=",
            };
            let mut l = tx_opt(a0, ctx, None)?;
            let r = tx_opt(a1, ctx, Some(strip(&l.ty)))?;
            if matches!(l.node, Expr::Num(_)) && is_float(strip(&r.ty)) {
                l = tx_opt(a0, ctx, Some("Double"))?;
            }
            Ok(format!("assert!({} {op} {});", unopt(&l), unopt(&r)))
        }
        _ => unsupported(format!("`{name}`")),
    }
}

// --- Emitting a module -----------------------------------------------------

const PRELUDE: &str = "// Swift Foundation dates, as chrono.
#[allow(dead_code)]
fn swift_ref_date(s: f64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis(978_307_200_000 + (s * 1000.0).round() as i64).unwrap()
}
#[allow(dead_code)]
fn swift_epoch_date(s: f64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis((s * 1000.0).round() as i64).unwrap()
}
#[allow(dead_code)]
fn swift_secs(s: f64) -> chrono::Duration {
    chrono::Duration::milliseconds((s * 1000.0).round() as i64)
}
#[allow(dead_code)]
fn swift_since_ref(d: chrono::DateTime<chrono::Utc>) -> f64 {
    d.timestamp_millis() as f64 / 1000.0 - 978_307_200.0
}
";

#[derive(Default)]
pub struct Options {
    /// The port's Rust source, to fit calls to.
    pub rust: Option<String>,
    /// A `use` line for the generated module, such as `crate::core::*`.
    pub use_path: Option<String>,
}

pub struct Translation {
    pub code: String,
    pub report: String,
    pub translated: usize,
    pub ignored: usize,
}

pub fn tests_to_rust(suites: &[Suite], decls: &Decls, opts: &Options) -> Translation {
    let rust = opts.rust.as_deref().map(read_rust);
    let mut lines: Vec<String> = vec![
        "// Generated by Pax Binaria from the Swift tests. Ignored tests say why they weren't translated.".into(),
        "#![allow(unused_imports, unused_variables, unused_mut, unused_parens, clippy::all)]".into(),
        opts.use_path.as_ref().map(|u| format!("use {u};")).unwrap_or_default(),
        PRELUDE.into(),
    ];
    let mut report: Vec<String> = Vec::new();
    let (mut translated, mut ignored) = (0, 0);
    let mut reasons: IndexMap<String, usize> = IndexMap::new();
    let mut seen: HashSet<String> = HashSet::new();

    for s in suites {
        let module = snake(&s.name);
        lines.extend([
            format!("mod {module} {{"),
            "    use super::*;".into(),
            String::new(),
        ]);
        let mut helpers: IndexMap<String, Func> = IndexMap::new();
        for h in &s.helpers {
            helpers.insert(h.name.clone(), h.clone());
        }
        let mut props: IndexMap<String, Ty> = IndexMap::new();
        // Class-level constants become functions.
        for (name, toks) in &s.props {
            let mut ctx = Ctx {
                decls,
                rust: rust.as_ref(),
                locals: IndexMap::new(),
                helpers: &helpers,
                props: &props,
                notes: IndexSet::new(),
            };
            let result = (|| -> R<(String, String, String)> {
                let v = tx(&parse_expr(toks)?, &mut ctx, None)?;
                let Some(rt) = rust_type(&v.ty, false) else {
                    return unsupported(format!("type of `{name}`"));
                };
                let body = if rt == "String" {
                    coerce(&v, "String")
                } else {
                    v.code.clone()
                };
                Ok((v.ty, rt, body))
            })();
            match result {
                Ok((ty, rt, body)) => {
                    props.insert(name.clone(), ty);
                    lines.push(format!("    fn {}() -> {rt} {{ {body} }}", snake(name)));
                }
                Err(err) => {
                    lines.push(format!("    // {name}: not translated ({})", err.message()))
                }
            }
        }
        // Helpers.
        for h in &s.helpers {
            let result = {
                let locals = h
                    .params
                    .iter()
                    .map(|p| (p.name.clone(), p.ty.clone()))
                    .collect();
                let mut ctx = Ctx {
                    decls,
                    rust: rust.as_ref(),
                    locals,
                    helpers: &helpers,
                    props: &props,
                    notes: IndexSet::new(),
                };
                (|| -> R<Vec<String>> {
                    let mut params = Vec::new();
                    for p in &h.params {
                        let Some(rt) = rust_type(&p.ty, true) else {
                            return unsupported(format!("parameter type `{}`", p.ty));
                        };
                        params.push(format!("{}: {rt}", snake(&p.name)));
                    }
                    let ret = h.ret.as_deref().map(|r| rust_type(r, false));
                    if let Some(None) = ret {
                        return unsupported(format!(
                            "return type `{}`",
                            h.ret.as_deref().unwrap_or("")
                        ));
                    }
                    let mut body = Vec::new();
                    for st in statements(h.body.as_deref().unwrap_or(&[])) {
                        body.push(stmt(st, &mut ctx)?);
                    }
                    let ret = ret
                        .flatten()
                        .map(|r| format!(" -> {r}"))
                        .unwrap_or_default();
                    let mut out = vec![
                        "    #[allow(dead_code)]".to_string(),
                        format!("    fn {}({}){ret} {{", snake(&h.name), params.join(", ")),
                    ];
                    out.extend(body.iter().map(|b| format!("        {b}")));
                    out.push("    }".into());
                    Ok(out)
                })()
            };
            match result {
                Ok(out) => lines.extend(out),
                Err(err) => {
                    helpers.shift_remove(&h.name);
                    lines.push(format!(
                        "    // helper {}: not translated ({})",
                        h.name,
                        err.message()
                    ));
                }
            }
        }
        lines.push(String::new());
        report.extend([format!("## {} ({})", s.name, s.file), String::new()]);
        for t in &s.tests {
            let stripped = t
                .name
                .strip_prefix("test")
                .map(|r| r.strip_prefix('_').unwrap_or(r))
                .unwrap_or(&t.name);
            let mut f = snake(stripped).trim_start_matches('_').to_string();
            let prop_clash = s
                .props
                .iter()
                .find(|(n, _)| snake(n) == f)
                .is_some_and(|(n, _)| props.contains_key(n));
            if prop_clash || s.helpers.iter().any(|h| snake(&h.name) == f) {
                f.push_str("_case");
            }
            while seen.contains(&format!("{module}::{f}")) {
                f.push_str("_2");
            }
            seen.insert(format!("{module}::{f}"));
            let mut ctx = Ctx {
                decls,
                rust: rust.as_ref(),
                locals: IndexMap::new(),
                helpers: &helpers,
                props: &props,
                notes: IndexSet::new(),
            };
            let result = (|| -> R<Vec<String>> {
                let mut body = Vec::new();
                for st in statements(&t.body) {
                    body.push(stmt(st, &mut ctx)?);
                }
                Ok(body)
            })();
            match result {
                Ok(body) => {
                    lines.extend(["    #[test]".to_string(), format!("    fn {f}() {{")]);
                    lines.extend(body.iter().map(|b| format!("        {b}")));
                    lines.push("    }".into());
                    translated += 1;
                    let notes = if ctx.notes.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " ({})",
                            ctx.notes.iter().cloned().collect::<Vec<_>>().join("; ")
                        )
                    };
                    report.push(format!("- translated `{f}`{notes}"));
                }
                Err(err) => {
                    let why = match &err {
                        Fail::Unsupported(m) => m.clone(),
                        Fail::Internal(m) => format!("translator error: {m}"),
                    };
                    ignored += 1;
                    *reasons.entry(why.clone()).or_insert(0) += 1;
                    lines.extend([
                        "    #[test]".to_string(),
                        format!(
                            "    #[ignore = {}]",
                            js::quote(&format!("Pax Binaria: {why}"))
                        ),
                        format!("    fn {f}() {{"),
                    ]);
                    lines.extend(t.swift.split('\n').map(|l| format!("        // {l}")));
                    lines.push("    }".into());
                    report.push(format!("- **by hand** `{f}`: {why}"));
                }
            }
        }
        lines.extend(["}".to_string(), String::new()]);
        report.push(String::new());
    }
    let mut sorted: Vec<(&String, &usize)> = reasons.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));
    let mut head = vec![
        "# Translated tests".to_string(),
        String::new(),
        format!(
            "{translated} of {} tests translated automatically; {ignored} left for hand-porting.",
            translated + ignored
        ),
        String::new(),
        "| Why a test was left for hand-porting | Tests |".into(),
        "|---|---|".into(),
    ];
    head.extend(sorted.iter().map(|(r, n)| format!("| {r} | {n} |")));
    head.push(String::new());
    head.extend(report);
    let code = lines
        .iter()
        .enumerate()
        .filter(|(i, l)| !(l.is_empty() && *i > 0 && lines[i - 1].is_empty()))
        .map(|(_, l)| l.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Translation {
        code,
        report: head.join("\n"),
        translated,
        ignored,
    }
}

/// Swift declarations from the app's non-test sources, for signatures and types.
pub fn read_app_decls(root: &Path) -> Decls {
    let mut d = Decls::default();
    for p in walk(root, &[".swift"]) {
        let src = read(&p);
        if !is_test_source(&src) {
            read_decls(&src, &mut d);
        }
    }
    d
}

#[cfg(test)]
mod tests {
    // The translator, on small Swift snippets with a small Rust "port".
    use super::*;

    fn app(files: &[(&str, &str)]) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("binaria-test-{}-{n}", std::process::id()));
        for (p, s) in files {
            let path = root.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }
        root
    }

    const SRC: &str = r#"import Foundation
public struct Turn { public let id: String; public let cost: Double }
public func parseTurn(fromLine line: String, sessionPath: String = "") -> Turn? { nil }
public func clampX(_ x: Double, screen: NSRect) -> Double { x }
public enum Reflow { public static func lines(_ s: String) -> [String] { [] } }
"#;
    const TESTS: &str = r#"import XCTest
final class TurnTests: XCTestCase {
    private let rect = NSRect(x: 0, y: 0, width: 100, height: 50)
    func testParses() {
        let t = parseTurn(fromLine: """
        {"a":1}
        """)
        XCTAssertEqual(t!.cost, 1.5, accuracy: 0.01)
        XCTAssertNil(parseTurn(fromLine: "x"))
    }
    func testClamp() { XCTAssertEqual(clampX(5, screen: rect), 5, accuracy: 0.5) }
    func testStatic() { XCTAssertEqual(Reflow.lines("a").count, 0) }
    func testClosure() { let xs = [1, 2].map { $0 * 2 }; XCTAssertEqual(xs.count, 2) }
}
"#;
    const PORT: &str = "pub struct Turn { pub id: String, pub cost: f64 }
pub struct Rect { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }
pub fn parse_turn(line: &str, session_path: &str, now: i64) -> Option<Turn> { None }
pub fn clamp_x(x: f64, screen: Rect) -> f64 { x }
pub fn lines(s: &str) -> Vec<String> { vec![] }
";

    #[test]
    fn translates_against_a_port() {
        let root = app(&[("Sources/A/A.swift", SRC), ("Tests/T.swift", TESTS)]);
        let r = tests_to_rust(
            &extract_tests(&root),
            &read_app_decls(&root),
            &Options {
                rust: Some(PORT.into()),
                use_path: None,
            },
        );
        assert_eq!((r.translated, r.ignored), (3, 1));
        for want in [
            r##"parse_turn(r#"{"a":1}"#, "", 0)"##,
            ".clone().unwrap().cost - 1.5).abs() <= 0.01",
            "fn rect() -> Rect { Rect { x: 0.0, y: 0.0, width: 100.0, height: 50.0 } }",
            "clamp_x(5.0, rect())",
            r#"lines("a")"#,
            "fn static_()",
            "#[ignore = \"Pax Binaria: trailing closure\"]",
        ] {
            assert!(r.code.contains(want), "missing {want}\n{}", r.code);
        }
        assert!(r.report.contains("the port's `now` isn't in Swift"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn without_a_port_follows_the_swift_declarations() {
        let root = app(&[("Sources/A/A.swift", SRC), ("Tests/T.swift", TESTS)]);
        let r = tests_to_rust(
            &extract_tests(&root),
            &read_app_decls(&root),
            &Options::default(),
        );
        assert!(r.code.contains(r##"parse_turn(r#"{"a":1}"#, "")"##));
        assert!(r.code.contains(r#"Reflow::lines("a")"#));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn names() {
        assert_eq!(snake("parseTurnUsage"), "parse_turn_usage");
        assert_eq!(snake("URLSession"), "url_session");
        assert_eq!(snake("static"), "static_");
    }
}
