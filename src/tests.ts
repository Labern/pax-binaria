// Tests: Swift test suites (XCTest and Swift Testing) translated to Rust
// tests, case for case. Calls are fitted to the Rust port's real signatures
// when one is given (argument order, Option, &str, parameters the port added);
// otherwise to the Swift declarations. A test that can't be translated is
// still emitted, ignored, with the reason — so the output always compiles
// and shows what's left to do by hand.

import { lex, matching, show, type Token } from "./swift/lexer.ts";
import { parseExpr, Unsupported, type Expr } from "./swift/expr.ts";
import { readDecls, emptyDecls, type Decls, type Func, type Param } from "./swift/decls.ts";
import { readRust, type RustSigs, type RustFn } from "./rust/sigs.ts";
import { walk, read, rel } from "./files.ts";

export interface TestCase { name: string; line: number; body: Token[]; swift: string }
export interface Suite { name: string; file: string; tests: TestCase[]; helpers: Func[]; props: { name: string; tokens: Token[] }[] }

export function extractTests(root: string): Suite[] {
  const suites: Suite[] = [];
  for (const path of walk(root, [".swift"])) {
    const src = read(path);
    if (!/import (XCTest|Testing)/.test(src)) continue;
    const file = rel(root, path);
    const ts = lex(src);
    const lines = src.split("\n");
    const fileDecls = readDecls(src);
    const fileHelpers = [...fileDecls.funcs.values()].flat().filter((f) => !f.owner);
    const firstSuite = suites.length;
    for (let k = 0; k < ts.length; k++) {
      // class X: XCTestCase { … }   |   struct X { @Test func … }   |   @Suite struct X
      if (ts[k].kind === "keyword" && (ts[k].text === "class" || ts[k].text === "struct") && ts[k + 1]?.kind === "ident") {
        const open = ts.findIndex((x, i) => i > k && x.text === "{" && x.kind === "punct");
        const close = matching(ts, open);
        const inner = ts.slice(open + 1, close);
        const isXC = ts.slice(k, open).some((x) => x.text === "XCTestCase");
        const isST = inner.some((x) => x.kind === "attr" && x.text === "@Test");
        if (!isXC && !isST) continue;
        const suite: Suite = { name: ts[k + 1].text, file, tests: [], helpers: [], props: [] };
        const decls = readDecls(show(ts.slice(k, close + 1)));
        for (let j = 0; j < inner.length; j++) {
          const t = inner[j];
          const depth = depthAt(inner, j);
          if (depth !== 0) continue;
          if (t.kind === "keyword" && t.text === "func") {
            const name = inner[j + 1].text;
            const bodyOpen = inner.findIndex((x, i) => i > j && x.text === "{" && x.kind === "punct");
            const bodyClose = matching(inner, bodyOpen);
            const isTest = isXC ? name.startsWith("test") : inner.slice(Math.max(0, j - 4), j).some((x) => x.text === "@Test");
            if (isTest) {
              suite.tests.push({ name, line: t.line, body: inner.slice(bodyOpen + 1, bodyClose), swift: lines.slice(t.line - 1, inner[bodyClose].line).join("\n") });
            } else if (!["setUp", "tearDown", "setUpWithError", "tearDownWithError"].includes(name)) {
              const f = [...decls.funcs.values()].flat().find((x) => x.name === name);
              // Keep the original tokens: they carry the line breaks that end statements.
              if (f) suite.helpers.push({ ...f, body: inner.slice(bodyOpen + 1, bodyClose) });
            }
            j = bodyClose;
          } else if (t.kind === "keyword" && (t.text === "let" || t.text === "var") && inner[j + 2]?.text === "=") {
            const end = statementEnd(inner, j);
            suite.props.push({ name: inner[j + 1].text, tokens: inner.slice(j + 3, end) });
            j = end - 1;
          }
        }
        suites.push(suite);
        k = close;
      }
    }
    for (const s of suites.slice(firstSuite)) for (const h of fileHelpers) if (!s.helpers.some((x) => x.name === h.name)) s.helpers.push(h);
  }
  return suites;
}

function depthAt(ts: Token[], k: number): number {
  let d = 0;
  for (let i = 0; i < k; i++) if (ts[i].kind === "punct") { if ("([{".includes(ts[i].text)) d++; else if (")]}".includes(ts[i].text)) d--; }
  return d;
}

const CONTINUES = new Set(["(", "[", ",", "=", "+", "-", "*", "/", "&&", "||", "??", "==", "!=", "<", ">", "<=", ">=", ".", "?.", ":", "->", "in"]);

