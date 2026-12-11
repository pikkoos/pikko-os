// Checks the lint rule that keeps outside text out of markup: every line of
// lint-fixtures/banned.tsx marked `// banned` is flagged, no other line is,
// and src/ is clean. Run by `npm run lint`.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { ESLint } from "eslint";

const fixture = "lint-fixtures/banned.tsx";
const eslint = new ESLint();
let failed = false;

const want = readFileSync(fixture, "utf8")
  .split("\n")
  .flatMap((line, i) => (/\/\/ banned$/.test(line) ? [i + 1] : []));
const [result] = await eslint.lintFiles([fixture]);
const got = [...new Set(result.messages.map((m) => m.line))].sort((x, y) => x - y);
for (const m of result.messages) {
  if (m.fatal) {
    console.error(`${fixture}:${m.line}: ${m.message}`);
    failed = true;
  }
}
if (want.length === 0 || JSON.stringify(got) !== JSON.stringify(want)) {
  console.error(`${fixture}: flagged lines ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
  failed = true;
}

const src = await eslint.lintFiles(["src"]);
const problems = src.reduce((n, r) => n + r.errorCount + r.warningCount, 0);
if (problems !== 0) {
  console.error((await eslint.loadFormatter("stylish")).format(src));
  failed = true;
}

// The type scale (src/lib/tokens.css): a font size in a stylesheet is one of
// the scale's tokens, or carries "type-exception: why" on its line or the line
// above. No `font:` shorthand either (it resets Inter's features and optical
// sizing); `font: inherit` is fine.
// LEGACY lists stylesheets not yet moved to the scale (menu bar and dock,
// edited on other branches). Delete each when it adopts the tokens.
const LEGACY = ["src/surfaces/menubar/menubar.css", "src/surfaces/dock/dock.css"];
const cssFiles = (dir) =>
  readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? cssFiles(p) : p.endsWith(".css") ? [p] : [];
  });
for (const file of cssFiles("src")) {
  if (file === "src/lib/tokens.css" || LEGACY.includes(file)) continue;
  const lines = readFileSync(file, "utf8").split("\n");
  lines.forEach((line, i) => {
    const decl = /^\s*(font-size|font)\s*:\s*([^;]*);?/.exec(line);
    if (!decl) return;
    const [, prop, value] = decl;
    const excused = /type-exception/.test(line) || /type-exception/.test(lines[i - 1] ?? "");
    if (excused) return;
    const ok = prop === "font" ? /^inherit\b/.test(value) : /^(var\(--fs-[a-z-]+\)|calc\(var\(--fs-[a-z-]+\) \* var\(--[a-z-]+\)\)|inherit)\s*(\/\*.*)?$/.test(value.trim());
    if (!ok) {
      console.error(`${file}:${i + 1}: ${line.trim()}  (use a --fs-* step from tokens.css, or add "type-exception: why")`);
      failed = true;
    }
  });
}
if (failed) {
  process.exit(1);
}
console.log(`lint rule flags all ${want.length} banned lines of ${fixture} and src/ is clean`);
