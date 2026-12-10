// Design: the literal design values in SwiftUI/AppKit code (colours, fonts,
// spacing, sizes, corner radii, animation timings) with where each is used
// and how often, plus named constants (`static let accent = Color(...)`).
// The port takes its numbers from here instead of eyeballing.

use crate::files::{base_name, read, rel, walk};
use crate::js;
use crate::swift::lexer::{lex, split_args, Arg, Kind, Token};
use indexmap::IndexMap;
use serde_json::{json, Map, Value};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Num(f64),
    Str(String),
}

impl V {
    fn show(&self) -> String {
        match self {
            V::Num(n) => js::num(*n),
            V::Str(s) => s.clone(),
        }
    }
    fn json(&self) -> Value {
        match self {
            V::Num(n) => js::json_num(*n),
            V::Str(s) => Value::String(s.clone()),
        }
    }
}

/// A design value's fields, in the order they were written.
pub type Fields = Vec<(String, V)>;

fn get<'a>(f: &'a Fields, k: &str) -> Option<&'a V> {
    f.iter().find(|(x, _)| x == k).map(|(_, v)| v)
}

fn fields_json(f: &Fields) -> Value {
    let mut m = Map::new();
    for (k, v) in f {
        m.insert(k.clone(), v.json());
    }
    Value::Object(m)
}

