// Declarations read from Swift source: functions (with labels, types and
// default values), and struct/class stored and computed properties.

import { lex, matching, splitArgs, show, type Token } from "./lexer.ts";

export interface Param { label?: string; name: string; type: string; def?: Token[] }
export interface Func { name: string; params: Param[]; ret?: string; body?: Token[]; owner?: string }
export interface Struct { name: string; props: Record<string, string>; computed: Set<string> }
export interface Decls { funcs: Map<string, Func[]>; structs: Map<string, Struct>; enums: Map<string, string[]> }

export function emptyDecls(): Decls {
  return { funcs: new Map(), structs: new Map(), enums: new Map() };
}

/** Reads a type starting at k; returns its text (`[String: Any]`, `Date?`, `(Date, Double)`) and the index after it. */
export function readType(ts: Token[], k: number): { type: string; end: number } {
  let s = "";
  let depth = 0;
  let j = k;
  for (; j < ts.length; j++) {
    const t = ts[j];
    if (t.kind === "punct" && "([<".includes(t.text)) depth++;
    if (t.kind === "punct" && ")]>".includes(t.text)) { if (depth === 0) break; depth--; }
    if (depth === 0 && t.kind === "punct" && [",", "=", "{", ")"].includes(t.text)) break;
    if (depth === 0 && t.kind === "keyword" && ["where", "throws", "async", "rethrows"].includes(t.text)) break;
    if (depth === 0 && t.kind === "punct" && t.text === "->" ) break;
    s += t.text + (t.text === ":" || t.text === "," ? " " : "");
    // A type ends at the end of its line unless brackets are open.
    if (depth === 0 && ts[j + 1] && ts[j + 1].line !== t.line && !["?", "!", "."].includes(ts[j + 1].text)) { j++; break; }
  }
  return { type: s.trim(), end: j };
}

export function readDecls(src: string, into: Decls = emptyDecls()): Decls {
  const ts = lex(src);
  const owners: { name: string; close: number }[] = [];
  for (let k = 0; k < ts.length; k++) {
    while (owners.length && k > owners[owners.length - 1].close) owners.pop();
    const t = ts[k];
    const owner = owners[owners.length - 1]?.name;

    if (t.kind === "keyword" && ["struct", "class", "enum", "extension", "actor"].includes(t.text) && ts[k + 1]?.kind === "ident") {
      const name = ts[k + 1].text;
      const open = ts.findIndex((x, i) => i > k && x.text === "{" && x.kind === "punct");
      if (open < 0) continue;
      const close = matching(ts, open);
      if (t.text === "enum") {
        const cases: string[] = [];
        for (let j = open; j < close; j++) {
          if (ts[j].text === "case" && ts[j].kind === "keyword") {
            for (let m = j + 1; m < close && ts[m].line === ts[j].line; m++) if (ts[m].kind === "ident" && ts[m - 1].text !== ":" && ts[m - 1].text !== ".") cases.push(ts[m].text);
          }
        }
        into.enums.set(name, cases);
      }
      if (t.text !== "extension" && t.text !== "enum") into.structs.set(name, into.structs.get(name) ?? { name, props: {}, computed: new Set() });
      owners.push({ name, close });
      continue;
    }

    // Properties: let/var name: Type (= …) or { computed }.
    if (owner && t.kind === "keyword" && (t.text === "let" || t.text === "var") && ts[k + 1]?.kind === "ident" && ts[k + 2]?.text === ":") {
      const st = into.structs.get(owner);
      // Only at the type's own level, not inside a method.
      const depthOk = ts.slice(0, k).filter((x) => x.text === "{" && x.kind === "punct").length - ts.slice(0, k).filter((x) => x.text === "}" && x.kind === "punct").length === owners.length;
      if (st && depthOk) {
        const { type, end } = readType(ts, k + 3);
        st.props[ts[k + 1].text] = type;
        if (ts[end]?.text === "{") st.computed.add(ts[k + 1].text);
      }
      continue;
    }

    if (t.kind === "keyword" && (t.text === "func" || t.text === "init") ) {
      const isInit = t.text === "init";
      const name = isInit ? "init" : ts[k + 1]?.text;
      const open = ts.findIndex((x, i) => i > k && x.text === "(" && x.kind === "punct");
      if (!name || open < 0) continue;
      const close = matching(ts, open);
      const params: Param[] = [];
      for (const a of splitArgs(ts, open)) {
        // label name: Type = default   |   name: Type   |   _ name: Type
        const at = a.tokens;
        let label: string | undefined, pname: string, rest: Token[];
        if (a.label !== undefined) { label = a.label; pname = a.label; rest = at; }
        else if (at[0] && at[1] && at[2]?.text === ":") { label = at[0].text === "_" ? undefined : at[0].text; pname = at[1].text; rest = at.slice(3); }
        else continue;
        const eq = rest.findIndex((x) => x.text === "=" && x.kind === "punct");
        const typeToks = eq >= 0 ? rest.slice(0, eq) : rest;
        params.push({ label, name: pname, type: show(typeToks).replace(/\s+/g, ""), def: eq >= 0 ? rest.slice(eq + 1) : undefined });
      }
      let ret: string | undefined;
      let j = close + 1;
      while (ts[j] && ts[j].kind === "keyword" && ["throws", "async", "rethrows"].includes(ts[j].text)) j++;
      if (ts[j]?.text === "->") ret = readType(ts, j + 1).type.replace(/\s+/g, "");
      const bodyOpen = ts.findIndex((x, i) => i > close && x.text === "{" && x.kind === "punct");
      const body = bodyOpen >= 0 && ts[bodyOpen].line - ts[close].line <= 2 ? ts.slice(bodyOpen + 1, matching(ts, bodyOpen)) : undefined;
      const f: Func = { name: isInit ? (owner ?? "init") : name, params, ret, body, owner };
      const key = isInit ? `${owner}.init` : owner && !isFreeOwner(owner) ? `${owner}.${name}` : name;
      into.funcs.set(key, [...(into.funcs.get(key) ?? []), f]);
    }
  }
  return into;
}

// Test classes hold helpers we treat as free functions.
const isFreeOwner = (owner: string) => /Tests?$/.test(owner);