/** Index just past the statement starting at k. */
function statementEnd(ts: Token[], k: number): number {
  let depth = 0;
  for (let j = k; j < ts.length; j++) {
    const t = ts[j];
    if (t.kind === "punct" && "([{".includes(t.text)) depth++;
    if (t.kind === "punct" && ")]}".includes(t.text)) depth--;
    if (depth < 0) return j;
    if (depth === 0 && t.kind === "punct" && t.text === ";") return j;
    const next = ts[j + 1];
    if (depth === 0 && next && next.line > t.line && !CONTINUES.has(t.text) && !(next.kind === "punct" && [".", "?.", "+", "-", "*", "/", "&&", "||", "??", "==", ")", "]", "}"].includes(next.text) && next.text !== "-")) {
      // "-" at a line start is more often a new statement's negative number… but rarely in tests; treat as new statement.
      return j + 1;
    }
  }
  return ts.length;
}

function statements(ts: Token[]): Token[][] {
  const out: Token[][] = [];
  let k = 0;
  while (k < ts.length) {
    if (ts[k].text === ";") { k++; continue; }
    const end = statementEnd(ts, k);
    out.push(ts.slice(k, end));
    k = end;
  }
  return out;
}

// --- Names -----------------------------------------------------------------

const RUST_KEYWORDS = new Set("as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while abstract become box do final macro override priv try typeof unsized virtual yield".split(" "));
/** camelCase → snake_case, never a Rust keyword (`static` → `static_`). */
export const snake = (s: string) => {
  const out = s.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2").replace(/_+/g, "_").toLowerCase();
  return RUST_KEYWORDS.has(out) ? out + "_" : out;
};
const norm = (s: string) => s.replace(/_/g, "").toLowerCase();
const pascal = (s: string) => s[0].toUpperCase() + s.slice(1);

/** The Rust name among `candidates` matching a Swift name, ignoring case and underscores. */
function pick(swift: string, candidates: Iterable<string>): string | undefined {
  const n = norm(swift);
  for (const c of candidates) if (norm(c) === n) return c;
  return undefined;
}

// --- Types -----------------------------------------------------------------

type Ty = string; // Swift spelling: Int, Double, String, Date, X?, [X], or "?" unknown

const RUST_PRIM: Record<string, string> = { Int: "i64", Double: "f64", CGFloat: "f64", Float: "f32", Bool: "bool", String: "String", Date: "chrono::DateTime<chrono::Utc>", TimeInterval: "f64" };

// Apple types with a plain counterpart in a port. Geometry keeps its field names (x, y, width, height).
const CANON: Record<string, string> = { NSRect: "Rect", CGRect: "Rect", NSPoint: "Point", CGPoint: "Point", NSSize: "Size", CGSize: "Size", "[String:Any]": "JSON", "[String:Any]?": "JSON?" };
export const canon = (t: Ty): Ty => CANON[t.replace(/\s+/g, "")] ?? t;

function rustType(t: Ty, param = false): string | undefined {
  t = canon(t);
  if (t === "JSON") return param ? "&serde_json::Value" : "serde_json::Value";
  if (t.endsWith("?")) { const inner = rustType(t.slice(0, -1)); return inner && `Option<${inner}>`; }
  if (t.startsWith("[") && t.endsWith("]") && !t.includes(":")) { const inner = rustType(t.slice(1, -1)); return inner && (param ? `&[${inner}]` : `Vec<${inner}>`); }
  if (t === "String" && param) return "&str";
  if (RUST_PRIM[t]) return RUST_PRIM[t];
  if (/^[A-Z]\w*$/.test(t)) return t;
  return undefined;
}

function swiftTypeOfRust(r: string): Ty {
  r = r.trim();
  if (r.startsWith("Option<")) return swiftTypeOfRust(r.slice(7, -1)) + "?";
  if (r.startsWith("&")) return swiftTypeOfRust(r.slice(1));
  if (r.startsWith("Vec<")) return `[${swiftTypeOfRust(r.slice(4, -1))}]`;
  if (r === "str" || r === "String") return "String";
  if (/^[iu](8|16|32|64|size)$/.test(r)) return "Int";
  if (r === "f64" || r === "f32") return "Double";
  if (r === "bool") return "Bool";
  if (r.includes("DateTime")) return "Date";
  if (r === "Value" || r === "serde_json::Value") return "JSON";
  return r;
}

// --- Translation -----------------------------------------------------------

interface Out { code: string; ty: Ty; node: Expr }

interface Ctx {
  decls: Decls;
  rust?: RustSigs;
  locals: Map<string, Ty>;
  helpers: Map<string, Func>;
  props: Map<string, Ty>;
  notes: Set<string>;
}

function numLit(text: string, float: boolean): string {
  const t = text.replace(/_/g, "_");
  return float && !/[.eE]|^0x/.test(t) ? `${t}.0` : t;
}

function strLit(value: string, multi: boolean): string {
  if (multi || value.includes("\"") || value.includes("\\")) {
    let hashes = "#";
    while (value.includes(`"${hashes}`)) hashes += "#";
    return `r${hashes}"${value}"${hashes}`;
  }
  return JSON.stringify(value);
}

