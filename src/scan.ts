// Scan: what in this app is tied to its platform, where, and what each part
// becomes on Windows, Linux and iOS. Also how much of the code is plain
// logic (Foundation only), which ports by translation rather than redesign.

import { readFileSync } from "node:fs";
import { lex, type Token } from "./swift/lexer.ts";
import { walk, read, rel } from "./files.ts";

export interface Feature {
  id: string; name: string; category: string;
  detect: { imports?: string[]; symbols?: string[] };
  windows: string; linux: string; ios: string;
  effort: "low" | "medium" | "high"; source: "learned" | "known"; note?: string;
  /** Ready-made code for this feature, per platform: crate::path items. */
  modules?: Partial<Record<"windows" | "linux" | "ios", string[]>>;
}

export interface Hit { file: string; line: number; text: string }

export interface ScanResult {
  root: string;
  files: { file: string; lines: number; imports: string[]; kind: "logic" | "ui" | "platform" | "test" }[];
  features: { feature: Feature; hits: Hit[] }[];
  unmatchedImports: Record<string, string[]>;
}

const LOGIC_IMPORTS = new Set(["Foundation", "XCTest", "Testing", "os", "CryptoKit", "RegexBuilder"]);
const UI_IMPORTS = new Set(["SwiftUI", "AppKit", "Cocoa", "UIKit"]);

export function loadKnowledge(path: string): Feature[] {
  return JSON.parse(readFileSync(path, "utf8")).features;
}

export function scan(root: string, knowledge: Feature[]): ScanResult {
  const files = walk(root, [".swift"]);
  const result: ScanResult = { root, files: [], features: [], unmatchedImports: {} };
  const hits = new Map<string, Hit[]>();
  const knownImports = new Set(knowledge.flatMap((f) => f.detect.imports ?? []));

  for (const path of files) {
    const src = read(path);
    const file = rel(root, path);
    const lines = src.split("\n");
    const tokens = lex(src);
    const imports = importsOf(tokens);
    const isTest = imports.includes("XCTest") || imports.includes("Testing");
    const kind = isTest ? "test"
      : imports.some((i) => UI_IMPORTS.has(i)) ? "ui"
      : imports.every((i) => LOGIC_IMPORTS.has(i)) ? "logic" : "platform";
    result.files.push({ file, lines: lines.length, imports, kind });
    if (isTest) continue;

    const idents = new Map<string, number[]>();
    for (const t of tokens) {
      if (t.kind === "ident" || t.kind === "attr") {
        const list = idents.get(t.text) ?? [];
        list.push(t.line);
        idents.set(t.text, list);
      }
    }
    for (const f of knowledge) {
      const found: Hit[] = [];
      for (const imp of f.detect.imports ?? []) {
        if (imports.includes(imp)) found.push({ file, line: lineOfImport(tokens, imp), text: `import ${imp}` });
      }
      for (const sym of f.detect.symbols ?? []) {
        if (/^@?[A-Za-z_]\w*$/.test(sym)) {
          for (const ln of idents.get(sym) ?? []) found.push({ file, line: ln, text: lines[ln - 1].trim() });
        } else {
          // Patterns with punctuation: match the line text, outside comments.
          lines.forEach((l, k) => { if (l.includes(sym) && !l.trimStart().startsWith("//")) found.push({ file, line: k + 1, text: l.trim() }); });
        }
      }
      if (found.length) {
        const all = hits.get(f.id) ?? [];
        const seen = new Set(all.map((h) => `${h.file}:${h.line}`));
        for (const h of found) if (!seen.has(`${h.file}:${h.line}`)) { all.push(h); seen.add(`${h.file}:${h.line}`); }
        hits.set(f.id, all);
      }
    }
    for (const imp of imports) {
      if (!LOGIC_IMPORTS.has(imp) && !UI_IMPORTS.has(imp) && !knownImports.has(imp)) {
        (result.unmatchedImports[imp] ??= []).push(file);
      }
    }
  }
  for (const f of knowledge) {
    const h = hits.get(f.id);
    if (h) result.features.push({ feature: f, hits: h.sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line) });
  }
  const rank = { high: 0, medium: 1, low: 2 };
  result.features.sort((a, b) => rank[a.feature.effort] - rank[b.feature.effort] || b.hits.length - a.hits.length);
  return result;
}

