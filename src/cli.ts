#!/usr/bin/env node
// binaria (Pax Binaria): ports apps between platforms, in either direction.
//   binaria scan   <app dir> [--target windows|linux|ios|all] [--out dir]
//   binaria design <app dir> [--out dir]
//   binaria tests  <app dir> --to rust [--rust port.rs] [--use crate::path::*] [--out dir]
//   binaria checks <app dir> --target windows [--rust port.rs] [--port dir] [--out dir]

import { mkdirSync, writeFileSync, existsSync, readFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { scan, scanReport, loadKnowledge } from "./scan.ts";
import { extractDesign, designReport, designCSS } from "./design.ts";
import { extractTests, testsToRust, readAppDecls } from "./tests.ts";
import { buildChecks, checksReport } from "./checks.ts";

const here = dirname(fileURLToPath(import.meta.url));
const [cmd, dir, ...rest] = process.argv.slice(2);
const flag = (name: string, fallback?: string) => {
  const k = rest.indexOf(`--${name}`);
  return k >= 0 ? rest[k + 1] : fallback;
};

if (!cmd || !dir) {
  console.log("usage: binaria scan|design|tests|checks <app dir> [--target windows|linux|ios|all] [--to rust] [--rust port.rs] [--port dir] [--out dir]");
  process.exit(1);
}
const root = resolve(dir);
const outDir = resolve(flag("out", "out")!);
mkdirSync(outDir, { recursive: true });
const save = (name: string, text: string) => { writeFileSync(join(outDir, name), text); console.log(`wrote ${join(outDir, name)}`); };

if (cmd === "scan") {
  const r = scan(root, loadKnowledge(join(here, "..", "knowledge", "platforms.json")));
  save("scan.md", scanReport(r, (flag("target", "all") as "windows" | "linux" | "ios" | "all")));
  save("scan.json", JSON.stringify(r, null, 2));
} else if (cmd === "design") {
  const d = extractDesign(root);
  save("design.md", designReport(d));
  save("design.json", JSON.stringify(d, null, 2));
  save("design.css", designCSS(d));
} else if (cmd === "tests") {
  if (flag("to") !== "rust") { console.error("only --to rust so far"); process.exit(1); }
  const rustFile = flag("rust");
  const suites = extractTests(root);
  const r = testsToRust(suites, readAppDecls(root), { rust: rustFile ? readFileSync(rustFile, "utf8") : undefined, use: flag("use") });
  const { code, report } = r;
  console.log(`${r.translated} translated, ${r.ignored} left for hand-porting`);
  save("tests.rs", code);
  save("tests.md", report);
  save("tests.json", JSON.stringify(suites, null, 2));
} else if (cmd === "checks") {
  const target = flag("target", "windows")!;
  const rustFile = flag("rust");
  const s = scan(root, loadKnowledge(join(here, "..", "knowledge", "platforms.json")));
  const d = extractDesign(root);
  const t = testsToRust(extractTests(root), readAppDecls(root), { rust: rustFile ? readFileSync(rustFile, "utf8") : undefined });
  const c = buildChecks(root, target, s, d, t, resolve(flag("port", join(root, "port"))!));
  save(`checks-${target}.md`, checksReport(target, c));
  save(`checks-${target}.json`, JSON.stringify(c.checks, null, 2));
} else {
  console.error(`unknown command ${cmd}`);
  process.exit(1);
}