function structFields(ctx: Ctx, name: string): Record<string, string> | undefined {
  name = canon(name);
  const r = ctx.rust?.structs.get(name);
  if (r) return r;
  const s = ctx.decls.structs.get(name);
  if (!s) return undefined;
  const out: Record<string, string> = {};
  for (const [p, t] of Object.entries(s.props)) if (!s.computed.has(p)) out[snake(p)] = rustType(t) ?? "?";
  return out;
}

function fieldType(ctx: Ctx, owner: Ty, member: string): Ty {
  const base = canon(owner.replace(/\?$/, ""));
  const r = ctx.rust?.structs.get(base);
  if (r) { const f = pick(member, Object.keys(r)); if (f) return swiftTypeOfRust(r[f]); }
  const s = ctx.decls.structs.get(base);
  if (s) { const p = pick(member, Object.keys(s.props)); if (p) return s.props[p]; }
  return "?";
}

const isFloat = (t: Ty) => t === "Double" || t === "CGFloat" || t === "TimeInterval" || t === "Float";
const strip = (t: Ty) => t.replace(/\?$/, "");

function tx(e: Expr, ctx: Ctx, want?: Ty): Out {
  const out = (code: string, ty: Ty): Out => ({ code, ty, node: e });
  switch (e.k) {
    case "num": {
      const f = isFloat(strip(want ?? "")) || /[.eE]/.test(e.text);
      return out(numLit(e.text, f && !/^0x/.test(e.text)), f ? "Double" : "Int");
    }
    case "str": return out(strLit(e.value, e.multi), "String");
    case "bool": return out(String(e.v), "Bool");
    case "nil": return out("None", "nil");
    case "id": {
      if (ctx.locals.has(e.name)) return out(snake(e.name), ctx.locals.get(e.name)!);
      if (ctx.props.has(e.name)) return out(`${snake(e.name)}()`, ctx.props.get(e.name)!);
      throw new Unsupported(`unknown name \`${e.name}\``);
    }
    case "implicit": {
      const t = strip(want ?? "");
      const rustEnum = ctx.rust?.enums.get(t);
      if (rustEnum) { const c = pick(e.name, rustEnum); if (c) return out(`${t}::${c}`, t); }
      if (ctx.decls.enums.has(t)) return out(`${t}::${pascal(e.name)}`, t);
      throw new Unsupported(`\`.${e.name}\` without a known enum type`);
    }
    case "un": {
      const inner = tx(e.e, ctx, want);
      return out(`${e.op}${wrap(inner.code)}`, inner.ty);
    }
    case "unwrap": {
      const inner = tx(e.e, ctx);
      // A local may be unwrapped more than once in Swift; clone so Rust doesn't move it.
      return out(`${wrap(inner.code)}${/^\w+$/.test(inner.code) ? ".clone()" : ""}.unwrap()`, strip(inner.ty));
    }
    case "try": {
      if (e.e.k === "call" && e.e.callee.k === "id" && e.e.callee.name === "XCTUnwrap") {
        const inner = tx(e.e.args[0].e, ctx);
        return out(`${wrap(inner.code)}.unwrap()`, strip(inner.ty));
      }
      if (e.mode === "?") throw new Unsupported("`try?`");
      return tx(e.e, ctx, want);
    }
    case "array": {
      const el = want && want.startsWith("[") ? want.slice(1, -1) : undefined;
      const items = e.items.map((i) => tx(i, ctx, el));
      return out(`vec![${items.map((i) => i.code).join(", ")}]`, `[${items[0]?.ty ?? "?"}]`);
    }
    case "index": {
      const obj = tx(e.obj, ctx);
      const idx = tx(e.index, ctx, "Int");
      return out(`${wrap(obj.code)}[${idx.code} as usize]`, obj.ty.startsWith("[") ? obj.ty.slice(1, -1) : "?");
    }
    case "bin": {
      if (e.op === "??") {
        const l = tx(e.l, ctx);
        const r = tx(e.r, ctx, strip(l.ty));
        return out(`${wrap(l.code)}.unwrap_or(${r.code})`, r.ty);
      }
      if (e.op === "..<" || e.op === "...") throw new Unsupported("ranges");
      let l = tx(e.l, ctx);
      let r = tx(e.r, ctx, l.ty);
      if (isFloat(strip(r.ty)) && l.node.k === "num") l = tx(e.l, ctx, "Double");
      // Int mixed with Double: Swift would refuse too unless literals; coerce literals only.
      const ty = ["==", "!=", "<", ">", "<=", ">=", "&&", "||"].includes(e.op) ? "Bool"
        : isFloat(l.ty) || isFloat(r.ty) ? "Double" : l.ty;
      if (strip(l.ty) === "Date" && (e.op === "<" || e.op === ">" || e.op === "<=" || e.op === ">=")) return out(`${wrap(l.code)} ${e.op} ${wrap(r.code)}`, "Bool");
      return out(`${wrap(l.code)} ${e.op} ${wrap(r.code)}`, ty);
    }
    case "member": return member(e, ctx);
    case "call": return call(e, ctx, want);
  }
}

