// Signatures read from an existing Rust port: free functions, struct fields,
// and methods, so translated calls fit the port as it actually is.

export interface RustFn { name: string; params: { name: string; type: string }[]; ret?: string; method?: string }
export interface RustSigs { fns: Map<string, RustFn>; structs: Map<string, Record<string, string>>; methods: Map<string, Set<string>>; enums: Map<string, string[]> }

export function readRust(src: string): RustSigs {
  const sigs: RustSigs = { fns: new Map(), structs: new Map(), methods: new Map(), enums: new Map() };
  // Drop test modules: we want the API, not its tests.
  const api = src.replace(/#\[cfg\(test\)\][\s\S]*$/m, "");

  for (const m of api.matchAll(/pub struct (\w+)\s*\{([^}]*)\}/g)) {
    const fields: Record<string, string> = {};
    for (const f of m[2].matchAll(/pub (\w+):\s*([^,\n]+)/g)) fields[f[1]] = f[2].trim();
    sigs.structs.set(m[1], fields);
  }
  for (const m of api.matchAll(/pub enum (\w+)\s*\{([^}]*)\}/g)) {
    sigs.enums.set(m[1], [...m[2].matchAll(/^\s*(\w+)/gm)].map((x) => x[1]));
  }
  // impl blocks: methods taking &self.
  for (const m of api.matchAll(/impl (\w+)\s*\{/g)) {
    let depth = 0, i = m.index! + m[0].length - 1;
    const start = i;
    for (; i < api.length; i++) { if (api[i] === "{") depth++; else if (api[i] === "}") { depth--; if (depth === 0) break; } }
    const body = api.slice(start, i);
    const set = sigs.methods.get(m[1]) ?? new Set();
    for (const f of body.matchAll(/pub fn (\w+)\s*\(\s*&self/g)) set.add(f[1]);
    sigs.methods.set(m[1], set);
  }
  for (const m of api.matchAll(/^pub fn (\w+)\s*(?:<[^>]*>)?\s*\(([^)]*)\)\s*(?:->\s*([^{]+))?\{/gm)) {
    const params = splitTop(m[2]).map((p) => p.trim()).filter(Boolean).map((p) => {
      const c = p.indexOf(":");
      return { name: p.slice(0, c).trim().replace(/^mut\s+/, ""), type: p.slice(c + 1).trim() };
    });
    sigs.fns.set(m[1], { name: m[1], params, ret: m[3]?.trim() });
  }
  return sigs;
}

function splitTop(s: string): string[] {
  const out: string[] = [];
  let depth = 0, cur = "";
  for (const c of s) {
    if ("<([".includes(c)) depth++;
    if (">)]".includes(c)) depth--;
    if (c === "," && depth === 0) { out.push(cur); cur = ""; } else cur += c;
  }
  if (cur.trim()) out.push(cur);
  return out;
}
