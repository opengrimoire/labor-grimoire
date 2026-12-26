import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";
import manifest from "./public/manifest.json" with { type: "json" };

const place = (file: string): string => fileURLToPath(new URL(file, import.meta.url));

/** Builds the file that goes into a page. A page takes one plain script and no modules. */
export default defineConfig({
  publicDir: false,
  resolve: { alias: { $lib: place("../../apps/client/src/lib") } },
  build: {
    target: `chrome${manifest.minimum_chrome_version}`,
    minify: false,
    // The other files of the extension are already there.
    emptyOutDir: false,
    lib: { entry: place("src/page/main.ts"), formats: ["iife"], name: "page", fileName: () => "page.js" },
  },
});
