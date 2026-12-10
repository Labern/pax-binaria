// Signatures read from an existing Rust port: free functions, struct fields,
// and methods, so translated calls fit the port as it actually is.

use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub struct RustFn {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub ret: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct RustSigs {
    pub fns: IndexMap<String, RustFn>,
    pub structs: IndexMap<String, IndexMap<String, String>>,
    pub methods: IndexMap<String, IndexSet<String>>,
    pub enums: IndexMap<String, Vec<String>>,
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}

re!(STRUCT, r"pub struct ([A-Za-z0-9_]+)\s*\{([^}]*)\}");
re!(FIELD, r"pub ([A-Za-z0-9_]+):\s*([^,\n]+)");
re!(ENUM, r"pub enum ([A-Za-z0-9_]+)\s*\{([^}]*)\}");
re!(VARIANT, r"(?m)^\s*([A-Za-z0-9_]+)");
re!(IMPL, r"impl ([A-Za-z0-9_]+)\s*\{");
re!(METHOD, r"pub fn ([A-Za-z0-9_]+)\s*\(\s*&self");
re!(
    FN,
    r"(?m)^pub fn ([A-Za-z0-9_]+)\s*(?:<[^>]*>)?\s*\(([^)]*)\)\s*(?:->\s*([^{]+))?\{"
);
re!(MUT, r"^mut\s+");

pub fn read_rust(src: &str) -> RustSigs {
    let mut sigs = RustSigs::default();
    // Drop test modules: we want the API, not its tests.
    let api = match src.find("#[cfg(test)]") {
        Some(i) => &src[..i],
        None => src,
    };

    for m in STRUCT.captures_iter(api) {
        let mut fields = IndexMap::new();
        for f in FIELD.captures_iter(&m[2]) {
            fields.insert(f[1].to_string(), crate::js::trim(&f[2]).to_string());
        }
        sigs.structs.insert(m[1].to_string(), fields);
    }
    for m in ENUM.captures_iter(api) {
        sigs.enums.insert(
            m[1].to_string(),
            VARIANT
                .captures_iter(&m[2])
                .map(|x| x[1].to_string())
                .collect(),
        );
    }
    // impl blocks: methods taking &self.
    let bytes = api.as_bytes();
    for m in IMPL.captures_iter(api) {
        let whole = m.get(0).unwrap();
        let start = whole.end() - 1;
        let mut depth = 0;
        let mut i = start;
        while i < bytes.len() {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let body = &api[start..i.min(api.len())];
        let set = sigs.methods.entry(m[1].to_string()).or_default();
        for f in METHOD.captures_iter(body) {
            set.insert(f[1].to_string());
        }
    }
    for m in FN.captures_iter(api) {
        let params = split_top(&m[2])
            .into_iter()
            .map(|p| crate::js::trim(&p).to_string())
            .filter(|p| !p.is_empty())
            .map(|p| match p.find(':') {
                Some(c) => (
                    MUT.replace(crate::js::trim(&p[..c]), "").into_owned(),
                    crate::js::trim(&p[c + 1..]).to_string(),
                ),
                // No type: the original kept all but the last character as the name.
                None => {
                    let mut name = p.clone();
                    name.pop();
                    (
                        MUT.replace(crate::js::trim(&name), "").into_owned(),
                        p.clone(),
                    )
                }
            })
            .collect();
        let name = m[1].to_string();
        sigs.fns.insert(
            name.clone(),
            RustFn {
                name,
                params,
                ret: m.get(3).map(|r| crate::js::trim(r.as_str()).to_string()),
            },
        );
    }
    sigs
}

fn split_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in s.chars() {
        if "<([".contains(c) {
            depth += 1;
        }
        if ">)]".contains(c) {
            depth -= 1;
        }
        if c == ',' && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !crate::js::trim(&cur).is_empty() {
        out.push(cur);
    }
    out
}