function importsOf(tokens: Token[]): string[] {
  const out: string[] = [];
  tokens.forEach((t, k) => {
    if (t.kind === "keyword" && t.text === "import") {
      // import struct Foo.Bar / @testable import X
      let j = k + 1;
      if (tokens[j]?.kind === "keyword") j++;
      if (tokens[j]) out.push(tokens[j].text);
    }
  });
  return [...new Set(out)];
}

function lineOfImport(tokens: Token[], name: string): number {
  const k = tokens.findIndex((t, i) => t.text === name && tokens[i - 1]?.text === "import");
  return k >= 0 ? tokens[k].line : 1;
}

export function scanReport(r: ScanResult, target: "windows" | "linux" | "ios" | "all"): string {
  const by = (k: string) => r.files.filter((f) => f.kind === k);
  const sum = (fs: { lines: number }[]) => fs.reduce((a, f) => a + f.lines, 0);
  const total = sum(r.files.filter((f) => f.kind !== "test"));
  const pct = (n: number) => (total ? Math.round((n / total) * 100) : 0);
  const out: string[] = [];
  out.push(`# Porting scan: ${r.root.split(/[\\/]/).pop()}`, "");
  out.push(`${r.files.length} Swift files, ${total} lines of app code, ${sum(by("test"))} lines of tests.`, "");
  out.push("| Kind of code | Files | Lines | Share | How it ports |", "|---|---|---|---|---|");
  out.push(`| Plain logic (Foundation only) | ${by("logic").length} | ${sum(by("logic"))} | ${pct(sum(by("logic")))}% | Translate function by function, with its tests |`);
  out.push(`| Screens (SwiftUI/AppKit/UIKit) | ${by("ui").length} | ${sum(by("ui"))} | ${pct(sum(by("ui")))}% | Rebuild from its numbers; compare at real size |`);
  out.push(`| Other platform code | ${by("platform").length} | ${sum(by("platform"))} | ${pct(sum(by("platform")))}% | Each feature below needs a target answer |`);
  out.push(`| Tests | ${by("test").length} | ${sum(by("test"))} | | Translate case for case: they prove the port |`, "");

  out.push("## Platform features found", "");
  if (!r.features.length) out.push("None from the knowledge base.", "");
  for (const { feature: f, hits } of r.features) {
    const files = [...new Set(hits.map((h) => h.file))];
    out.push(`### ${f.name} (${f.effort} effort, ${f.source})`, "");
    out.push(`${hits.length} place${hits.length === 1 ? "" : "s"} in ${files.length} file${files.length === 1 ? "" : "s"}: ${files.slice(0, 6).join(", ")}${files.length > 6 ? ", …" : ""}`, "");
    const targets = target === "all" ? (["windows", "linux", "ios"] as const) : [target];
    for (const t of targets) {
      out.push(`- **${t[0].toUpperCase() + t.slice(1)}:** ${f[t]}`);
      const mods = f.modules?.[t];
      if (mods?.length) out.push(`  - **Ready-made:** ${mods.map((m) => "`" + m + "`").join(", ")}`);
    }
    if (f.note) out.push(`- **Precedent:** ${f.note}`);
    out.push("", "<details><summary>Where</summary>", "", ...hits.slice(0, 12).map((h) => `- \`${h.file}:${h.line}\` ${h.text.slice(0, 110).replace(/\|/g, "\\|")}`), hits.length > 12 ? `- … ${hits.length - 12} more` : "", "</details>", "");
  }
  const unknown = Object.entries(r.unmatchedImports);
  if (unknown.length) {
    out.push("## Frameworks the knowledge base doesn't cover yet", "", "Each needs a target answer; add one to `knowledge/platforms.json` once decided.", "");
    for (const [imp, fs] of unknown) out.push(`- \`${imp}\`: ${[...new Set(fs)].slice(0, 5).join(", ")}`);
    out.push("");
  }
  return out.join("\n");
}
