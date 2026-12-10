// Swift expressions as a small tree, for translation to other languages.
// Anything outside the supported subset fails with a reason, so a
// translator can set that piece aside instead of emitting nonsense.

use super::lexer::{matching, split_args, Kind, Token};

/// Why something couldn't be translated.
#[derive(Debug, Clone)]
pub enum Fail {
    /// Outside what the translator supports yet; the message says what.
    Unsupported(String),
    /// A fault in the translator itself.
    Internal(String),
}

impl Fail {
    pub fn message(&self) -> &str {
        match self {
            Fail::Unsupported(m) | Fail::Internal(m) => m,
        }
    }
}

pub type R<T> = Result<T, Fail>;

pub fn unsupported<T>(why: impl Into<String>) -> R<T> {
    Err(Fail::Unsupported(why.into()))
}

/// The original tool's message for reading a property of a missing value.
pub fn missing<T>(prop: &str) -> R<T> {
    Err(Fail::Internal(format!(
        "Cannot read properties of undefined (reading '{prop}')"
    )))
}

#[derive(Clone, Debug)]
pub struct CallArg {
    pub label: Option<String>,
    pub e: Expr,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Num(String),
    Str {
        value: String,
        multi: bool,
    },
    Bool(bool),
    Nil,
    Id(String),
    /// `.name`, with the type implied by context.
    Implicit(String),
    Member {
        obj: Box<Expr>,
        name: String,
        opt: bool,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
    },
    Unwrap(Box<Expr>),
    Un {
        op: String,
        e: Box<Expr>,
    },
    Bin {
        op: String,
        l: Box<Expr>,
        r: Box<Expr>,
    },
    Array(Vec<Expr>),
    Try {
        e: Box<Expr>,
        mode: String,
    },
    Index {
        obj: Box<Expr>,
        index: Box<Expr>,
    },
}

fn prec(op: &str) -> Option<u8> {
    Some(match op {
        "??" => 1,
        "||" => 2,
        "&&" => 3,
        "==" | "!=" | "<" | ">" | "<=" | ">=" | "===" | "!==" => 4,
        "..<" | "..." => 5,
        "+" | "-" => 6,
        "*" | "/" | "%" => 7,
        _ => return None,
    })
}

struct Parser<'a> {
    ts: &'a [Token],
    k: usize,
}

