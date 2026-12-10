// Design: the literal design values in SwiftUI/AppKit code — colours, fonts,
// spacing, sizes, corner radii, animation timings — with where each is used
// and how often, plus named constants (`static let accent = Color(...)`).
// The port takes its numbers from here instead of eyeballing.

import { lex, splitArgs, matching, type Token } from "./swift/lexer.ts";
import { walk, read, rel } from "./files.ts";

export interface Use { file: string; line: number; name?: string }
export interface Value { key: string; kind: string; value: Record<string, number | string>; uses: Use[] }
export interface Design { root: string; values: Value[] }

/** Evaluates a numeric literal expression (1, 0.5, 94/255, -2, (1 - 0.3) * 2); undefined otherwise. */
export function evalNumber(ts: Token[]): number | undefined {
  let k = 0;
  const peek = () => ts[k];
  const expr = (): number | undefined => {
    let v = term();
    while (v !== undefined && peek() && (peek().text === "+" || peek().text === "-") && peek().kind === "punct") {
      const op = ts[k++].text; const r = term(); if (r === undefined) return undefined;
      v = op === "+" ? v + r : v - r;
    }
    return v;
  };
  const term = (): number | undefined => {
    let v = unary();
    while (v !== undefined && peek() && (peek().text === "*" || peek().text === "/") && peek().kind === "punct") {
      const op = ts[k++].text; const r = unary(); if (r === undefined) return undefined;
      v = op === "*" ? v * r : v / r;
    }
    return v;
  };
  const unary = (): number | undefined => {
    const t = ts[k];
    if (!t) return undefined;
    if (t.kind === "punct" && t.text === "-") { k++; const v = unary(); return v === undefined ? undefined : -v; }
    if (t.kind === "punct" && t.text === "(") { k++; const v = expr(); if (ts[k]?.text !== ")") return undefined; k++; return v; }
    if (t.kind === "number") { k++; const s = t.text.replace(/_/g, ""); return s.startsWith("0x") ? parseInt(s, 16) : Number(s); }
    // CGFloat(2), Double(1.5)
    if (t.kind === "ident" && ["CGFloat", "Double", "Float"].includes(t.text) && ts[k + 1]?.text === "(") {
      k += 2; const v = expr(); if (ts[k]?.text !== ")") return undefined; k++; return v;
    }
    return undefined;
  };
  const v = expr();
  return k === ts.length ? v : undefined;
}

const round = (n: number, d = 4) => Math.round(n * 10 ** d) / 10 ** d;
const hex2 = (n: number) => Math.round(Math.max(0, Math.min(1, n)) * 255).toString(16).padStart(2, "0");

