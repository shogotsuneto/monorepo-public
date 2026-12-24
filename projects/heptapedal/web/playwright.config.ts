// The browser tests: bazel test //projects/heptapedal/web:e2e
// (specs/017-heptapedal-nextjs-scaffold/research.md, R7).
import { defineConfig, devices } from "@playwright/test";
import { browserPath } from "./e2e/browser";

export default defineConfig({
  testDir: "e2e",
  // Checks the browser, starts the production build and sets HEPTA_WEB_URL (e2e/setup.ts).
  globalSetup: "./e2e/setup.ts",
  // Under Bazel, failure traces and screenshots go to the test's undeclared outputs
  // (bazel-testlogs/.../test.outputs/).
  outputDir: process.env.TEST_UNDECLARED_OUTPUTS_DIR ?? "test-results",
  forbidOnly: true,
  retries: 0,
  reporter: "list",
  use: {
    baseURL: process.env.HEPTA_WEB_URL,
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        // The headless shell pinned in MODULE.bazel, not one Playwright downloads itself.
        launchOptions: { executablePath: browserPath() },
      },
    },
  ],
});
