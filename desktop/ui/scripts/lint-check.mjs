// Checks the lint rule that keeps outside text out of markup: every line of
// lint-fixtures/banned.tsx marked `// banned` is flagged, no other line is,
// and src/ is clean. Run by `npm run lint`.
import { readFileSync } from "node:fs";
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

if (failed) {
  process.exit(1);
}
console.log(`lint rule flags all ${want.length} banned lines of ${fixture} and src/ is clean`);
