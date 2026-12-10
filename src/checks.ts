// Checks: one list of everything a port must prove, in four parts.
//   Logic     — the source's own tests, translated (they run in the port's CI).
//   Screens   — every view, with the numbers it uses, to compare side by side at real size.
//   Platform  — every platform feature the source uses, with the target's answer, checked on the real machine.
//   Bugs      — every bug found on any platform, re-checked on every platform.
// Differences the port makes on purpose (a tray instead of a menu bar) are
// recorded once in port/differences.json, so they're expected, not re-reported.
// Results go in port/results.json and carry over between runs.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { lex } from "./swift/lexer.ts";
import { walk, read, rel } from "./files.ts";
import type { ScanResult } from "./scan.ts";
import type { Design } from "./design.ts";
import type { Result as TestsResult } from "./tests.ts";

export interface Bug { id: string; title: string; found: string; platforms: string[]; status: "open" | "fixed" | "wontfix"; check: string; notes?: string }
export interface Difference { id: string; source: string; target: string; platform: string; why: string }
export interface Check { id: string; part: "logic" | "screens" | "platform" | "bugs"; what: string; how: string; where?: string; expected?: string }
export type Results = Record<string, { platform: string; status: "pass" | "fail" | "skip"; date: string; note?: string }[]>;

const load = <T>(p: string, fallback: T): T => (existsSync(p) ? JSON.parse(readFileSync(p, "utf8")) as T : fallback);

/** SwiftUI views: `struct X: View`, with their file and line. */
export function screens(root: string): { name: string; file: string; line: number }[] {
  const out: { name: string; file: string; line: number }[] = [];
  for (const p of walk(root, [".swift"])) {
    const src = read(p);
    if (!/import SwiftUI/.test(src)) continue;
    const ts = lex(src);
    for (let k = 0; k < ts.length - 3; k++) {
      if (ts[k].text === "struct" && ts[k + 1].kind === "ident" && ts[k + 2].text === ":") {
        for (let j = k + 3; j < ts.length && ts[j].text !== "{"; j++) {
          if (ts[j].text === "View") { out.push({ name: ts[k + 1].text, file: rel(root, p), line: ts[k].line }); break; }
        }
      }
    }
  }
  return out;
}

export function buildChecks(root: string, target: string, s: ScanResult, d: Design, t: TestsResult | undefined, portDir: string) {
  const bugs = load<Bug[]>(join(portDir, "bugs.json"), []);
  const diffs = load<Difference[]>(join(portDir, "differences.json"), []);
  const results = load<Results>(join(portDir, "results.json"), {});
  const checks: Check[] = [];

  if (t) {
    checks.push({ id: "logic:translated", part: "logic", what: `${t.translated} translated tests pass`, how: "Run the port's unit tests (cargo test)." });
    if (t.ignored) checks.push({ id: "logic:by-hand", part: "logic", what: `${t.ignored} tests ported by hand`, how: "Each ignored test in tests.rs is rewritten by hand and un-ignored; see tests.md for why each was left." });
  }

  const byFile = new Map<string, number>();
  for (const v of d.values) for (const u of v.uses) byFile.set(u.file, (byFile.get(u.file) ?? 0) + 1);
  for (const sc of screens(root)) {
    const diff = diffs.find((x) => x.source === sc.name && (x.platform === target || x.platform === "all"));
    checks.push({
      id: `screen:${sc.name}`, part: "screens", what: sc.name, where: `${sc.file}:${sc.line}`,
      how: `Open it on both platforms at real size, side by side: layout, spacing, fonts, colours, wording, states.${byFile.get(sc.file) ? ` ${byFile.get(sc.file)} design values in this file (design.md).` : ""}`,
      expected: diff ? `${diff.target} (${diff.why})` : undefined,
    });
  }

  for (const { feature: f, hits } of s.features) {
    if (f.id === "swiftui" || f.id === "appkit") continue; // umbrellas: covered by the screens and the specific features
    const answer = (f as unknown as Record<string, string>)[target] ?? f.windows;
    const diff = diffs.find((x) => x.source === f.id && (x.platform === target || x.platform === "all"));
    checks.push({
      id: `platform:${f.id}`, part: "platform", what: f.name, where: `${hits.length} places, e.g. ${hits[0]?.file}:${hits[0]?.line}`,
      how: `On the real ${target} machine: ${answer}`, expected: diff ? `${diff.target} (${diff.why})` : undefined,
    });
  }

  for (const b of bugs) {
    if (b.status === "wontfix") continue;
    checks.push({ id: `bug:${b.id}`, part: "bugs", what: `${b.title} (${b.status}, found on ${b.found})`, how: b.check });
  }

  return { checks, results, bugs, diffs };
}

export function checksReport(target: string, c: ReturnType<typeof buildChecks>): string {
  const parts: [Check["part"], string][] = [["logic", "Logic"], ["screens", "Screens"], ["platform", "Platform"], ["bugs", "Bugs"]];
  const status = (id: string) => {
    const r = c.results[id]?.filter((x) => x.platform === target).at(-1);
    return r ? `${r.status === "pass" ? "✅" : r.status === "fail" ? "❌" : "–"} ${r.date}${r.note ? ` ${r.note}` : ""}` : "not yet";
  };
  const done = c.checks.filter((x) => c.results[x.id]?.some((r) => r.platform === target && r.status === "pass")).length;
  const out = [`# Port checks: ${target}`, "", `${done} of ${c.checks.length} checks passed on ${target}.`, "",
    "Record results in `port/results.json`, bugs in `port/bugs.json`, and differences made on purpose in `port/differences.json`.", ""];
  for (const [part, title] of parts) {
    const xs = c.checks.filter((x) => x.part === part);
    if (!xs.length) continue;
    out.push(`## ${title} (${xs.length})`, "", "| Check | How | Expected difference | Result |", "|---|---|---|---|");
    for (const x of xs) out.push(`| **${x.what}**${x.where ? `<br>\`${x.where}\`` : ""} | ${x.how} | ${x.expected ?? ""} | ${status(x.id)} |`);
    out.push("");
  }
  return out.join("\n");
}
