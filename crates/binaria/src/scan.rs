// Scan: what in this app is tied to its platform, where, and what each part
// becomes on Windows, Linux and iOS. Also how much of the code is plain
// logic (Foundation only), which ports by translation rather than redesign.

use crate::files::{base_name, read, rel, walk};
use crate::js;
use crate::swift::lexer::{lex, Kind, Token};
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A platform feature from the knowledge base, kept as its JSON so reports can show every field.
#[derive(Clone, Debug)]
pub struct Feature(pub Value);

impl Feature {
    pub fn str(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }
    pub fn id(&self) -> &str {
        self.str("id").unwrap_or("")
    }
    pub fn name(&self) -> &str {
        self.str("name").unwrap_or("")
    }
    pub fn effort(&self) -> &str {
        self.str("effort").unwrap_or("")
    }
    fn detect(&self, key: &str) -> Vec<String> {
        self.0
            .get("detect")
            .and_then(|d| d.get(key))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn modules(&self, target: &str) -> Vec<String> {
        self.0
            .get("modules")
            .and_then(|m| m.get(target))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub file: String,
    pub line: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct FileInfo {
    pub file: String,
    pub lines: usize,
    pub imports: Vec<String>,
    pub kind: &'static str,
}

pub struct ScanResult {
    pub root: String,
    pub files: Vec<FileInfo>,
    pub features: Vec<(Feature, Vec<Hit>)>,
    pub unmatched_imports: IndexMap<String, Vec<String>>,
}

impl ScanResult {
    pub fn to_json(&self) -> Value {
        let mut unmatched = serde_json::Map::new();
        for (k, v) in &self.unmatched_imports {
            unmatched.insert(k.clone(), json!(v));
        }
        json!({
            "root": self.root,
            "files": self.files.iter().map(|f| json!({ "file": f.file, "lines": f.lines, "imports": f.imports, "kind": f.kind })).collect::<Vec<_>>(),
            "features": self.features.iter().map(|(f, hits)| json!({
                "feature": f.0,
                "hits": hits.iter().map(|h| json!({ "file": h.file, "line": h.line, "text": h.text })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "unmatchedImports": Value::Object(unmatched),
        })
    }
}

const LOGIC_IMPORTS: &[&str] = &[
    "Foundation",
    "XCTest",
    "Testing",
    "os",
    "CryptoKit",
    "RegexBuilder",
];
const UI_IMPORTS: &[&str] = &["SwiftUI", "AppKit", "Cocoa", "UIKit"];

/// The knowledge base that ships inside the binary, so `binaria` works from anywhere.
pub const KNOWLEDGE: &str = include_str!("../../../knowledge/platforms.json");

pub fn load_knowledge(text: &str) -> Vec<Feature> {
    let v: Value = serde_json::from_str(text).unwrap_or_else(|e| {
        eprintln!("binaria: the knowledge base isn't valid JSON: {e}");
        std::process::exit(1);
    });
    v.get("features")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(Feature)
        .collect()
}

fn is_word(s: &str) -> bool {
    let s = s.strip_prefix('@').unwrap_or(s);
    let mut c = s.chars();
    c.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

pub fn scan(root: &Path, root_str: &str, knowledge: &[Feature]) -> ScanResult {
    let mut result = ScanResult {
        root: root_str.to_string(),
        files: vec![],
        features: vec![],
        unmatched_imports: IndexMap::new(),
    };
    let mut hits: HashMap<String, Vec<Hit>> = HashMap::new();
    let known_imports: HashSet<String> =
        knowledge.iter().flat_map(|f| f.detect("imports")).collect();

    for path in walk(root, &[".swift"]) {
        let src = read(&path);
        let file = rel(root, &path);
        let lines: Vec<&str> = src.split('\n').collect();
        let tokens = lex(&src);
        let imports = imports_of(&tokens);
        let is_test = imports.iter().any(|i| i == "XCTest" || i == "Testing");
        let kind = if is_test {
            "test"
        } else if imports.iter().any(|i| UI_IMPORTS.contains(&i.as_str())) {
            "ui"
        } else if imports.iter().all(|i| LOGIC_IMPORTS.contains(&i.as_str())) {
            "logic"
        } else {
            "platform"
        };
        result.files.push(FileInfo {
            file: file.clone(),
            lines: lines.len(),
            imports: imports.clone(),
            kind,
        });
        if is_test {
            continue;
        }

        let mut idents: HashMap<&str, Vec<usize>> = HashMap::new();
        for t in &tokens {
            if t.kind == Kind::Ident || t.kind == Kind::Attr {
                idents.entry(t.text.as_str()).or_default().push(t.line);
            }
        }
        for f in knowledge {
            let mut found: Vec<Hit> = Vec::new();
            for imp in f.detect("imports") {
                if imports.contains(&imp) {
                    found.push(Hit {
                        file: file.clone(),
                        line: line_of_import(&tokens, &imp),
                        text: format!("import {imp}"),
                    });
                }
            }
            for sym in f.detect("symbols") {
                if is_word(&sym) {
                    for &ln in idents
                        .get(sym.as_str())
                        .map(|v| v.as_slice())
                        .unwrap_or(&[])
                    {
                        found.push(Hit {
                            file: file.clone(),
                            line: ln,
                            text: js::trim(lines[ln - 1]).to_string(),
                        });
                    }
                } else {
                    // Patterns with punctuation: match the line text, outside comments.
                    for (k, l) in lines.iter().enumerate() {
                        if l.contains(sym.as_str()) && !js::trim_start(l).starts_with("//") {
                            found.push(Hit {
                                file: file.clone(),
                                line: k + 1,
                                text: js::trim(l).to_string(),
                            });
                        }
                    }
                }
            }
            if !found.is_empty() {
                let all = hits.entry(f.id().to_string()).or_default();
                let mut seen: HashSet<(String, usize)> =
                    all.iter().map(|h| (h.file.clone(), h.line)).collect();
                for h in found {
                    if seen.insert((h.file.clone(), h.line)) {
                        all.push(h);
                    }
                }
            }
        }
        for imp in &imports {
            if !LOGIC_IMPORTS.contains(&imp.as_str())
                && !UI_IMPORTS.contains(&imp.as_str())
                && !known_imports.contains(imp)
            {
                result
                    .unmatched_imports
                    .entry(imp.clone())
                    .or_default()
                    .push(file.clone());
            }
        }
    }
    for f in knowledge {
        if let Some(mut h) = hits.remove(f.id()) {
            h.sort_by(|a, b| js::locale_compare(&a.file, &b.file).then(a.line.cmp(&b.line)));
            result.features.push((f.clone(), h));
        }
    }
    let rank = |e: &str| match e {
        "high" => 0,
        "medium" => 1,
        "low" => 2,
        _ => 3,
    };
    result.features.sort_by(|a, b| {
        rank(a.0.effort())
            .cmp(&rank(b.0.effort()))
            .then(b.1.len().cmp(&a.1.len()))
    });
    result
}

fn imports_of(tokens: &[Token]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, t) in tokens.iter().enumerate() {
        if t.is(Kind::Keyword, "import") {
            // import struct Foo.Bar / @testable import X
            let mut j = k + 1;
            if tokens.get(j).is_some_and(|x| x.kind == Kind::Keyword) {
                j += 1;
            }
            if let Some(x) = tokens.get(j) {
                if !out.contains(&x.text) {
                    out.push(x.text.clone());
                }
            }
        }
    }
    out
}

fn line_of_import(tokens: &[Token], name: &str) -> usize {
    tokens
        .iter()
        .enumerate()
        .find(|(i, t)| t.text == name && *i > 0 && tokens[i - 1].text == "import")
        .map(|(_, t)| t.line)
        .unwrap_or(1)
}

pub fn scan_report(r: &ScanResult, target: &str) -> String {
    let by = |k: &str| r.files.iter().filter(|f| f.kind == k).collect::<Vec<_>>();
    let sum = |fs: &[&FileInfo]| fs.iter().map(|f| f.lines).sum::<usize>();
    let app: Vec<&FileInfo> = r.files.iter().filter(|f| f.kind != "test").collect();
    let total = sum(&app);
    let pct = |n: usize| {
        if total > 0 {
            ((n as f64 / total as f64) * 100.0 + 0.5).floor() as i64
        } else {
            0
        }
    };
    let (logic, ui, platform, test) = (by("logic"), by("ui"), by("platform"), by("test"));
    let mut out: Vec<String> = vec![
        format!("# Porting scan: {}", base_name(&r.root)),
        String::new(),
        format!("{} Swift files, {total} lines of app code, {} lines of tests.", r.files.len(), sum(&test)),
        String::new(),
        "| Kind of code | Files | Lines | Share | How it ports |".into(),
        "|---|---|---|---|---|".into(),
        format!("| Plain logic (Foundation only) | {} | {} | {}% | Translate function by function, with its tests |", logic.len(), sum(&logic), pct(sum(&logic))),
        format!("| Screens (SwiftUI/AppKit/UIKit) | {} | {} | {}% | Rebuild from its numbers; compare at real size |", ui.len(), sum(&ui), pct(sum(&ui))),
        format!("| Other platform code | {} | {} | {}% | Each feature below needs a target answer |", platform.len(), sum(&platform), pct(sum(&platform))),
        format!("| Tests | {} | {} | | Translate case for case: they prove the port |", test.len(), sum(&test)),
        String::new(),
        "## Platform features found".into(),
        String::new(),
    ];
    if r.features.is_empty() {
        out.extend(["None from the knowledge base.".to_string(), String::new()]);
    }
    for (f, hits) in &r.features {
        let mut files: Vec<&str> = Vec::new();
        for h in hits {
            if !files.contains(&h.file.as_str()) {
                files.push(&h.file);
            }
        }
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        out.push(format!(
            "### {} ({} effort, {})",
            f.name(),
            f.effort(),
            f.str("source").unwrap_or("")
        ));
        out.push(String::new());
        let more = if files.len() > 6 { ", …" } else { "" };
        out.push(format!(
            "{} place{} in {} file{}: {}{more}",
            hits.len(),
            plural(hits.len()),
            files.len(),
            plural(files.len()),
            files[..files.len().min(6)].join(", ")
        ));
        out.push(String::new());
        let targets: Vec<&str> = if target == "all" {
            vec!["windows", "linux", "ios"]
        } else {
            vec![target]
        };
        for t in targets {
            let title = t[..1].to_uppercase() + &t[1..];
            out.push(format!(
                "- **{title}:** {}",
                f.str(t).unwrap_or("undefined")
            ));
            let mods = f.modules(t);
            if !mods.is_empty() {
                out.push(format!(
                    "  - **Ready-made:** {}",
                    mods.iter()
                        .map(|m| format!("`{m}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        if let Some(note) = f.str("note").filter(|n| !n.is_empty()) {
            out.push(format!("- **Precedent:** {note}"));
        }
        out.extend([
            String::new(),
            "<details><summary>Where</summary>".into(),
            String::new(),
        ]);
        for h in hits.iter().take(12) {
            out.push(format!(
                "- `{}:{}` {}",
                h.file,
                h.line,
                js::slice16(&h.text, 110).replace('|', "\\|")
            ));
        }
        out.push(if hits.len() > 12 {
            format!("- … {} more", hits.len() - 12)
        } else {
            String::new()
        });
        out.extend(["</details>".to_string(), String::new()]);
    }
    if !r.unmatched_imports.is_empty() {
        out.extend([
            "## Frameworks the knowledge base doesn't cover yet".to_string(),
            String::new(),
            "Each needs a target answer; add one to `knowledge/platforms.json` once decided."
                .into(),
            String::new(),
        ]);
        for (imp, fs) in &r.unmatched_imports {
            let mut uniq: Vec<&str> = Vec::new();
            for f in fs {
                if !uniq.contains(&f.as_str()) {
                    uniq.push(f);
                }
            }
            out.push(format!(
                "- `{imp}`: {}",
                uniq[..uniq.len().min(5)].join(", ")
            ));
        }
        out.push(String::new());
    }
    out.join("\n")
}
