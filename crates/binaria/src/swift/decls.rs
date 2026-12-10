// Declarations read from Swift source: functions (with labels, types and
// default values), and struct/class stored and computed properties.

use super::lexer::{lex, matching, show, split_args, tokens_json, Kind, Token};
use crate::js;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

#[derive(Clone, Debug)]
pub struct Param {
    pub label: Option<String>,
    pub name: String,
    pub ty: String,
    pub def: Option<Vec<Token>>,
}

#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Option<String>,
    pub body: Option<Vec<Token>>,
    pub owner: Option<String>,
}

impl Func {
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("name".into(), self.name.clone().into());
        let params = self.params.iter().map(|p| {
            let mut m = Map::new();
            if let Some(l) = &p.label {
                m.insert("label".into(), l.clone().into());
            }
            m.insert("name".into(), p.name.clone().into());
            m.insert("type".into(), p.ty.clone().into());
            if let Some(d) = &p.def {
                m.insert("def".into(), tokens_json(d));
            }
            Value::Object(m)
        });
        o.insert("params".into(), Value::Array(params.collect()));
        if let Some(r) = &self.ret {
            o.insert("ret".into(), r.clone().into());
        }
        if let Some(b) = &self.body {
            o.insert("body".into(), tokens_json(b));
        }
        if let Some(w) = &self.owner {
            o.insert("owner".into(), w.clone().into());
        }
        Value::Object(o)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Struct {
    pub props: IndexMap<String, String>,
    pub computed: IndexSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Decls {
    pub funcs: IndexMap<String, Vec<Func>>,
    pub structs: IndexMap<String, Struct>,
    pub enums: IndexMap<String, Vec<String>>,
}

impl Decls {
    /// Every function, in the order they were declared.
    pub fn all_funcs(&self) -> impl Iterator<Item = &Func> {
        self.funcs.values().flatten()
    }
}

/// Reads a type starting at k; returns its text (`[String: Any]`, `Date?`, `(Date, Double)`) and the index after it.
pub fn read_type(ts: &[Token], k: usize) -> (String, usize) {
    let mut s = String::new();
    let mut depth = 0i32;
    let mut j = k;
    while j < ts.len() {
        let t = &ts[j];
        if t.kind == Kind::Punct && "([<".contains(t.text.as_str()) {
            depth += 1;
        }
        if t.kind == Kind::Punct && ")]>".contains(t.text.as_str()) {
            if depth == 0 {
                break;
            }
            depth -= 1;
        }
        if depth == 0 && t.kind == Kind::Punct && [",", "=", "{", ")"].contains(&t.text.as_str()) {
            break;
        }
        if depth == 0
            && t.kind == Kind::Keyword
            && ["where", "throws", "async", "rethrows"].contains(&t.text.as_str())
        {
            break;
        }
        if depth == 0 && t.punct("->") {
            break;
        }
        s.push_str(&t.text);
        if t.text == ":" || t.text == "," {
            s.push(' ');
        }
        // A type ends at the end of its line unless brackets are open.
        if let Some(next) = ts.get(j + 1) {
            if depth == 0 && next.line != t.line && !["?", "!", "."].contains(&next.text.as_str()) {
                j += 1;
                break;
            }
        }
        j += 1;
    }
    (js::trim(&s).to_string(), j)
}

fn find_from(ts: &[Token], after: usize, text: &str) -> Option<usize> {
    (after + 1..ts.len()).find(|&i| ts[i].punct(text))
}

// Test classes hold helpers we treat as free functions.
fn is_free_owner(owner: &str) -> bool {
    owner.ends_with("Test") || owner.ends_with("Tests")
}

pub fn read_decls(src: &str, into: &mut Decls) {
    let ts = lex(src);
    // Brace depth before each token, for "at the type's own level".
    let mut depth_before = Vec::with_capacity(ts.len() + 1);
    let mut d = 0i64;
    for t in &ts {
        depth_before.push(d);
        if t.punct("{") {
            d += 1;
        } else if t.punct("}") {
            d -= 1;
        }
    }
    let mut owners: Vec<(String, usize)> = Vec::new();
    for k in 0..ts.len() {
        while owners.last().is_some_and(|o| k > o.1) {
            owners.pop();
        }
        let t = &ts[k];
        let owner = owners.last().map(|o| o.0.clone());

        if t.kind == Kind::Keyword
            && ["struct", "class", "enum", "extension", "actor"].contains(&t.text.as_str())
            && ts.get(k + 1).is_some_and(|x| x.kind == Kind::Ident)
        {
            let name = ts[k + 1].text.clone();
            let Some(open) = find_from(&ts, k, "{") else {
                continue;
            };
            let close = matching(&ts, open);
            if t.text == "enum" {
                let mut cases = Vec::new();
                for j in open..close {
                    if ts[j].is(Kind::Keyword, "case") {
                        let mut m = j + 1;
                        while m < close && ts[m].line == ts[j].line {
                            if ts[m].kind == Kind::Ident
                                && ts[m - 1].text != ":"
                                && ts[m - 1].text != "."
                            {
                                cases.push(ts[m].text.clone());
                            }
                            m += 1;
                        }
                    }
                }
                into.enums.insert(name.clone(), cases);
            }
            if t.text != "extension" && t.text != "enum" {
                into.structs.entry(name.clone()).or_default();
            }
            owners.push((name, close));
            continue;
        }

        // Properties: let/var name: Type (= …) or { computed }.
        if let Some(owner) = &owner {
            if t.kind == Kind::Keyword
                && (t.text == "let" || t.text == "var")
                && ts.get(k + 1).is_some_and(|x| x.kind == Kind::Ident)
                && ts.get(k + 2).is_some_and(|x| x.text == ":")
            {
                // Only at the type's own level, not inside a method.
                let depth_ok = depth_before[k] == owners.len() as i64;
                if let Some(st) = into.structs.get_mut(owner) {
                    if depth_ok {
                        let (ty, end) = read_type(&ts, k + 3);
                        st.props.insert(ts[k + 1].text.clone(), ty);
                        if ts.get(end).is_some_and(|x| x.text == "{") {
                            st.computed.insert(ts[k + 1].text.clone());
                        }
                    }
                }
                continue;
            }
        }

        if t.kind == Kind::Keyword && (t.text == "func" || t.text == "init") {
            let is_init = t.text == "init";
            let name = if is_init {
                Some("init".to_string())
            } else {
                ts.get(k + 1).map(|x| x.text.clone())
            };
            let open = find_from(&ts, k, "(");
            let (Some(name), Some(open)) = (name.filter(|n| !n.is_empty()), open) else {
                continue;
            };
            let close = matching(&ts, open);
            let mut params = Vec::new();
            for a in split_args(&ts, open) {
                // label name: Type = default   |   name: Type   |   _ name: Type
                let at = &a.tokens;
                let (label, pname, rest): (Option<String>, String, &[Token]) =
                    if let Some(l) = &a.label {
                        (Some(l.clone()), l.clone(), &at[..])
                    } else if at.len() >= 3 && at[2].text == ":" {
                        let label = if at[0].text == "_" {
                            None
                        } else {
                            Some(at[0].text.clone())
                        };
                        (label, at[1].text.clone(), &at[3..])
                    } else {
                        continue;
                    };
                let eq = rest.iter().position(|x| x.punct("="));
                let type_toks = match eq {
                    Some(e) => &rest[..e],
                    None => rest,
                };
                params.push(Param {
                    label,
                    name: pname,
                    ty: js::no_space(&show(type_toks)),
                    def: eq.map(|e| rest[e + 1..].to_vec()),
                });
            }
            let mut ret = None;
            let mut j = close + 1;
            while ts.get(j).is_some_and(|x| {
                x.kind == Kind::Keyword
                    && ["throws", "async", "rethrows"].contains(&x.text.as_str())
            }) {
                j += 1;
            }
            if ts.get(j).is_some_and(|x| x.text == "->") {
                ret = Some(js::no_space(&read_type(&ts, j + 1).0));
            }
            let body = match find_from(&ts, close, "{") {
                Some(b) if ts[b].line as i64 - ts[close].line as i64 <= 2 => {
                    Some(ts[b + 1..matching(&ts, b).max(b + 1)].to_vec())
                }
                _ => None,
            };
            let key = if is_init {
                format!("{}.init", owner.as_deref().unwrap_or("undefined"))
            } else {
                match &owner {
                    Some(o) if !is_free_owner(o) => format!("{o}.{name}"),
                    _ => name.clone(),
                }
            };
            let f = Func {
                name: if is_init {
                    owner.clone().unwrap_or_else(|| "init".into())
                } else {
                    name
                },
                params,
                ret,
                body,
                owner,
            };
            into.funcs.entry(key).or_default().push(f);
        }
    }
}

pub fn decls_of(src: &str) -> Decls {
    let mut d = Decls::default();
    read_decls(src, &mut d);
    d
}
