// Bundles each surface in src/surfaces/<name>/index.tsx into
// dist/<name>/{index.html,index.js,index.css}. The HTML has no inline script
// or style (the CSP forbids them): it links index.css and index.js only.
// dist/inputs.sha256 records what the build was made from (see inputsHash),
// so the rig, which has no npm, can tell a stale dist/ (session-tests/shell.sh).
// The test page (src/surfaces/testpage) is built only for tests, with
// PIKKO_UI_TESTPAGE=1 (`npm run build:test`, the Playwright setup, the rig):
// a release dist/ (pikko-shell's build.rs runs plain `node build.mjs`) has
// none, so it can't be embedded even by mistake.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import * as esbuild from "esbuild";

// Each page's title (what assistive technology calls the surface).
const TITLES = {
  banners: "Notifications",
  appsgrid: "Apps",
  ccbar: "Computer control",
  bin: "Bin",
  cmdbar: "Command bar",
  control: "Control centre",
  dialog: "Screens",
  dock: "Dock",
  history: "Notification history",
  menubar: "Menu bar",
  shotbar: "Screenshot bar",
  osd: "Volume and brightness",
  overview: "Overview",
  testpage: "Pikko test page",
  wallpaper: "Wallpaper",
};

const withTestPage = process.env.PIKKO_UI_TESTPAGE === "1";
const surfaces = readdirSync("src/surfaces", { withFileTypes: true })
  .filter((d) => d.isDirectory())
  .map((d) => d.name)
  .filter((name) => withTestPage || name !== "testpage")
  .sort();

rmSync("dist", { recursive: true, force: true });

for (const name of surfaces) {
  const outdir = `dist/${name}`;
  mkdirSync(outdir, { recursive: true });
  await esbuild.build({
    entryPoints: { index: `src/surfaces/${name}/index.tsx` },
    outdir,
    bundle: true,
    format: "iife",
    target: "es2023",
    minify: true,
    jsx: "automatic",
    jsxImportSource: "preact",
    legalComments: "none",
    charset: "utf8",
    logLevel: "warning",
  });
  const css = existsSync(`${outdir}/index.css`);
  const html = [
    "<!doctype html>",
    '<html lang="en">',
    "<head>",
    '<meta charset="utf-8">',
    `<title>${TITLES[name] ?? name}</title>`,
    ...(css ? ['<link rel="stylesheet" href="index.css">'] : []),
    '<script defer src="index.js"></script>',
    "</head>",
    '<body><div id="root"></div></body>',
    "</html>",
    "",
  ].join("\n");
  writeFileSync(`${outdir}/index.html`, html);
}
writeFileSync("dist/inputs.sha256", `${inputsHash()}\n`);
console.log(`built ${surfaces.length} surface(s): ${surfaces.join(", ")}`);

// sha256 of `sha256sum` over the inputs in C-locale path order, the same as
// `find src build.mjs package-lock.json tsconfig.json -type f | LC_ALL=C sort
//  | xargs sha256sum | sha256sum`.
function inputsHash() {
  const files = [];
  const walk = (dir) => {
    for (const d of readdirSync(dir, { withFileTypes: true })) {
      const p = `${dir}/${d.name}`;
      if (d.isDirectory()) walk(p);
      else if (d.isFile()) files.push(p);
    }
  };
  walk("src");
  files.push("build.mjs", "package-lock.json", "tsconfig.json");
  files.sort((a, b) => (Buffer.from(a) < Buffer.from(b) ? -1 : 1));
  const lines = files
    .map((f) => `${createHash("sha256").update(readFileSync(f)).digest("hex")}  ${f}\n`)
    .join("");
  return createHash("sha256").update(lines).digest("hex");
}
