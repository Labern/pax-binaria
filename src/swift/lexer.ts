// A Swift lexer: enough of the language to read real apps reliably
// (strings with interpolation, multi-line and raw strings, nested comments,
// attributes, operators), keeping line numbers for reports.

export type Kind = "ident" | "keyword" | "number" | "string" | "punct" | "attr" | "directive";

export interface Token {
  kind: Kind;
  text: string; // for strings: the literal's source text, quotes included
  line: number;
  value?: string; // for strings without interpolation: the decoded value
  multiline?: boolean;
}

const KEYWORDS = new Set([
  "associatedtype", "class", "deinit", "enum", "extension", "fileprivate", "func", "import", "init", "inout",
  "internal", "let", "open", "operator", "private", "protocol", "public", "rethrows", "static", "struct",
  "subscript", "typealias", "var", "break", "case", "continue", "default", "defer", "do", "else", "fallthrough",
  "for", "guard", "if", "in", "repeat", "return", "switch", "where", "while", "as", "catch", "false", "is", "nil",
  "self", "Self", "super", "throw", "throws", "true", "try", "await", "async", "some", "any", "mutating", "final",
  "override", "lazy", "weak", "convenience", "required", "nonisolated", "actor",
]);

// Longest first, so "..<" wins over ".." and "===" over "==".
const PUNCT = [
  "...", "..<", "===", "!==", "&&=", "||=", "<<=", ">>=",
  "->", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "??", "?.", "<<", ">>", "&+", "&-",
  "(", ")", "[", "]", "{", "}", ",", ":", ";", ".", "=", "+", "-", "*", "/", "%", "<", ">", "!", "?", "&", "|", "^", "~",
];