const f64of = (c: string) => (/^-?[\d_]+(\.[\d_]+)?$/.test(c) ? (c.includes(".") ? c : `${c}.0`) : /^[\w.]+(\(\))?$/.test(c) ? `${c} as f64` : `(${c}) as f64`);
const wrap = (c: string) => (/^[\w.:"()\[\]&!]+$/.test(c) && !/^-/.test(c) ? c : `(${c})`);

function member(e: Extract<Expr, { k: "member" }>, ctx: Ctx): Out {
  // Enum cases and static members: Type.member
  if (e.obj.k === "id" && /^[A-Z]/.test(e.obj.name) && !ctx.locals.has(e.obj.name)) {
    const t = e.obj.name;
    const re = ctx.rust?.enums.get(t);
    if (re) { const c = pick(e.name, re); if (c) return { code: `${t}::${c}`, ty: t, node: e }; }
    throw new Unsupported(`static member \`${t}.${e.name}\``);
  }
  const obj = tx(e.obj, ctx);
  const base = e.opt ? `${wrap(obj.code)}.as_ref().unwrap()` : obj.code;
  const ownerTy = strip(obj.ty);
  // Foundation: Date and String/collections.
  if (ownerTy === "Date") {
    if (e.name === "timeIntervalSinceReferenceDate") return { code: `swift_since_ref(${base})`, ty: "Double", node: e };
    if (e.name === "timeIntervalSince1970") return { code: `(${wrap(base)}.timestamp_millis() as f64 / 1000.0)`, ty: "Double", node: e };
  }
  if (e.name === "isEmpty") return { code: `${wrap(base)}.is_empty()`, ty: "Bool", node: e };
  if (e.name === "count" && (ownerTy === "String" || ownerTy.startsWith("["))) return { code: `(${wrap(base)}.len() as i64)`, ty: "Int", node: e };
  if (e.name === "first" && ownerTy.startsWith("[")) return { code: `${wrap(base)}.first().cloned()`, ty: ownerTy.slice(1, -1) + "?", node: e };
  if (e.name === "last" && ownerTy.startsWith("[")) return { code: `${wrap(base)}.last().cloned()`, ty: ownerTy.slice(1, -1) + "?", node: e };
  // Struct field, or a computed property the port made a method.
  const methods = ctx.rust?.methods.get(ownerTy);
  const m = methods && pick(e.name, methods);
  if (m) return { code: `${wrap(base)}.${m}()`, ty: fieldType(ctx, ownerTy, e.name), node: e };
  const fields = structFields(ctx, ownerTy);
  const f = fields && pick(e.name, Object.keys(fields));
  if (fields && !f) throw new Unsupported(`\`${ownerTy}.${e.name}\` has no counterpart in the port`);
  const ty = fieldType(ctx, ownerTy, e.name);
  const comp = ctx.decls.structs.get(ownerTy)?.computed.has(e.name);
  if (comp && !m) throw new Unsupported(`computed property \`${ownerTy}.${e.name}\` has no method in the port`);
  return { code: `${wrap(base)}.${f ?? snake(e.name)}`, ty, node: e };
}

/** Fits a translated argument to the Rust parameter type it's passed as. */
function coerce(a: Out, rust: string): string {
  rust = rust.trim();
  if (rust.startsWith("Option<")) {
    if (a.node.k === "nil") return "None";
    if (a.ty.endsWith("?")) return rust === "Option<&str>" ? `${wrap(a.code)}.as_deref()` : a.code;
    return `Some(${coerce(a, rust.slice(7, -1))})`;
  }
  if (rust === "&str") return a.node.k === "str" ? a.code : `&${wrap(a.code)}`;
  if (rust === "String") return a.node.k === "str" ? `${a.code}.to_string()` : a.ty === "String" ? `${wrap(a.code)}.to_string()` : a.code;
  if (rust.startsWith("&")) return `&${wrap(a.code)}`;
  if (rust === "f64" && a.ty === "Int" && a.node.k !== "num") return f64of(a.code);
  return a.code;
}

function defaultFor(rust: string): string | undefined {
  rust = rust.trim();
  if (rust.startsWith("Option<")) return "None";
  if (rust === "&str") return `""`;
  if (rust === "String") return "String::new()";
  if (rust.includes("DateTime")) return "chrono::Utc::now()";
  if (rust === "f64") return "0.0";
  if (/^[iu](8|16|32|64|size)$/.test(rust)) return "0";
  if (rust === "bool") return "false";
  return undefined;
}

function call(e: Extract<Expr, { k: "call" }>, ctx: Ctx, want?: Ty): Out {
  const out = (code: string, ty: Ty): Out => ({ code, ty, node: e });
  // Foundation.
  if (e.callee.k === "id" && e.callee.name === "Date") {
    if (e.args.length === 0) return out("chrono::Utc::now()", "Date");
    const a = e.args[0];
    const v = tx(a.e, ctx, "Double");
    if (a.label === "timeIntervalSinceReferenceDate") return out(`swift_ref_date(${f64of(v.code)})`, "Date");
    if (a.label === "timeIntervalSince1970") return out(`swift_epoch_date(${f64of(v.code)})`, "Date");
    if (a.label === "timeIntervalSinceNow") return out(`(chrono::Utc::now() + swift_secs(${f64of(v.code)}))`, "Date");
    throw new Unsupported(`Date(${a.label ?? ""}:)`);
  }
  if (e.callee.k === "member") {
    const objE = e.callee.obj;
    const name = e.callee.name;
    if (!(objE.k === "id" && /^[A-Z]/.test(objE.name) && !ctx.locals.has(objE.name))) {
      const obj = tx(objE, ctx);
      const base = e.callee.opt ? `${wrap(obj.code)}.as_ref().unwrap()` : obj.code;
      const ot = strip(obj.ty);
      if (ot === "Date" && name === "addingTimeInterval") return out(`(${base} + swift_secs(${f64of(tx(e.args[0].e, ctx, "Double").code)}))`, "Date");
      if (ot === "Date" && name === "timeIntervalSince") return out(`((${base} - ${tx(e.args[0].e, ctx).code}).num_milliseconds() as f64 / 1000.0)`, "Double");
      if (ot === "String" && ["hasPrefix", "hasSuffix", "contains"].includes(name)) {
        const fn = { hasPrefix: "starts_with", hasSuffix: "ends_with", contains: "contains" }[name]!;
        const arg = tx(e.args[0].e, ctx);
        return out(`${wrap(base)}.${fn}(${arg.node.k === "str" ? arg.code : `&*${wrap(arg.code)}`})`, "Bool");
      }
      const methods = ctx.rust?.methods.get(ot);
      const m = methods && pick(name, methods);
      if (m) return out(`${wrap(base)}.${m}(${e.args.map((a) => tx(a.e, ctx).code).join(", ")})`, "?");
      throw new Unsupported(`method \`${ot === "?" ? "" : ot + "."}${name}(…)\``);
    }
    const sf = ctx.decls.funcs.get(`${objE.name}.${name}`)?.[0];
    if (sf) {
      const rfn = ctx.rust && (pick(snake(name), ctx.rust.fns.keys()) ?? pick(snake(objE.name) + "_" + snake(name), ctx.rust.fns.keys()));
      if (rfn) return out(`${rfn}(${fitRust(ctx.rust!.fns.get(rfn)!, sf, e, ctx).join(", ")})`, sf.ret ?? "?");
      if (ctx.rust) throw new Unsupported(`\`${objE.name}.${name}\` has no counterpart in the port`);
      return out(`${objE.name}::${snake(name)}(${fitSwift(sf.params, e, ctx).join(", ")})`, sf.ret ?? "?");
    }
    throw new Unsupported(`static call \`${objE.name}.${name}(…)\``);
  }
  if (e.callee.k !== "id") throw new Unsupported("call on an expression");
  const name = e.callee.name;
  if (name.startsWith("XCT")) throw new Unsupported(`\`${name}\` inside an expression`);

  // A helper defined in the test class.
  const helper = ctx.helpers.get(name);
  if (helper) return out(`${snake(name)}(${fitSwift(helper.params, e, ctx).join(", ")})`, helper.ret ?? "?");

  // A struct initialiser.
  const fields = /^[A-Z]/.test(name) ? structFields(ctx, name) : undefined;
  if (fields) {
    const parts: string[] = [];
    for (const [f, ft] of Object.entries(fields)) {
      const a = e.args.find((x) => x.label && norm(x.label) === norm(f));
      if (a) {
        const v = tx(a.e, ctx, swiftTypeOfRust(ft));
        const code = coerce(v, ft);
        parts.push(code === f ? f : `${f}: ${code}`);
      } else {
        const def = ctx.decls.funcs.get(`${name}.init`)?.[0]?.params.find((p) => norm(p.name) === norm(f))?.def;
        if (def) parts.push(`${f}: ${coerce(tx(parseExpr(def), ctx, swiftTypeOfRust(ft)), ft)}`);
        else { parts.push(`${f}: Default::default()`); ctx.notes.add(`\`${name}.${f}\` not given; used Default::default()`); }
      }
    }
    return out(`${canon(name)} { ${parts.join(", ")} }`, canon(name));
  }

  // A free function: fitted to the port's signature if there is one.
  const rfn = ctx.rust && pick(snake(name), ctx.rust.fns.keys());
  const sw = ctx.decls.funcs.get(name)?.[0];
  if (rfn) {
    const r = ctx.rust!.fns.get(rfn)!;
    return out(`${rfn}(${fitRust(r, sw, e, ctx).join(", ")})`, sw?.ret ?? swiftTypeOfRust(r.ret ?? "?"));
  }
  if (ctx.rust) throw new Unsupported(`\`${name}\` has no counterpart in the port`);
  if (sw) return out(`${snake(name)}(${fitSwift(sw.params, e, ctx).join(", ")})`, sw.ret ?? "?");
  throw new Unsupported(`unknown function \`${name}\``);
}

/** Arguments for a Swift-declared function, in order, with Swift defaults filled in. */
function fitSwift(params: Param[], e: Extract<Expr, { k: "call" }>, ctx: Ctx): string[] {
  const used = new Set<number>();
  return params.map((p, i) => {
    let a = e.args.findIndex((x, j) => !used.has(j) && x.label === p.label && p.label !== undefined);
    if (a < 0 && p.label === undefined) a = e.args.findIndex((x, j) => !used.has(j) && x.label === undefined);
    const rt = rustType(p.type, true) ?? "?";
    if (a >= 0) { used.add(a); return coerce(tx(e.args[a].e, ctx, p.type), rt); }
    if (p.def) return coerce(tx(parseExpr(p.def), ctx, p.type), rt);
    throw new Unsupported(`missing argument \`${p.label ?? p.name}\` (#${i + 1})`);
  });
}

/** Arguments for the port's Rust function: matched by name, coerced to its types, gaps filled. */
function fitRust(r: RustFn, sw: Func | undefined, e: Extract<Expr, { k: "call" }>, ctx: Ctx): string[] {
  const used = new Set<number>();
  // The Swift parameter each Rust one stands for: by internal name or label, else by position.
  const byName = r.params.map((p) => sw?.params.find((x) => norm(x.name) === norm(p.name) || (x.label && norm(x.label) === norm(p.name))));
  const claimed = new Set(byName.filter(Boolean));
  return r.params.map((p, i) => {
    let sp = byName[i];
    if (!sp && sw?.params[i] && !claimed.has(sw.params[i]) && strip(swiftTypeOfRust(p.type)) === strip(canon(sw.params[i].type))) { sp = sw.params[i]; claimed.add(sp); }
    let a = -1;
    if (sp) {
      a = e.args.findIndex((x, j) => !used.has(j) && (sp.label === undefined ? x.label === undefined : x.label === sp.label));
    } else {
      a = e.args.findIndex((x, j) => !used.has(j) && x.label !== undefined && norm(x.label) === norm(p.name));
      if (a < 0 && !sw) a = e.args.findIndex((x, j) => !used.has(j) && x.label === undefined && j === i);
    }
    if (a >= 0) { used.add(a); return coerce(tx(e.args[a].e, ctx, sp?.type ?? swiftTypeOfRust(p.type)), p.type); }
    if (sp?.def) return coerce(tx(parseExpr(sp.def), ctx, sp.type), p.type);
    const d = defaultFor(p.type);
    if (d === undefined) throw new Unsupported(`no value for the port's parameter \`${p.name}: ${p.type}\``);
    ctx.notes.add(`\`${r.name}\`: the port's \`${p.name}\` isn't in Swift; filled with ${d}`);
    return d;
  });
}

// --- Statements ------------------------------------------------------------

const IDIOMS: [RegExp, (m: RegExpMatchArray, ctx: Ctx) => string][] = [
  // try! JSONSerialization.jsonObject(with: Data(s.utf8)) as! [String: Any]
  [/^(?:return )?try ! JSONSerialization \. jsonObject \( with : Data \( (\w+) \. utf8 \) \)(?: as ! \[ String : Any \])?$/,
    (m) => `serde_json::from_str::<serde_json::Value>(${snake(m[1])}).unwrap()`],
];

function stmt(ts: Token[], ctx: Ctx): string {
  const flat = ts.map((t) => t.text).join(" ");
  for (const [re, f] of IDIOMS) { const m = flat.match(re); if (m) return f(m, ctx); }
  const first = ts[0];
  if (first.kind === "keyword" && (first.text === "let" || first.text === "var")) {
    if (ts[1]?.kind !== "ident") throw new Unsupported("destructuring");
    let k = 2, declared: Ty | undefined;
    if (ts[k]?.text === ":") {
      const eq = ts.findIndex((x, i) => i > k && x.text === "=" && x.kind === "punct");
      declared = show(ts.slice(k + 1, eq < 0 ? ts.length : eq)).replace(/\s+/g, "");
      k = eq < 0 ? ts.length : eq;
    }
    if (ts[k]?.text !== "=") throw new Unsupported("declaration without a value");
    const v = tx(parseExpr(ts.slice(k + 1)), ctx, declared);
    const ty = declared ?? v.ty;
    ctx.locals.set(ts[1].text, ty);
    const rt = declared ? rustType(declared) : undefined;
    const code = rt ? coerce(v, rt) : v.code;
    return `let ${first.text === "var" ? "mut " : ""}${snake(ts[1].text)}${rt ? `: ${rt}` : ""} = ${code};`;
  }
  if (first.kind === "keyword" && first.text === "return") return tx(parseExpr(ts.slice(1)), ctx).code;
  if (first.kind === "ident" && first.text.startsWith("XCTAssert") && ts[1]?.text === "(") return xct(first.text, ts, ctx);
  if (first.kind === "directive" && (first.text === "#expect" || first.text === "#require")) {
    const e = parseExpr(ts.slice(2, matching(ts, 1)));
    if (e.k === "bin" && e.op === "==") return assertEq(tx(e.l, ctx), e.r, ctx);
    return `assert!(${tx(e, ctx).code});`;
  }
  if (first.kind === "keyword" && ["if", "guard", "for", "while", "switch", "do"].includes(first.text)) throw new Unsupported(`\`${first.text}\` statement`);
  // A bare expression (a call for its effect, or a helper's implicit return).
  return tx(parseExpr(ts), ctx).code;
}

function assertEq(l: Out, rE: Expr, ctx: Ctx, accuracy?: Expr): string {
  let r = tx(rE, ctx, strip(l.ty));
  let left = l;
  if (left.node.k === "num" && isFloat(strip(r.ty))) left = tx(left.node, ctx, "Double");
  if (accuracy) {
    const acc = tx(accuracy, ctx, "Double");
    return `assert!((${unopt(left)} - ${unopt(r)}).abs() <= ${acc.code}, "{} vs {}", ${unopt(left)}, ${unopt(r)});`;
  }
  // Optional vs a plain value: compare against Some(..).
  if (left.ty.endsWith("?") && !r.ty.endsWith("?") && r.node.k !== "nil") {
    const rc = r.node.k === "str" ? `Some(${r.code})` : `Some(${r.code})`;
    return `assert_eq!(${strip(left.ty) === "String" ? `${wrap(left.code)}.as_deref()` : left.code}, ${rc});`;
  }
  if (!left.ty.endsWith("?") && r.ty.endsWith("?") && left.node.k !== "nil") return `assert_eq!(Some(${left.code}), ${r.code});`;
  return `assert_eq!(${left.code}, ${r.code});`;
}

const unopt = (o: Out) => (o.ty.endsWith("?") ? `${wrap(o.code)}${/^\w+$/.test(o.code) ? ".clone()" : ""}.unwrap()` : wrap(o.code));

function xct(name: string, ts: Token[], ctx: Ctx): string {
  const call = parseExpr(ts) as Extract<Expr, { k: "call" }>;
  const args = call.args.filter((a) => a.label !== "message" && !(a.e.k === "str" && call.args.indexOf(a) >= (name.includes("Equal") || /Than/.test(name) ? 2 : 1)));
  const a0 = args[0]?.e, a1 = args[1]?.e;
  const acc = call.args.find((a) => a.label === "accuracy")?.e;
  switch (name) {
    case "XCTAssertEqual": return assertEq(tx(a0, ctx), a1, ctx, acc);
    case "XCTAssertNotEqual": { const l = tx(a0, ctx); const r = tx(a1, ctx, strip(l.ty)); return `assert_ne!(${l.code}, ${r.code});`; }
    case "XCTAssertNil": return `assert!(${wrap(tx(a0, ctx).code)}.is_none());`;
    case "XCTAssertNotNil": return `assert!(${wrap(tx(a0, ctx).code)}.is_some());`;
    case "XCTAssert": case "XCTAssertTrue": return `assert!(${tx(a0, ctx).code});`;
    case "XCTAssertFalse": return `assert!(!${wrap(tx(a0, ctx).code)});`;
    case "XCTAssertGreaterThan": case "XCTAssertGreaterThanOrEqual": case "XCTAssertLessThan": case "XCTAssertLessThanOrEqual": {
      const op = { XCTAssertGreaterThan: ">", XCTAssertGreaterThanOrEqual: ">=", XCTAssertLessThan: "<", XCTAssertLessThanOrEqual: "<=" }[name];
      let l = tx(a0, ctx); const r = tx(a1, ctx, strip(l.ty));
      if (l.node.k === "num" && isFloat(strip(r.ty))) l = tx(a0, ctx, "Double");
      return `assert!(${unopt(l)} ${op} ${unopt(r)});`;
    }
  }
  throw new Unsupported(`\`${name}\``);
}

// --- Emitting a module -----------------------------------------------------

const PRELUDE = `// Swift Foundation dates, as chrono.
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
`;

export interface Options { rust?: string; use?: string; sources?: string[] }

export interface Result { code: string; report: string; translated: number; ignored: number; reasons: Record<string, number> }

export function testsToRust(suites: Suite[], decls: Decls, opts: Options = {}): Result {
  const rust = opts.rust ? readRust(opts.rust) : undefined;
  const lines: string[] = [
    "// Generated by porting-kit from the Swift tests. Ignored tests say why they weren't translated.",
    "#![allow(unused_imports, unused_variables, unused_mut, unused_parens, clippy::all)]",
    opts.use ? `use ${opts.use};` : "",
    PRELUDE,
  ];
  const report: string[] = [];
  let translated = 0, ignored = 0;
  const reasons: Record<string, number> = {};
  const seen = new Set<string>();

  for (const s of suites) {
    const mod = snake(s.name);
    lines.push(`mod ${mod} {`, "    use super::*;", "");
    const helpers = new Map(s.helpers.map((h) => [h.name, h]));
    const props = new Map<string, Ty>();
    // Class-level constants become functions.
    for (const p of s.props) {
      const ctx: Ctx = { decls, rust, locals: new Map(), helpers, props, notes: new Set() };
      try {
        const v = tx(parseExpr(p.tokens), ctx);
        const rt = rustType(v.ty);
        if (!rt) throw new Unsupported(`type of \`${p.name}\``);
        props.set(p.name, v.ty);
        lines.push(`    fn ${snake(p.name)}() -> ${rt} { ${rt === "String" ? coerce(v, "String") : v.code} }`);
      } catch (err) {
        lines.push(`    // ${p.name}: not translated (${(err as Error).message})`);
      }
    }
    // Helpers.
    for (const h of s.helpers) {
      const ctx: Ctx = { decls, rust, locals: new Map(h.params.map((p) => [p.name, p.type])), helpers, props, notes: new Set() };
      try {
        const params = h.params.map((p) => { const rt = rustType(p.type, true); if (!rt) throw new Unsupported(`parameter type \`${p.type}\``); return `${snake(p.name)}: ${rt}`; });
        const ret = h.ret ? rustType(h.ret) : undefined;
        if (h.ret && !ret) throw new Unsupported(`return type \`${h.ret}\``);
        const body = statements(h.body ?? []).map((st) => stmt(st, ctx));
        lines.push(`    #[allow(dead_code)]`, `    fn ${snake(h.name)}(${params.join(", ")})${ret ? ` -> ${ret}` : ""} {`, ...body.map((b) => `        ${b}`), "    }");
      } catch (err) {
        helpers.delete(h.name);
        lines.push(`    // helper ${h.name}: not translated (${(err as Error).message})`);
      }
    }
    lines.push("");
    report.push(`## ${s.name} (${s.file})`, "");
    for (const t of s.tests) {
      let fn = snake(t.name.replace(/^test_?/, "")).replace(/^_+/, "");
      if (props.has(s.props.find((p) => snake(p.name) === fn)?.name ?? "") || s.helpers.some((h) => snake(h.name) === fn)) fn += "_case";
      while (seen.has(`${mod}::${fn}`)) fn += "_2";
      seen.add(`${mod}::${fn}`);
      const ctx: Ctx = { decls, rust, locals: new Map(), helpers, props, notes: new Set() };
      try {
        const body = statements(t.body).map((st) => stmt(st, ctx));
        lines.push("    #[test]", `    fn ${fn}() {`, ...body.map((b) => `        ${b}`), "    }");
        translated++;
        report.push(`- translated \`${fn}\`${ctx.notes.size ? ` (${[...ctx.notes].join("; ")})` : ""}`);
      } catch (err) {
        const why = err instanceof Unsupported ? err.message : `translator error: ${(err as Error).message}`;
        ignored++;
        reasons[why] = (reasons[why] ?? 0) + 1;
        lines.push("    #[test]", `    #[ignore = ${JSON.stringify(`porting-kit: ${why}`)}]`, `    fn ${fn}() {`, ...t.swift.split("\n").map((l) => `        // ${l}`), "    }");
        report.push(`- **by hand** \`${fn}\`: ${why}`);
      }
    }
    lines.push("}", "");
    report.push("");
  }
  const head = [`# Translated tests`, "", `${translated} of ${translated + ignored} tests translated automatically; ${ignored} left for hand-porting.`, "",
    "| Why a test was left for hand-porting | Tests |", "|---|---|",
    ...Object.entries(reasons).sort((a, b) => b[1] - a[1]).map(([r, n]) => `| ${r} | ${n} |`), ""];
  return { code: lines.filter((l, i) => !(l === "" && lines[i - 1] === "")).join("\n"), report: [...head, ...report].join("\n"), translated, ignored, reasons };
}

/** Swift declarations from the app's non-test sources, for signatures and types. */
export function readAppDecls(root: string): Decls {
  const d = emptyDecls();
  for (const p of walk(root, [".swift"])) {
    const src = read(p);
    if (/import (XCTest|Testing)/.test(src)) continue;
    try { readDecls(src, d); } catch { /* skip unreadable file */ }
  }
  return d;
}
