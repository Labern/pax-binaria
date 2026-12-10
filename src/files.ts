import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const SKIP = new Set([".git", ".build", "build", "node_modules", "target", "DerivedData", "Pods", ".swiftpm", "dist", "windows"]);

/** Every file under `root` with one of `exts`, skipping build output and ports. */
export function walk(root: string, exts: string[]): string[] {
  const out: string[] = [];
  const visit = (dir: string) => {
    for (const name of readdirSync(dir)) {
      if (SKIP.has(name) || name.startsWith(".")) continue;
      const p = join(dir, name);
      const st = statSync(p);
      if (st.isDirectory()) visit(p);
      else if (exts.some((e) => name.endsWith(e))) out.push(p);
    }
  };
  visit(root);
  return out.sort();
}

export const read = (p: string) => readFileSync(p, "utf8");
export const rel = (root: string, p: string) => relative(root, p).replace(/\\/g, "/");
