// Checks: one list of everything a port must prove, in four parts.
//   Logic     — the source's own tests, translated (they run with the port's tests).
//   Screens   — every view, with the numbers it uses, to compare side by side at real size.
//   Platform  — every platform feature the source uses, with the target's answer, checked on the real machine.
//   Bugs      — every bug found on any platform, re-checked on every platform.
// Differences the port makes on purpose (a tray instead of a menu bar) are
// recorded once in port/differences.json, so they're expected, not re-reported.
// Results go in port/results.json and carry over between runs.

use crate::design::Design;
use crate::files::{read, rel, walk};
use crate::scan::ScanResult;
use crate::swift::lexer::{lex, Kind};
use crate::translate::Translation;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Check {
    pub id: String,
    pub part: &'static str,
    pub what: String,
    pub where_: Option<String>,
    pub how: String,
    pub expected: Option<String>,
}

impl Check {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), self.id.clone().into());
        m.insert("part".into(), self.part.into());
        m.insert("what".into(), self.what.clone().into());
        if let Some(w) = &self.where_ {
            m.insert("where".into(), w.clone().into());
        }
        m.insert("how".into(), self.how.clone().into());
        if let Some(e) = &self.expected {
            m.insert("expected".into(), e.clone().into());
        }
        Value::Object(m)
    }
}

pub struct Checks {
    pub checks: Vec<Check>,
    pub results: Value,
}