#[derive(Clone, Debug)]
pub struct Use {
    pub file: String,
    pub line: usize,
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DesignValue {
    pub key: String,
    pub kind: String,
    pub value: Fields,
    pub uses: Vec<Use>,
}

pub struct Design {
    pub root: String,
    pub values: Vec<DesignValue>,
}

impl Design {
    pub fn to_json(&self) -> Value {
        json!({
            "root": self.root,
            "values": self.values.iter().map(|v| {
                let uses: Vec<Value> = v.uses.iter().map(|u| {
                    let mut m = Map::new();
                    m.insert("file".into(), u.file.clone().into());
                    m.insert("line".into(), u.line.into());
                    if let Some(n) = &u.name { m.insert("name".into(), n.clone().into()); }
                    Value::Object(m)
                }).collect();
                json!({ "key": v.key, "kind": v.kind, "value": fields_json(&v.value), "uses": uses })
            }).collect::<Vec<_>>(),
        })
    }
}

/// JavaScript's `parseInt(s, 16)`: leading hex digits (after an optional 0x), else NaN.
fn parse_hex(s: &str) -> f64 {
    let t = js::trim(s);
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let t = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    let digits: String = t.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let n = digits
        .chars()
        .fold(0.0, |a, c| a * 16.0 + c.to_digit(16).unwrap() as f64);
    if neg {
        -n
    } else {
        n
    }
}

/// JavaScript's `Number(s)` for a Swift number literal's text.
fn number_of(s: &str) -> f64 {
    if s.starts_with("0x") {
        return parse_hex(s);
    }
    if let Some(b) = s.strip_prefix("0b") {
        return i64::from_str_radix(b, 2)
            .map(|n| n as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(o) = s.strip_prefix("0o") {
        return i64::from_str_radix(o, 8)
            .map(|n| n as f64)
            .unwrap_or(f64::NAN);
    }
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// Evaluates a numeric literal expression (1, 0.5, 94/255, -2, (1 - 0.3) * 2); None otherwise.
pub fn eval_number(ts: &[Token]) -> Option<f64> {
    struct P<'a> {
        ts: &'a [Token],
        k: usize,
    }
    impl P<'_> {
        fn op(&self, ops: &[&str]) -> Option<String> {
            self.ts
                .get(self.k)
                .filter(|t| t.kind == Kind::Punct && ops.contains(&t.text.as_str()))
                .map(|t| t.text.clone())
        }
        fn expr(&mut self) -> Option<f64> {
            let mut v = self.term()?;
            while let Some(op) = self.op(&["+", "-"]) {
                self.k += 1;
                let r = self.term()?;
                v = if op == "+" { v + r } else { v - r };
            }
            Some(v)
        }
        fn term(&mut self) -> Option<f64> {
            let mut v = self.unary()?;
            while let Some(op) = self.op(&["*", "/"]) {
                self.k += 1;
                let r = self.unary()?;
                v = if op == "*" { v * r } else { v / r };
            }
            Some(v)
        }
        fn unary(&mut self) -> Option<f64> {
            let t = self.ts.get(self.k)?;
            if t.punct("-") {
                self.k += 1;
                return self.unary().map(|v| -v);
            }
            if t.punct("(") {
                self.k += 1;
                let v = self.expr();
                if self.ts.get(self.k).is_none_or(|x| x.text != ")") {
                    return None;
                }
                self.k += 1;
                return v;
            }
            if t.kind == Kind::Number {
                self.k += 1;
                return Some(number_of(&t.text.replace('_', "")));
            }
            // CGFloat(2), Double(1.5)
            if t.kind == Kind::Ident
                && ["CGFloat", "Double", "Float"].contains(&t.text.as_str())
                && self.ts.get(self.k + 1).is_some_and(|x| x.text == "(")
            {
                self.k += 2;
                let v = self.expr();
                if self.ts.get(self.k).is_none_or(|x| x.text != ")") {
                    return None;
                }
                self.k += 1;
                return v;
            }
            None
        }
    }
    let mut p = P { ts, k: 0 };
    let v = p.expr();
    if p.k == ts.len() {
        v
    } else {
        None
    }
}

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

fn round(n: f64, d: i32) -> f64 {
    let p = 10f64.powi(d);
    js_round(n * p) / p
}

fn hex2(n: f64) -> String {
    let v = js_round(n.clamp(0.0, 1.0) * 255.0);
    format!("{:02x}", v as i64)
}

pub fn extract_design(root: &Path, root_str: &str) -> Design {
    let mut map: IndexMap<String, DesignValue> = IndexMap::new();
    let mut add = |kind: &str, value: Fields, u: Use| {
        let key = format!("{kind}:{}", js::stringify(&fields_json(&value)));
        map.entry(key.clone())
            .or_insert_with(|| DesignValue {
                key,
                kind: kind.into(),
                value,
                uses: vec![],
            })
            .uses
            .push(u);
    };

    for path in walk(root, &[".swift"]) {
        let src = read(&path);
        if ![
            "import SwiftUI",
            "import AppKit",
            "import Cocoa",
            "import UIKit",
        ]
        .iter()
        .any(|i| src.contains(i))
        {
            continue;
        }
        let file = rel(root, &path);
        let ts = lex(&src);
        for k in 0..ts.len() {
            let t = &ts[k];
            let next = ts.get(k + 1);
            let use_at = |line: usize| Use {
                file: file.clone(),
                line,
                name: name_before(&ts, k),
            };

            // Colours.
            if t.kind == Kind::Ident
                && ["Color", "NSColor", "UIColor", "CGColor"].contains(&t.text.as_str())
                && next.is_some_and(|n| n.text == "(")
            {
                let args = split_args(&ts, k + 1);
                let get = |labels: &[&str]| -> Option<f64> {
                    let a = args.iter().find(|x| {
                        x.label
                            .as_deref()
                            .is_some_and(|l| !l.is_empty() && labels.contains(&l))
                    })?;
                    eval_number(&a.tokens)
                };
                let r = get(&["red", "calibratedRed", "srgbRed", "deviceRed"]);
                let g = get(&["green"]);
                let b = get(&["blue"]);
                let w = get(&["white", "calibratedWhite", "deviceWhite", "gray"]);
                let a = get(&["opacity", "alpha"]).unwrap_or(1.0);
                let hex_arg = args.iter().find(|x| x.label.as_deref() == Some("hex"));
                let mut rgb: Option<[f64; 3]> = None;
                if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                    rgb = Some([r, g, b]);
                } else if let Some(w) = w {
                    rgb = Some([w, w, w]);
                } else if let Some(h) = hex_arg {
                    let tok = h.tokens.first();
                    let n = match tok {
                        Some(t) if t.kind == Kind::Number => parse_hex(&t.text.replace('_', "")),
                        Some(t) if t.value.as_deref().is_some_and(|v| !v.is_empty()) => {
                            parse_hex(&t.value.as_ref().unwrap().replacen('#', "", 1))
                        }
                        _ => f64::NAN,
                    };
                    if !n.is_nan() {
                        let i = (n as i64) as u32 as i32;
                        rgb = Some([
                            ((i >> 16) & 255) as f64 / 255.0,
                            ((i >> 8) & 255) as f64 / 255.0,
                            (i & 255) as f64 / 255.0,
                        ]);
                    }
                }
                if let Some(mut rgb) = rgb {
                    // 0–255 written as Color(red: 94, ...) without dividing.
                    if rgb.iter().any(|c| *c > 1.0) {
                        rgb = rgb.map(|c| c / 255.0);
                    }
                    let alpha = if a < 1.0 { hex2(a) } else { String::new() };
                    let hex = format!(
                        "#{}{alpha}",
                        rgb.iter().map(|c| hex2(*c)).collect::<String>()
                    );
                    add(
                        "color",
                        vec![
                            ("hex".into(), V::Str(hex)),
                            ("opacity".into(), V::Num(round(a, 3))),
                        ],
                        use_at(t.line),
                    );
                }
                continue;
            }

            // Modifiers: .font(.system(size:weight:design:)), .padding, .frame, .cornerRadius, .opacity, .spring.
            if t.punct(".")
                && next.is_some_and(|n| n.kind == Kind::Ident)
                && ts.get(k + 2).is_some_and(|x| x.text == "(")
            {
                let next = next.unwrap();
                let name = next.text.as_str();
                let args = split_args(&ts, k + 2);
                let num = |a: Option<&Arg>| a.and_then(|a| eval_number(&a.tokens));
                let labelled = |l: &str| args.iter().find(|x| x.label.as_deref() == Some(l));
                let enum_arg = |l: &str| -> Option<String> {
                    let a = labelled(l)?;
                    if a.tokens.first().is_some_and(|t| t.text == ".") {
                        a.tokens.get(1).map(|t| t.text.clone())
                    } else {
                        None
                    }
                };
                let at = Use {
                    file: file.clone(),
                    line: next.line,
                    name: name_before(&ts, k),
                };
                match name {
                    "system" => {
                        if let Some(size) = num(labelled("size")) {
                            add(
                                "font",
                                vec![
                                    ("size".into(), V::Num(size)),
                                    (
                                        "weight".into(),
                                        V::Str(
                                            enum_arg("weight").unwrap_or_else(|| "regular".into()),
                                        ),
                                    ),
                                    (
                                        "design".into(),
                                        V::Str(
                                            enum_arg("design").unwrap_or_else(|| "default".into()),
                                        ),
                                    ),
                                ],
                                at,
                            );
                        }
                    }
                    "custom"
                        if args
                            .first()
                            .and_then(|a| a.tokens.first())
                            .is_some_and(|t| t.kind == Kind::Str) =>
                    {
                        if let Some(size) =
                            num(labelled("size")).or_else(|| num(labelled("fixedSize")))
                        {
                            let family = args[0].tokens[0]
                                .value
                                .clone()
                                .unwrap_or_else(|| "?".into());
                            add(
                                "font",
                                vec![
                                    ("family".into(), V::Str(family)),
                                    ("size".into(), V::Num(size)),
                                ],
                                at,
                            );
                        }
                    }
                    "padding" => {
                        if let Some(n) = num(args.last()) {
                            let edge = if args.len() > 1
                                && args[0].tokens.first().is_some_and(|t| t.text == ".")
                            {
                                args[0]
                                    .tokens
                                    .get(1)
                                    .map(|t| t.text.clone())
                                    .unwrap_or_else(|| "all".into())
                            } else {
                                "all".into()
                            };
                            add(
                                "padding",
                                vec![("edge".into(), V::Str(edge)), ("value".into(), V::Num(n))],
                                at,
                            );
                        }
                    }
                    "frame" => {
                        for l in [
                            "width",
                            "height",
                            "minWidth",
                            "maxWidth",
                            "minHeight",
                            "maxHeight",
                            "idealWidth",
                        ] {
                            if let Some(n) = num(labelled(l)) {
                                add("size", vec![(l.into(), V::Num(n))], at.clone());
                            }
                        }
                    }
                    "cornerRadius" => {
                        if let Some(n) = num(args.first()) {
                            add("radius", vec![("value".into(), V::Num(n))], at);
                        }
                    }
                    "opacity" => {
                        if let Some(n) = num(args.first()) {
                            add("opacity", vec![("value".into(), V::Num(n))], at);
                        }
                    }
                    "spring"
                    | "interactiveSpring"
                    | "interpolatingSpring"
                    | "bouncy"
                    | "smooth"
                    | "snappy" => {
                        let mut value: Fields = vec![("curve".into(), V::Str(name.into()))];
                        for l in [
                            "response",
                            "dampingFraction",
                            "duration",
                            "bounce",
                            "stiffness",
                            "damping",
                            "blendDuration",
                        ] {
                            if let Some(n) = num(labelled(l)) {
                                value.push((l.into(), V::Num(n)));
                            }
                        }
                        if value.len() > 1 {
                            add("animation", value, at);
                        }
                    }
                    "easeIn" | "easeOut" | "easeInOut" | "linear" => {
                        if let Some(n) = num(labelled("duration")) {
                            add(
                                "animation",
                                vec![
                                    ("curve".into(), V::Str(name.into())),
                                    ("duration".into(), V::Num(n)),
                                ],
                                at,
                            );
                        }
                    }
                    "shadow" => {
                        let mut value: Fields = vec![];
                        for l in ["radius", "x", "y"] {
                            if let Some(n) = num(labelled(l)) {
                                value.push((l.into(), V::Num(n)));
                            }
                        }
                        if !value.is_empty() {
                            add("shadow", value, at);
                        }
                    }
                    _ => {}
                }
            }

            // Labelled literals inside any call: spacing:, cornerRadius:, lineWidth:.
            if t.kind == Kind::Ident
                && next.is_some_and(|n| n.text == ":")
                && ["spacing", "cornerRadius", "lineWidth"].contains(&t.text.as_str())
                && k > 0
                && ["(", ","].contains(&ts[k - 1].text.as_str())
            {
                // Value runs to the next top-level , or ).
                let mut depth = 0;
                let mut run: Vec<Token> = Vec::new();
                for x in &ts[(k + 2).min(ts.len())..] {
                    if x.kind == Kind::Punct && "([{".contains(x.text.as_str()) {
                        depth += 1;
                    }
                    if x.kind == Kind::Punct && ")]}".contains(x.text.as_str()) {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    if depth == 0 && x.text == "," {
                        break;
                    }
                    run.push(x.clone());
                }
                if let Some(n) = eval_number(&run) {
                    let kind = match t.text.as_str() {
                        "spacing" => "spacing",
                        "cornerRadius" => "radius",
                        _ => "lineWidth",
                    };
                    add(kind, vec![("value".into(), V::Num(n))], use_at(t.line));
                }
            }
        }
    }
    let mut values: Vec<DesignValue> = map.into_values().collect();
    values
        .sort_by(|a, b| js::locale_compare(&a.kind, &b.kind).then(b.uses.len().cmp(&a.uses.len())));
    Design {
        root: root_str.to_string(),
        values,
    }
}

/// `static let accent = Color(...)` → "accent": a design constant's name.
fn name_before(ts: &[Token], k: usize) -> Option<String> {
    // Walk back to the start of the statement: `let/var NAME (: Type)? =`.
    let mut j = k as i64 - 1;
    while j >= 0 && j > k as i64 - 40 {
        let t = &ts[j as usize];
        if t.kind == Kind::Punct && (t.text == "{" || t.text == "}" || t.text == ";") {
            return None;
        }
        if t.kind == Kind::Keyword
            && (t.text == "let" || t.text == "var")
            && ts
                .get(j as usize + 1)
                .is_some_and(|x| x.kind == Kind::Ident)
        {
            // Only if everything between is the declaration (name, type, '=').
            let ju = j as usize;
            let eq = (ju + 1..k).find(|&i| ts[i].punct("="));
            return if eq.is_some() && ts[ju + 1].line == ts[k].line {
                Some(ts[ju + 1].text.clone())
            } else {
                None
            };
        }
        if t.line + 1 < ts[k].line {
            return None;
        }
        j -= 1;
    }
    None
}

pub fn design_report(d: &Design) -> String {
    let mut out = vec![
        format!("# Design values: {}", base_name(&d.root)),
        String::new(),
        "Literal values found in the screen code, most used first. Named constants are the design system; the rest are one-offs worth naming.".into(),
        String::new(),
    ];
    let mut kinds: Vec<&str> = Vec::new();
    for v in &d.values {
        if !kinds.contains(&v.kind.as_str()) {
            kinds.push(&v.kind);
        }
    }
    for kind in kinds {
        let vs: Vec<&DesignValue> = d.values.iter().filter(|v| v.kind == kind).collect();
        out.extend([
            format!("## {kind} ({})", vs.len()),
            String::new(),
            "| Value | Uses | Named | First seen |".into(),
            "|---|---|---|---|".into(),
        ]);
        for v in vs.iter().take(40) {
            let mut names: Vec<&str> = Vec::new();
            for u in &v.uses {
                if let Some(n) = u.name.as_deref().filter(|n| !n.is_empty()) {
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
            }
            let shown = v
                .value
                .iter()
                .map(|(k, x)| format!("{k} {}", x.show()))
                .collect::<Vec<_>>()
                .join(", ");
            out.push(format!(
                "| {shown} | {} | {} | `{}:{}` |",
                v.uses.len(),
                names.join(", "),
                v.uses[0].file,
                v.uses[0].line
            ));
        }
        if vs.len() > 40 {
            out.push(format!("| … {} more | | | |", vs.len() - 40));
        }
        out.push(String::new());
    }
    out.join("\n")
}

/// CSS custom properties: named constants by their names, the most used one-offs by kind and rank.
pub fn design_css(d: &Design) -> String {
    let mut lines = vec![":root {".to_string()];
    let mut used: Vec<String> = Vec::new();
    let kebab = |s: &str| {
        let mut out = String::new();
        let cs: Vec<char> = s.chars().collect();
        for (i, c) in cs.iter().enumerate() {
            if i > 0
                && c.is_ascii_uppercase()
                && (cs[i - 1].is_ascii_lowercase() || cs[i - 1].is_ascii_digit())
            {
                out.push('-');
            }
            out.push(*c);
        }
        out.to_lowercase()
    };
    for v in &d.values {
        let name = v
            .uses
            .iter()
            .find_map(|u| u.name.as_deref().filter(|n| !n.is_empty()));
        let prop = if let Some(n) = name {
            Some(format!("--{}", kebab(n)))
        } else if v.uses.len() >= 2 {
            let rank = d
                .values
                .iter()
                .filter(|x| x.kind == v.kind)
                .position(|x| std::ptr::eq(x, v))
                .unwrap()
                + 1;
            Some(format!("--{}-{rank}", v.kind))
        } else {
            None
        };
        let Some(prop) = prop else { continue };
        if used.contains(&prop) {
            continue;
        }
        used.push(prop.clone());
        let field = |k: &str| get(&v.value, k).map(V::show);
        let css = match v.kind.as_str() {
            "color" => field("hex").unwrap_or_default(),
            "font" => {
                let face = match (field("family"), field("design").as_deref()) {
                    (Some(f), _) => format!("\"{f}\""),
                    (None, Some("monospaced")) => "var(--mono)".into(),
                    (None, Some("serif")) => "var(--serif)".into(),
                    _ => "var(--sans)".into(),
                };
                format!(
                    "{} {}px {face}",
                    field("weight").unwrap_or_else(|| "regular".into()),
                    field("size").unwrap_or_else(|| "undefined".into())
                )
            }
            "animation" => v
                .value
                .iter()
                .map(|(k, x)| format!("{k}={}", x.show()))
                .collect::<Vec<_>>()
                .join(" "),
            "size" => format!(
                "{}px",
                v.value.first().map(|(_, x)| x.show()).unwrap_or_default()
            ),
            "opacity" => field("value").unwrap_or_else(|| "undefined".into()),
            _ => match field("value") {
                Some(x) => format!("{x}px"),
                None => js::stringify(&fields_json(&v.value)),
            },
        };
        let comment = format!(
            "{} use{}, {}:{}",
            v.uses.len(),
            if v.uses.len() == 1 { "" } else { "s" },
            v.uses[0].file,
            v.uses[0].line
        );
        lines.push(if v.kind == "animation" {
            format!("  /* {prop}: {css} ({comment}) */")
        } else {
            format!("  {prop}: {css}; /* {comment} */")
        });
    }
    lines.push("}".into());
    lines.join("\n") + "\n"
}
