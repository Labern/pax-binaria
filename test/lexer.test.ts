import { test } from "node:test";
import assert from "node:assert/strict";
import { lex, splitArgs } from "../src/swift/lexer.ts";

test("multi-line strings are dedented like Swift does", () => {
  const src = 'let line = """\n        {"type":"user"}\n        """\nlet x = 1';
  const t = lex(src);
  const s = t.find((x) => x.kind === "string")!;
  assert.equal(s.value, '{"type":"user"}');
  assert.equal(s.multiline, true);
  assert.equal(t.at(-1)!.line, 4);
});

test("interpolated strings have no plain value; escapes decode", () => {
  const [a, b] = lex('"in \\(n) min" "a\\tb\\u{2014}"').filter((x) => x.kind === "string");
  assert.equal(a.value, undefined);
  assert.equal(b.value, "a\tb\u2014");
});

test("raw strings, nested comments, attributes and labels", () => {
  const t = lex('/* a /* b */ c */ @State var x = #"\\d+"#\nf(fromLine: s, 2)');
  assert.equal(t[0].text, "@State");
  assert.equal(t.find((x) => x.kind === "string")!.value, "\\d+");
  const call = t.findIndex((x) => x.text === "(");
  const args = splitArgs(t, call);
  assert.deepEqual(args.map((a) => a.label), ["fromLine", undefined]);
});

test("operators lex longest first", () => {
  assert.deepEqual(lex("a?.b ?? 0..<3").map((x) => x.text), ["a", "?.", "b", "??", "0", "..<", "3"]);
});