fn load(p: &Path, fallback: Value) -> Value {
    if !p.exists() {
        return fallback;
    }
    serde_json::from_str(&read(p)).unwrap_or_else(|e| {
        eprintln!("binaria: {} isn't valid JSON: {e}", p.display());
        std::process::exit(1);
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// SwiftUI views: `struct X: View`, with their file and line.
pub fn screens(root: &Path) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    for p in walk(root, &[".swift"]) {
        let src = read(&p);
        if !src.contains("import SwiftUI") {
            continue;
        }
        let ts = lex(&src);
        for k in 0..ts.len().saturating_sub(3) {
            if ts[k].text == "struct" && ts[k + 1].kind == Kind::Ident && ts[k + 2].text == ":" {
                let mut j = k + 3;
                while j < ts.len() && ts[j].text != "{" {
                    if ts[j].text == "View" {
                        out.push((ts[k + 1].text.clone(), rel(root, &p), ts[k].line));
                        break;
                    }
                    j += 1;
                }
            }
        }
    }
    out
}

pub fn build_checks(
    root: &Path,
    target: &str,
    sc: &ScanResult,
    d: &Design,
    t: Option<&Translation>,
    port_dir: &Path,
) -> Checks {
    let bugs = load(&port_dir.join("bugs.json"), Value::Array(vec![]));
    let diffs = load(&port_dir.join("differences.json"), Value::Array(vec![]));
    let results = load(&port_dir.join("results.json"), Value::Object(Map::new()));
    let diffs = diffs.as_array().cloned().unwrap_or_default();
    let diff_for = |source: &str| {
        diffs.iter().find(|x| {
            s(x, "source") == source && (s(x, "platform") == target || s(x, "platform") == "all")
        })
    };
    let expected =
        |source: &str| diff_for(source).map(|x| format!("{} ({})", s(x, "target"), s(x, "why")));
    let mut checks = Vec::new();

    if let Some(t) = t {
        checks.push(Check {
            id: "logic:translated".into(),
            part: "logic",
            what: format!("{} translated tests pass", t.translated),
            where_: None,
            how: "Run the port's unit tests (cargo test).".into(),
            expected: None,
        });
        if t.ignored > 0 {
            checks.push(Check {
                id: "logic:by-hand".into(),
                part: "logic",
                what: format!("{} tests ported by hand", t.ignored),
                where_: None,
                how: "Each ignored test in tests.rs is rewritten by hand and un-ignored; see tests.md for why each was left.".into(),
                expected: None,
            });
        }
    }

    let mut by_file: HashMap<&str, usize> = HashMap::new();
    for v in &d.values {
        for u in &v.uses {
            *by_file.entry(u.file.as_str()).or_insert(0) += 1;
        }
    }
    for (name, file, line) in screens(root) {
        let n = by_file.get(file.as_str()).copied().unwrap_or(0);
        let extra = if n > 0 {
            format!(" {n} design values in this file (design.md).")
        } else {
            String::new()
        };
        checks.push(Check {
            id: format!("screen:{name}"),
            part: "screens",
            what: name.clone(),
            where_: Some(format!("{file}:{line}")),
            how: format!("Open it on both platforms at real size, side by side: layout, spacing, fonts, colours, wording, states.{extra}"),
            expected: expected(&name),
        });
    }

    for (f, hits) in &sc.features {
        if f.id() == "swiftui" || f.id() == "appkit" {
            continue; // umbrellas: covered by the screens and the specific features
        }
        let answer = f
            .str(target)
            .or_else(|| f.str("windows"))
            .unwrap_or("undefined");
        let first = hits.first();
        checks.push(Check {
            id: format!("platform:{}", f.id()),
            part: "platform",
            what: f.name().into(),
            where_: Some(format!(
                "{} places, e.g. {}:{}",
                hits.len(),
                first.map(|h| h.file.as_str()).unwrap_or("undefined"),
                first
                    .map(|h| h.line.to_string())
                    .unwrap_or("undefined".into())
            )),
            how: format!("On the real {target} machine: {answer}"),
            expected: expected(f.id()),
        });
    }

    for b in bugs.as_array().cloned().unwrap_or_default() {
        if s(&b, "status") == "wontfix" {
            continue;
        }
        checks.push(Check {
            id: format!("bug:{}", s(&b, "id")),
            part: "bugs",
            what: format!(
                "{} ({}, found on {})",
                s(&b, "title"),
                s(&b, "status"),
                s(&b, "found")
            ),
            where_: None,
            how: s(&b, "check").into(),
            expected: None,
        });
    }
    Checks { checks, results }
}

pub fn checks_report(target: &str, c: &Checks) -> String {
    let runs = |id: &str| -> Vec<Value> {
        c.results
            .get(id)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|x| s(x, "platform") == target)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };
    let status = |id: &str| match runs(id).last() {
        Some(r) => {
            let mark = match s(r, "status") {
                "pass" => "✅",
                "fail" => "❌",
                _ => "–",
            };
            let note = r
                .get("note")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map(|n| format!(" {n}"))
                .unwrap_or_default();
            format!("{mark} {}{note}", s(r, "date"))
        }
        None => "not yet".into(),
    };
    let done = c
        .checks
        .iter()
        .filter(|x| runs(&x.id).iter().any(|r| s(r, "status") == "pass"))
        .count();
    let mut out = vec![
        format!("# Port checks: {target}"),
        String::new(),
        format!("{done} of {} checks passed on {target}.", c.checks.len()),
        String::new(),
        "Record results in `port/results.json`, bugs in `port/bugs.json`, and differences made on purpose in `port/differences.json`.".into(),
        String::new(),
    ];
    for (part, title) in [
        ("logic", "Logic"),
        ("screens", "Screens"),
        ("platform", "Platform"),
        ("bugs", "Bugs"),
    ] {
        let xs: Vec<&Check> = c.checks.iter().filter(|x| x.part == part).collect();
        if xs.is_empty() {
            continue;
        }
        out.extend([
            format!("## {title} ({})", xs.len()),
            String::new(),
            "| Check | How | Expected difference | Result |".into(),
            "|---|---|---|---|".into(),
        ]);
        for x in xs {
            let at = x
                .where_
                .as_ref()
                .map(|w| format!("<br>`{w}`"))
                .unwrap_or_default();
            out.push(format!(
                "| **{}**{at} | {} | {} | {} |",
                x.what,
                x.how,
                x.expected.as_deref().unwrap_or(""),
                status(&x.id)
            ));
        }
        out.push(String::new());
    }
    out.join("\n")
}
