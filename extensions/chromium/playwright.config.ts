import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  forbidOnly: Boolean(process.env["CI"]),
  // One computer has one app and one browser, and both are heavy.
  workers: 1,
  reporter: "line",
  // Only the whole browser takes extensions, not the small one of the tests.
  use: { channel: "chromium" },
});
