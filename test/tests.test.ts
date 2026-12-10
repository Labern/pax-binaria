// The test translator, on small Swift snippets with a small Rust "port".
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { extractTests, testsToRust, readAppDecls } from "../src/tests.ts";

function app(files: Record<string, string>): string {
  const root = mkdtempSync(join(tmpdir(), "binaria-"));
  for (const [p, s] of Object.entries(files)) { mkdirSync(join(root, p, ".."), { recursive: true }); writeFileSync(join(root, p), s); }
  return root;
}

const SRC = `import Foundation
public struct Turn { public let id: String; public let cost: Double }
public func parseTurn(fromLine line: String, sessionPath: String = "") -> Turn? { nil }
public func clampX(_ x: Double, screen: NSRect) -> Double { x }
public enum Reflow { public static func lines(_ s: String) -> [String] { [] } }
`;
const TESTS = `import XCTest
final class TurnTests: XCTestCase {
    private let rect = NSRect(x: 0, y: 0, width: 100, height: 50)
    func testParses() {
        let t = parseTurn(fromLine: """
        {"a":1}
        """)
        XCTAssertEqual(t!.cost, 1.5, accuracy: 0.01)
        XCTAssertNil(parseTurn(fromLine: "x"))
    }
    func testClamp() { XCTAssertEqual(clampX(5, screen: rect), 5, accuracy: 0.5) }
    func testStatic() { XCTAssertEqual(Reflow.lines("a").count, 0) }
    func testClosure() { let xs = [1, 2].map { $0 * 2 }; XCTAssertEqual(xs.count, 2) }
}
`;
const PORT = `pub struct Turn { pub id: String, pub cost: f64 }
pub struct Rect { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }
pub fn parse_turn(line: &str, session_path: &str, now: i64) -> Option<Turn> { None }
pub fn clamp_x(x: f64, screen: Rect) -> f64 { x }
pub fn lines(s: &str) -> Vec<String> { vec![] }
`;

test("translates against a port: labels, defaults, raw strings, NSRect, statics", () => {
  const root = app({ "Sources/A/A.swift": SRC, "Tests/T.swift": TESTS });
  const r = testsToRust(extractTests(root), readAppDecls(root), { rust: PORT });
  assert.equal(r.translated, 3);
  assert.equal(r.ignored, 1);
  assert.match(r.code, /parse_turn\(r#"\{"a":1\}"#, "", 0\)/);
  assert.match(r.code, /\.clone\(\)\.unwrap\(\)\.cost - 1\.5\)\.abs\(\) <= 0\.01/);
  assert.match(r.code, /fn rect\(\) -> Rect \{ Rect \{ x: 0\.0, y: 0\.0, width: 100\.0, height: 50\.0 \} \}/);
  assert.match(r.code, /clamp_x\(5\.0, rect\(\)\)/);
  assert.match(r.code, /lines\("a"\)/);
  assert.match(r.code, /fn static_\(\)/);
  assert.match(r.code, /#\[ignore = "Pax Binaria: trailing closure"\]/);
  assert.match(r.report, /the port's `now` isn't in Swift/);
});

test("without a port, follows the Swift declarations", () => {
  const root = app({ "Sources/A/A.swift": SRC, "Tests/T.swift": TESTS });
  const r = testsToRust(extractTests(root), readAppDecls(root));
  assert.match(r.code, /parse_turn\(r#"\{"a":1\}"#, ""\)/);
  assert.match(r.code, /Reflow::lines\("a"\)/);
});
