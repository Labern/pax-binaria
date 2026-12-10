// Swift expressions as a small tree, for translation to other languages.
// Anything outside the supported subset throws Unsupported with a reason,
// so a translator can set that piece aside instead of emitting nonsense.

import { matching, splitArgs, type Token } from "./lexer.ts";

export class Unsupported extends Error {}

export type Expr =
  | { k: "num"; text: string }
  | { k: "str"; value: string; multi: boolean }
  | { k: "bool"; v: boolean }
  | { k: "nil" }
  | { k: "id"; name: string }
  | { k: "implicit"; name: string }
  | { k: "member"; obj: Expr; name: string; opt: boolean }
  | { k: "call"; callee: Expr; args: { label?: string; e: Expr }[] }
  | { k: "unwrap"; e: Expr }
  | { k: "un"; op: string; e: Expr }
  | { k: "bin"; op: string; l: Expr; r: Expr }
  | { k: "array"; items: Expr[] }
  | { k: "try"; e: Expr; mode: "" | "?" | "!" }
  | { k: "index"; obj: Expr; index: Expr };

const BIN: [string[], number][] = [
  [["??"], 1], [["||"], 2], [["&&"], 3], [["==", "!=", "<", ">", "<=", ">=", "===", "!=="], 4],
  [["..<", "..."], 5], [["+", "-"], 6], [["*", "/", "%"], 7],
];
const prec = (op: string) => BIN.find(([ops]) => ops.includes(op))?.[1];

export function parseExpr(ts: Token[]): Expr {
  let k = 0;
  const peek = (o = 0) => ts[k + o];
  const fail = (why: string): never => { throw new Unsupported(why); };

  const binary = (min: number): Expr => {
    let l = unary();
    for (;;) {
      const t = peek();
      if (!t || t.kind !== "punct") break;
      const p = prec(t.text);
      if (p === undefined || p < min) break;
      k++;
      // ?? is right-associative; the rest left.
      const r = binary(t.text === "??" ? p : p + 1);
      l = { k: "bin", op: t.text, l, r };
    }
    if (peek()?.kind === "keyword" && ["as", "is"].includes(peek().text)) fail(`type cast \`${peek().text}\``);
    return l;
  };

  const unary = (): Expr => {
    const t = peek();
    if (!t) fail("empty expression");
    if (t.kind === "keyword" && t.text === "try") {
      k++;
      let mode: "" | "?" | "!" = "";
      if (peek()?.text === "?" || peek()?.text === "!") mode = ts[k++].text as "?" | "!";
      return { k: "try", e: unary(), mode };
    }
    if (t.kind === "keyword" && t.text === "await") fail("async code");
    if (t.kind === "punct" && (t.text === "-" || t.text === "!")) { k++; return { k: "un", op: t.text, e: unary() }; }
    return postfix(primary());
  };

  const primary = (): Expr => {
    const t = ts[k++];
    if (t.kind === "number") return { k: "num", text: t.text };
    if (t.kind === "string") {
      if (t.value === undefined) fail("string interpolation");
      return { k: "str", value: t.value!, multi: !!t.multiline };
    }
    if (t.kind === "keyword" && (t.text === "true" || t.text === "false")) return { k: "bool", v: t.text === "true" };
    if (t.kind === "keyword" && t.text === "nil") return { k: "nil" };
    if (t.kind === "keyword" && (t.text === "self" || t.text === "Self")) return { k: "id", name: t.text };
    if (t.kind === "ident") return { k: "id", name: t.text };
    if (t.kind === "punct" && t.text === "." && peek()?.kind === "ident") return { k: "implicit", name: ts[k++].text };
    if (t.kind === "punct" && t.text === "(") {
      const close = matching(ts, k - 1);
      const inner = parseExpr(ts.slice(k, close));
      k = close + 1;
      return inner;
    }
    if (t.kind === "punct" && t.text === "[") {
      const open = k - 1;
      const close = matching(ts, open);
      const parts = splitArgs(ts, open);
      if (parts.some((p) => p.label !== undefined) || ts.slice(open, close).some((x) => x.text === ":" && x.kind === "punct")) fail("dictionary literal");
      k = close + 1;
      return { k: "array", items: parts.map((p) => parseExpr(p.tokens)) };
    }
    if (t.kind === "punct" && t.text === "{") fail("closure");
    if (t.kind === "directive") fail(`${t.text}`);
    return fail(`\`${t.text}\``);
  };

  const postfix = (e: Expr): Expr => {
    for (;;) {
      const t = peek();
      if (!t) return e;
      if (t.kind === "punct" && t.text === "(" && t.line === ts[k - 1].line) {
        const args = splitArgs(ts, k).map((a) => ({ label: a.label, e: parseExpr(a.tokens) }));
        k = matching(ts, k) + 1;
        if (peek()?.text === "{" && peek()?.kind === "punct") fail("trailing closure");
        e = { k: "call", callee: e, args };
      } else if (t.kind === "punct" && (t.text === "." || t.text === "?.")) {
        const name = ts[k + 1];
        if (!name || (name.kind !== "ident" && name.kind !== "keyword" && name.kind !== "number")) fail("member access");
        k += 2;
        e = { k: "member", obj: e, name: name.text, opt: t.text === "?." };
      } else if (t.kind === "punct" && t.text === "!" && ts[k - 1].line === t.line && !prec("!")) {
        k++;
        e = { k: "unwrap", e };
      } else if (t.kind === "punct" && t.text === "[" && t.line === ts[k - 1].line) {
        const close = matching(ts, k);
        const index = parseExpr(ts.slice(k + 1, close));
        k = close + 1;
        e = { k: "index", obj: e, index };
      } else if (t.kind === "punct" && t.text === "?" && ts[k + 1]?.text === ".") {
        k++; // x?.y written as `?` `.`
        const name = ts[k + 1];
        k += 2;
        e = { k: "member", obj: e, name: name.text, opt: true };
      } else if (t.kind === "punct" && t.text === "{" && t.line === ts[k - 1].line) {
        fail("trailing closure");
      } else {
        return e;
      }
    }
  };

  const e = binary(0);
  if (k < ts.length) fail(`unexpected \`${ts[k].text}\``);
  return e;
}
