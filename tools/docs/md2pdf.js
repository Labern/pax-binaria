// Tiny Markdown (headings, lists, tables, bold, code, paragraphs) to a print-ready HTML page.
const fs = require("fs");
const [src, out] = process.argv.slice(2);
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const inline = (s) => esc(s).replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
const lines = fs.readFileSync(src, "utf8").split(/\r?\n/);
let html = "", list = null, i = 0;
const close = () => { if (list) { html += `</${list}>`; list = null; } };
while (i < lines.length) {
  const l = lines[i];
  if (/^#{1,3} /.test(l)) { close(); const n = l.match(/^#+/)[0].length; html += `<h${n}>${inline(l.slice(n + 1))}</h${n}>`; i++; continue; }
  if (/^\|/.test(l)) { close(); const rows = []; while (i < lines.length && /^\|/.test(lines[i])) rows.push(lines[i++]);
    const cells = (r) => r.replace(/^\||\|$/g, "").split("|").map((c) => inline(c.trim()));
    html += "<table><thead><tr>" + cells(rows[0]).map((c) => `<th>${c}</th>`).join("") + "</tr></thead><tbody>" +
      rows.slice(2).map((r) => "<tr>" + cells(r).map((c) => `<td>${c}</td>`).join("") + "</tr>").join("") + "</tbody></table>"; continue; }
  const ul = l.match(/^- (.*)/), ol = l.match(/^\d+\. (.*)/);
  if (ul || ol) { const t = ul ? "ul" : "ol"; if (list !== t) { close(); html += `<${t}>`; list = t; } html += `<li>${inline((ul || ol)[1])}</li>`; i++; continue; }
  if (!l.trim()) { close(); i++; continue; }
  close(); let p = l; i++; while (i < lines.length && lines[i].trim() && !/^(#|\||- |\d+\. )/.test(lines[i])) p += " " + lines[i++];
  html += `<p>${inline(p)}</p>`;
}
close();
fs.writeFileSync(out, `<!doctype html><meta charset="utf-8"><title>Usage on Windows</title><style>
@page { size: A4; margin: 18mm 18mm 20mm; }
body { font: 10.5pt/1.5 "Segoe UI", Inter, sans-serif; color: #111; }
h1 { font: 600 24pt/1.15 Georgia, serif; margin: 0 0 6pt; letter-spacing: -0.01em; }
h1 + p { color: #555; margin-top: 0; }
h2 { font: 600 14pt/1.25 Georgia, serif; margin: 20pt 0 6pt; padding-top: 10pt; border-top: 1px solid #000; break-after: avoid; }
p, li { margin: 0 0 5pt; } ul, ol { padding-left: 16pt; margin: 0 0 8pt; }
strong { font-weight: 600; } code { font: 9pt "Cascadia Mono", Consolas, monospace; background: #f1f1f1; padding: 0 3px; border-radius: 3px; }
table { border-collapse: collapse; width: 100%; margin: 8pt 0 10pt; font-size: 9.5pt; break-inside: auto; }
th, td { text-align: left; vertical-align: top; padding: 5pt 7pt; border-bottom: 1px solid #ddd; } th { border-bottom: 1.5px solid #000; font-weight: 600; }
tr { break-inside: avoid; } td:first-child { width: 36%; }
</style>${html}`);