pub fn parse_expr(ts: &[Token]) -> R<Expr> {
    let mut p = Parser { ts, k: 0 };
    let e = p.binary(0)?;
    if p.k < ts.len() {
        return unsupported(format!("unexpected `{}`", ts[p.k].text));
    }
    Ok(e)
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a Token> {
        self.ts.get(self.k)
    }

    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        while let Some(t) = self.peek() {
            if t.kind != Kind::Punct {
                break;
            }
            let Some(p) = prec(&t.text) else { break };
            if p < min {
                break;
            }
            self.k += 1;
            // ?? is right-associative; the rest left.
            let r = self.binary(if t.text == "??" { p } else { p + 1 })?;
            l = Expr::Bin {
                op: t.text.clone(),
                l: Box::new(l),
                r: Box::new(r),
            };
        }
        if let Some(t) = self.peek() {
            if t.kind == Kind::Keyword && (t.text == "as" || t.text == "is") {
                return unsupported(format!("type cast `{}`", t.text));
            }
        }
        Ok(l)
    }

    fn unary(&mut self) -> R<Expr> {
        let Some(t) = self.peek() else {
            return unsupported("empty expression");
        };
        if t.is(Kind::Keyword, "try") {
            self.k += 1;
            let mut mode = String::new();
            if let Some(m) = self.peek() {
                if m.text == "?" || m.text == "!" {
                    mode = m.text.clone();
                    self.k += 1;
                }
            }
            return Ok(Expr::Try {
                e: Box::new(self.unary()?),
                mode,
            });
        }
        if t.is(Kind::Keyword, "await") {
            return unsupported("async code");
        }
        if t.kind == Kind::Punct && (t.text == "-" || t.text == "!") {
            self.k += 1;
            return Ok(Expr::Un {
                op: t.text.clone(),
                e: Box::new(self.unary()?),
            });
        }
        let p = self.primary()?;
        self.postfix(p)
    }

    fn primary(&mut self) -> R<Expr> {
        let Some(t) = self.ts.get(self.k) else {
            return missing("kind");
        };
        self.k += 1;
        let ts = self.ts;
        match t.kind {
            Kind::Number => return Ok(Expr::Num(t.text.clone())),
            Kind::Str => {
                let Some(v) = &t.value else {
                    return unsupported("string interpolation");
                };
                return Ok(Expr::Str {
                    value: v.clone(),
                    multi: t.multiline.unwrap_or(false),
                });
            }
            Kind::Keyword if t.text == "true" || t.text == "false" => {
                return Ok(Expr::Bool(t.text == "true"))
            }
            Kind::Keyword if t.text == "nil" => return Ok(Expr::Nil),
            Kind::Keyword if t.text == "self" || t.text == "Self" => {
                return Ok(Expr::Id(t.text.clone()))
            }
            Kind::Ident => return Ok(Expr::Id(t.text.clone())),
            _ => {}
        }
        if t.punct(".") && self.peek().is_some_and(|x| x.kind == Kind::Ident) {
            self.k += 1;
            return Ok(Expr::Implicit(ts[self.k - 1].text.clone()));
        }
        if t.punct("(") {
            let close = matching(ts, self.k - 1);
            let inner = parse_expr(&ts[self.k.min(close)..close])?;
            self.k = close + 1;
            return Ok(inner);
        }
        if t.punct("[") {
            let open = self.k - 1;
            let close = matching(ts, open);
            let parts = split_args(ts, open);
            if parts.iter().any(|p| p.label.is_some())
                || ts[open..close].iter().any(|x| x.punct(":"))
            {
                return unsupported("dictionary literal");
            }
            self.k = close + 1;
            let items = parts
                .iter()
                .map(|p| parse_expr(&p.tokens))
                .collect::<R<Vec<_>>>()?;
            return Ok(Expr::Array(items));
        }
        if t.punct("{") {
            return unsupported("closure");
        }
        if t.kind == Kind::Directive {
            return unsupported(t.text.clone());
        }
        unsupported(format!("`{}`", t.text))
    }

    fn postfix(&mut self, mut e: Expr) -> R<Expr> {
        let ts = self.ts;
        loop {
            let Some(t) = self.peek() else { return Ok(e) };
            let prev_line = ts[self.k - 1].line;
            if t.punct("(") && t.line == prev_line {
                let args = split_args(ts, self.k)
                    .into_iter()
                    .map(|a| {
                        Ok(CallArg {
                            label: a.label,
                            e: parse_expr(&a.tokens)?,
                        })
                    })
                    .collect::<R<Vec<_>>>()?;
                self.k = matching(ts, self.k) + 1;
                if self.peek().is_some_and(|x| x.punct("{")) {
                    return unsupported("trailing closure");
                }
                e = Expr::Call {
                    callee: Box::new(e),
                    args,
                };
            } else if t.kind == Kind::Punct && (t.text == "." || t.text == "?.") {
                let name = ts.get(self.k + 1);
                let Some(name) =
                    name.filter(|n| matches!(n.kind, Kind::Ident | Kind::Keyword | Kind::Number))
                else {
                    return unsupported("member access");
                };
                self.k += 2;
                e = Expr::Member {
                    obj: Box::new(e),
                    name: name.text.clone(),
                    opt: t.text == "?.",
                };
            } else if t.punct("!") && t.line == prev_line {
                self.k += 1;
                e = Expr::Unwrap(Box::new(e));
            } else if t.punct("[") && t.line == prev_line {
                let close = matching(ts, self.k);
                let index = parse_expr(&ts[(self.k + 1).min(close)..close])?;
                self.k = close + 1;
                e = Expr::Index {
                    obj: Box::new(e),
                    index: Box::new(index),
                };
            } else if t.punct("?") && ts.get(self.k + 1).is_some_and(|x| x.text == ".") {
                // x?.y written as `?` `.`
                self.k += 1;
                let Some(name) = ts.get(self.k + 1) else {
                    return missing("text");
                };
                self.k += 2;
                e = Expr::Member {
                    obj: Box::new(e),
                    name: name.text.clone(),
                    opt: true,
                };
            } else if t.punct("{") && t.line == prev_line {
                return unsupported("trailing closure");
            } else {
                return Ok(e);
            }
        }
    }
}
