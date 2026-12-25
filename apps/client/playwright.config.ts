import { defineConfig } from "@playwright/test";

/** The interface with invented data. It is built apart, so it can never reach a release. */
const BUILD = "node_modules/.cache/sample-app";
/** Another port than development, so both can run at the same time. `TEST_PORT` replaces it when something has it. */
const PORT = Number(process.env["TEST_PORT"] ?? 1451);

export default defineConfig({
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  forbidOnly: Boolean(process.env["CI"]),
  workers: 2,
  reporter: "line",
  // The full browser, because only it can load the extension.
  use: { baseURL: `http://localhost:${String(PORT)}`, browserName: "chromium", channel: "chromium" },
  projects: [
    { name: "checks", testIgnore: "shots.spec.ts" },
    { name: "shots", testMatch: "shots.spec.ts" },
  ],
  webServer: {
    command: [
      "cargo build --quiet --locked --package lg-app --example bridge",
      `pnpm exec vite build --mode sample --outDir ${BUILD} --emptyOutDir --logLevel warn`,
      `pnpm exec vite preview --mode sample --outDir ${BUILD} --port ${String(PORT)} --strictPort`,
    ].join(" && "),
    port: PORT,
    // The core compiles first when nothing did it before.
    timeout: 600_000,
    reuseExistingServer: false,
  },
});