export function lex(src: string): Token[] {
  const out: Token[] = [];
  let i = 0;
  let line = 1;
  const n = src.length;
  const isIdStart = (c: string) => /[A-Za-z_$À-￿]/.test(c);
  const isId = (c: string) => /[A-Za-z0-9_$À-￿]/.test(c);

  while (i < n) {
    const c = src[i];
    if (c === "\n") { line++; i++; continue; }
    if (c === " " || c === "\t" || c === "\r") { i++; continue; }

    // Comments (block comments nest in Swift).
    if (c === "/" && src[i + 1] === "/") { while (i < n && src[i] !== "\n") i++; continue; }
    if (c === "/" && src[i + 1] === "*") {
      let depth = 1; i += 2;
      while (i < n && depth > 0) {
        if (src[i] === "/" && src[i + 1] === "*") { depth++; i += 2; }
        else if (src[i] === "*" && src[i + 1] === "/") { depth--; i += 2; }
        else { if (src[i] === "\n") line++; i++; }
      }
      continue;
    }

    // Strings: #"raw"#, """multi""", "plain", with \( interpolation ).
    if (c === "\"" || (c === "#" && /^#+"/.test(src.slice(i, i + 8)))) {
      const start = i, startLine = line;
      let hashes = 0;
      while (src[i] === "#") { hashes++; i++; }
      const multi = src.startsWith("\"\"\"", i);
      const quote = multi ? "\"\"\"" : "\"";
      i += quote.length;
      const close = quote + "#".repeat(hashes);
      const escape = "\\" + "#".repeat(hashes);
      let value = "";
      let interpolated = false;
      while (i < n && !src.startsWith(close, i)) {
        if (src.startsWith(escape, i)) {
          const j = i + escape.length;
          const e = src[j];
          if (e === "(") {
            // Interpolation: skip the balanced expression.
            interpolated = true;
            let depth = 1, k = j + 1;
            while (k < n && depth > 0) {
              if (src[k] === "(") depth++;
              else if (src[k] === ")") depth--;
              else if (src[k] === "\n") line++;
              k++;
            }
            i = k;
            continue;
          }
          const map: Record<string, string> = { n: "\n", t: "\t", r: "\r", "0": "\0", "\\": "\\", "\"": "\"", "'": "'" };
          if (e === "u" && src[j + 1] === "{") {
            const end = src.indexOf("}", j);
            value += String.fromCodePoint(parseInt(src.slice(j + 2, end), 16));
            i = end + 1;
            continue;
          }
          if (e === "\n" && multi) { line++; i = j + 1; continue; } // line continuation
          value += map[e] ?? e;
          i = j + 1;
          continue;
        }
        // Swift reads a CRLF line ending inside a literal as "\n".
        if (src[i] === "\r" && src[i + 1] === "\n") { i++; continue; }
        if (src[i] === "\n") line++;
        value += src[i];
        i++;
      }
      i += close.length;
      if (multi) value = dedentMultiline(value);
      out.push({ kind: "string", text: src.slice(start, i), line: startLine, value: interpolated ? undefined : value, multiline: multi });
      continue;
    }

    // Numbers: 12, 1_000, 0.5, 1e-3, 0xFF.
    if (/[0-9]/.test(c)) {
      const m = /^(0x[0-9A-Fa-f_]+(\.[0-9A-Fa-f_]+)?([pP][+-]?\d+)?|0b[01_]+|0o[0-7_]+|\d[\d_]*(\.\d[\d_]*)?([eE][+-]?\d+)?)/.exec(src.slice(i))!;
      out.push({ kind: "number", text: m[0], line });
      i += m[0].length;
      continue;
    }

    // Attributes (@State, @MainActor) and directives (#if, #expect, #Preview).
    if ((c === "@" || c === "#") && isIdStart(src[i + 1] ?? "")) {
      let j = i + 1;
      while (j < n && isId(src[j])) j++;
      out.push({ kind: c === "@" ? "attr" : "directive", text: src.slice(i, j), line });
      i = j;
      continue;
    }

    // Identifiers, keywords, `escaped` identifiers, $0 shorthand.
    if (isIdStart(c) || c === "`") {
      let j = i;
      if (c === "`") { j = src.indexOf("`", i + 1) + 1; }
      else { while (j < n && isId(src[j])) j++; }
      const text = src.slice(i, j).replace(/`/g, "");
      out.push({ kind: c !== "`" && KEYWORDS.has(text) ? "keyword" : "ident", text, line });
      i = j;
      continue;
    }

    const p = PUNCT.find((op) => src.startsWith(op, i));
    out.push({ kind: "punct", text: p ?? c, line });
    i += p ? p.length : 1;
  }
  return out;
}

// Swift strips the closing delimiter's indentation from every line of a
// multi-line string, and the newlines right after the opening and before
// the closing quotes.
function dedentMultiline(raw: string): string {
  const lines = raw.split("\n");
  if (lines[0].trim() === "") lines.shift();
  const last = lines[lines.length - 1];
  const indent = /^\s*$/.test(last) ? last.length : 0;
  if (/^\s*$/.test(last)) lines.pop();
  return lines.map((l) => l.slice(Math.min(indent, l.length - l.trimStart().length))).join("\n");
}

/** Index of the token closing the bracket opened at `open`. */
export function matching(tokens: Token[], open: number): number {
  const pairs: Record<string, string> = { "(": ")", "[": "]", "{": "}" };
  const want = pairs[tokens[open].text];
  let depth = 0;
  for (let k = open; k < tokens.length; k++) {
    const t = tokens[k];
    if (t.kind !== "punct") continue;
    if (t.text === tokens[open].text) depth++;
    else if (t.text === want) { depth--; if (depth === 0) return k; }
  }
  return tokens.length - 1;
}

/** Splits a call's arguments (tokens between its brackets) at top-level commas, with labels. */
export function splitArgs(tokens: Token[], open: number): { label?: string; tokens: Token[] }[] {
  const close = matching(tokens, open);
  const args: { label?: string; tokens: Token[] }[] = [];
  let cur: Token[] = [];
  let depth = 0;
  for (let k = open + 1; k < close; k++) {
    const t = tokens[k];
    if (t.kind === "punct" && "([{".includes(t.text)) depth++;
    if (t.kind === "punct" && ")]}".includes(t.text)) depth--;
    if (depth === 0 && t.kind === "punct" && t.text === ",") { args.push(labelled(cur)); cur = []; continue; }
    cur.push(t);
  }
  if (cur.length) args.push(labelled(cur));
  return args;
}

function labelled(ts: Token[]): { label?: string; tokens: Token[] } {
  if (ts.length > 2 && (ts[0].kind === "ident" || ts[0].kind === "keyword") && ts[1].text === ":" && ts[1].kind === "punct") {
    return { label: ts[0].text, tokens: ts.slice(2) };
  }
  return { tokens: ts };
}

/** Source-like text of a token run, for reports. */
export function show(ts: Token[]): string {
  let s = "";
  for (let k = 0; k < ts.length; k++) {
    const t = ts[k], prev = ts[k - 1];
    const tight = !prev || [".", "(", "[", "?.", "!"].includes(prev.text) && prev.kind === "punct"
      || (t.kind === "punct" && [".", ",", ")", "]", "(", "[", ":", "?", "!", "?."].includes(t.text));
    s += (tight ? "" : " ") + t.text;
  }
  return s;
}
