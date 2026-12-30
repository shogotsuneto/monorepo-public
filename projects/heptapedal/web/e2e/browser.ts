// The browser the tests drive: Chrome for Testing's headless shell, pinned per machine in the root
// MODULE.bazel and handed to the test by BUILD.bazel (HEPTA_CHROME_HEADLESS_SHELL)
// (specs/017-heptapedal-nextjs-scaffold/research.md, R7).
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";

// The executable's absolute path. Bazel gives it relative to the test's runfiles.
export function browserPath(): string | undefined {
  const relative = process.env.HEPTA_CHROME_HEADLESS_SHELL;
  const runfiles = process.env.JS_BINARY__RUNFILES;
  if (!relative || !runfiles) return undefined;
  return path.join(runfiles, relative);
}

// The headless shell version the locked Playwright was released with (playwright-core's
// browsers.json), found from @playwright/test as Node would resolve it.
function expectedVersion(): string {
  const require = createRequire(import.meta.url);
  const playwright = path.dirname(
    createRequire(require.resolve("@playwright/test/package.json")).resolve("playwright/package.json"),
  );
  // browsers.json is not in playwright-core's "exports"; it sits next to its package.json.
  const browsersJson = path.join(
    path.dirname(createRequire(path.join(playwright, "package.json")).resolve("playwright-core/package.json")),
    "browsers.json",
  );
  const browsers = JSON.parse(readFileSync(browsersJson, "utf8")) as {
    browsers: { name: string; browserVersion?: string }[];
  };
  const shell = browsers.browsers.find((b) => b.name === "chromium-headless-shell");
  if (!shell?.browserVersion) throw new Error(`no chromium-headless-shell in ${browsersJson}`);
  return shell.browserVersion;
}

// Fails before any test runs when the pinned browser is not the one Playwright expects.
export function checkBrowser(): void {
  const executable = browserPath();
  if (!executable) {
    throw new Error("HEPTA_CHROME_HEADLESS_SHELL is not set: run the tests with Bazel.");
  }
  const output = execFileSync(executable, ["--version"], { encoding: "utf8" });
  const actual = output.match(/\d+\.\d+\.\d+\.\d+/)?.[0];
  const expected = expectedVersion();
  if (actual !== expected) {
    throw new Error(
      `The headless shell pinned in MODULE.bazel is ${actual ?? output.trim()}, but the Playwright ` +
        `in pnpm-lock.yaml expects ${expected}. Set CHROME_HEADLESS_SHELL = "${expected}" in ` +
        `MODULE.bazel and update the three sha256 there.`,
    );
  }
}