export function extractDesign(root: string): Design {
  const map = new Map<string, Value>();
  const add = (kind: string, value: Record<string, number | string>, use: Use) => {
    const key = `${kind}:${JSON.stringify(value)}`;
    const v = map.get(key) ?? { key, kind, value, uses: [] };
    v.uses.push(use);
    map.set(key, v);
  };

  for (const path of walk(root, [".swift"])) {
    const src = read(path);
    if (!/import (SwiftUI|AppKit|Cocoa|UIKit)/.test(src)) continue;
    const file = rel(root, path);
    const ts = lex(src);
    for (let k = 0; k < ts.length; k++) {
      const t = ts[k];
      const next = ts[k + 1];
      const use = (): Use => ({ file, line: t.line, name: nameBefore(ts, k) });

      // Colours.
      if (t.kind === "ident" && ["Color", "NSColor", "UIColor", "CGColor"].includes(t.text) && next?.text === "(") {
        const args = splitArgs(ts, k + 1);
        const get = (...labels: string[]) => {
          const a = args.find((x) => x.label && labels.includes(x.label));
          return a ? evalNumber(a.tokens) : undefined;
        };
        const r = get("red", "calibratedRed", "srgbRed", "deviceRed"), g = get("green"), b = get("blue");
        const w = get("white", "calibratedWhite", "deviceWhite", "gray");
        const a = get("opacity", "alpha") ?? 1;
        const hexArg = args.find((x) => x.label === "hex");
        let rgb: [number, number, number] | undefined;
        if (r !== undefined && g !== undefined && b !== undefined) rgb = [r, g, b];
        else if (w !== undefined) rgb = [w, w, w];
        else if (hexArg) {
          const h = hexArg.tokens[0];
          const n = h?.kind === "number" ? parseInt(h.text.replace(/_/g, ""), 16) : h?.value ? parseInt(h.value.replace("#", ""), 16) : NaN;
          if (!Number.isNaN(n)) rgb = [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
        }
        if (rgb) {
          // 0–255 written as Color(red: 94, ...) without dividing.
          if (rgb.some((c) => c > 1)) rgb = rgb.map((c) => c / 255) as [number, number, number];
          add("color", { hex: "#" + rgb.map(hex2).join("") + (a < 1 ? hex2(a) : ""), opacity: round(a, 3) }, use());
        }
        continue;
      }

      // Modifiers: .font(.system(size:weight:design:)), .padding, .frame, .cornerRadius, .opacity, .spring.
      if (t.kind === "punct" && t.text === "." && next?.kind === "ident" && ts[k + 2]?.text === "(") {
        const name = next.text;
        const args = splitArgs(ts, k + 2);
        const num = (a?: { tokens: Token[] }) => (a ? evalNumber(a.tokens) : undefined);
        const labelled = (l: string) => args.find((x) => x.label === l);
        const enumArg = (l: string) => { const a = labelled(l); return a && a.tokens[0]?.text === "." ? a.tokens[1]?.text : undefined; };
        const at: Use = { file, line: next.line, name: nameBefore(ts, k) };
        if (name === "system") {
          const size = num(labelled("size"));
          if (size !== undefined) add("font", { size, weight: enumArg("weight") ?? "regular", design: enumArg("design") ?? "default" }, at);
        } else if (name === "custom" && args[0]?.tokens[0]?.kind === "string") {
          const size = num(labelled("size")) ?? num(labelled("fixedSize"));
          if (size !== undefined) add("font", { family: args[0].tokens[0].value ?? "?", size }, at);
        } else if (name === "padding") {
          const last = args.at(-1);
          const n = num(last);
          if (n !== undefined) {
            const edge = args.length > 1 && args[0].tokens[0]?.text === "." ? args[0].tokens[1]?.text ?? "all" : "all";
            add("padding", { edge, value: n }, at);
          }
        } else if (name === "frame") {
          for (const l of ["width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight", "idealWidth"]) {
            const n = num(labelled(l));
            if (n !== undefined) add("size", { [l]: n }, at);
          }
        } else if (name === "cornerRadius") {
          const n = num(args[0]);
          if (n !== undefined) add("radius", { value: n }, at);
        } else if (name === "opacity") {
          const n = num(args[0]);
          if (n !== undefined) add("opacity", { value: n }, at);
        } else if (["spring", "interactiveSpring", "interpolatingSpring", "bouncy", "smooth", "snappy"].includes(name)) {
          const value: Record<string, number | string> = { curve: name };
          for (const l of ["response", "dampingFraction", "duration", "bounce", "stiffness", "damping", "blendDuration"]) {
            const n = num(labelled(l)); if (n !== undefined) value[l] = n;
          }
          if (Object.keys(value).length > 1) add("animation", value, at);
        } else if (["easeIn", "easeOut", "easeInOut", "linear"].includes(name)) {
          const n = num(labelled("duration"));
          if (n !== undefined) add("animation", { curve: name, duration: n }, at);
        } else if (name === "shadow") {
          const value: Record<string, number | string> = {};
          for (const l of ["radius", "x", "y"]) { const n = num(labelled(l)); if (n !== undefined) value[l] = n; }
          if (Object.keys(value).length) add("shadow", value, at);
        }
      }

      // Labelled literals inside any call: spacing:, cornerRadius:, lineWidth:.
      if (t.kind === "ident" && next?.text === ":" && ["spacing", "cornerRadius", "lineWidth"].includes(t.text) && ts[k - 1] && ["(", ","].includes(ts[k - 1].text)) {
        // Value runs to the next top-level , or ).
        let j = k + 2, depth = 0;
        const run: Token[] = [];
        for (; j < ts.length; j++) {
          const x = ts[j];
          if (x.kind === "punct" && "([{".includes(x.text)) depth++;
          if (x.kind === "punct" && ")]}".includes(x.text)) { if (depth === 0) break; depth--; }
          if (depth === 0 && x.text === ",") break;
          run.push(x);
        }
        const n = evalNumber(run);
        if (n !== undefined) add(t.text === "spacing" ? "spacing" : t.text === "cornerRadius" ? "radius" : "lineWidth", { value: n }, { file, line: t.line, name: nameBefore(ts, k) });
      }
    }
  }
  const values = [...map.values()].sort((a, b) => a.kind.localeCompare(b.kind) || b.uses.length - a.uses.length);
  return { root, values };
}

/** `static let accent = Color(...)` → "accent": a design constant's name. */
function nameBefore(ts: Token[], k: number): string | undefined {
  // Walk back to the start of the statement: `let/var NAME (: Type)? =`.
  for (let j = k - 1; j >= 0 && j > k - 40; j--) {
    const t = ts[j];
    if (t.kind === "punct" && (t.text === "{" || t.text === "}" || t.text === ";")) return undefined;
    if (t.kind === "keyword" && (t.text === "let" || t.text === "var") && ts[j + 1]?.kind === "ident") {
      // Only if everything between is the declaration (name, type, '=').
      const eq = ts.findIndex((x, i) => i > j && i < k && x.text === "=" && x.kind === "punct");
      return eq > 0 && ts[j + 1].line === ts[k].line ? ts[j + 1].text : undefined;
    }
    if (t.line < ts[k].line - 1) return undefined;
  }
  return undefined;
}

export function designReport(d: Design): string {
  const out = [`# Design values: ${d.root.split(/[\\/]/).pop()}`, "",
    "Literal values found in the screen code, most used first. Named constants are the design system; the rest are one-offs worth naming.", ""];
  const kinds = [...new Set(d.values.map((v) => v.kind))];
  for (const kind of kinds) {
    const vs = d.values.filter((v) => v.kind === kind);
    out.push(`## ${kind} (${vs.length})`, "", "| Value | Uses | Named | First seen |", "|---|---|---|---|");
    for (const v of vs.slice(0, 40)) {
      const names = [...new Set(v.uses.map((u) => u.name).filter(Boolean))].join(", ");
      const shown = Object.entries(v.value).map(([k, x]) => `${k} ${x}`).join(", ");
      out.push(`| ${shown} | ${v.uses.length} | ${names} | \`${v.uses[0].file}:${v.uses[0].line}\` |`);
    }
    if (vs.length > 40) out.push(`| … ${vs.length - 40} more | | | |`);
    out.push("");
  }
  return out.join("\n");
}

/** CSS custom properties: named constants by their names, the most used one-offs by kind and rank. */
export function designCSS(d: Design): string {
  const lines = [":root {"];
  const used = new Set<string>();
  const kebab = (s: string) => s.replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase();
  for (const v of d.values) {
    const name = v.uses.map((u) => u.name).find(Boolean);
    let prop: string | undefined;
    if (name) prop = `--${kebab(name)}`;
    else if (v.uses.length >= 2) prop = `--${v.kind}-${d.values.filter((x) => x.kind === v.kind).indexOf(v) + 1}`;
    if (!prop || used.has(prop)) continue;
    used.add(prop);
    const css = v.kind === "color" ? String(v.value.hex)
      : v.kind === "font" ? `${v.value.weight ?? "regular"} ${v.value.size}px ${v.value.family ? `"${v.value.family}"` : v.value.design === "monospaced" ? "var(--mono)" : v.value.design === "serif" ? "var(--serif)" : "var(--sans)"}`
      : v.kind === "animation" ? Object.entries(v.value).map(([k, x]) => `${k}=${x}`).join(" ")
      : v.kind === "size" ? `${Object.values(v.value)[0]}px`
      : v.kind === "opacity" ? String(v.value.value)
      : v.value.value !== undefined ? `${v.value.value}px` : JSON.stringify(v.value);
    const comment = `${v.uses.length} use${v.uses.length === 1 ? "" : "s"}, ${v.uses[0].file}:${v.uses[0].line}`;
    lines.push(v.kind === "animation" ? `  /* ${prop}: ${css} (${comment}) */` : `  ${prop}: ${css}; /* ${comment} */`);
  }
  lines.push("}");
  return lines.join("\n") + "\n";
}
