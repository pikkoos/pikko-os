// Builds dist/ once before the tests, so they always run the current source.
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";

export default function globalSetup() {
  execFileSync(process.execPath, ["build.mjs"], {
    cwd: resolve(import.meta.dirname, ".."),
    stdio: "inherit",
  });
}
