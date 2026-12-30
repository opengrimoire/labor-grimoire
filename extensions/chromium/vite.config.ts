import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import manifest from "./public/manifest.json" with { type: "json" };

const place = (file: string): string => fileURLToPath(new URL(file, import.meta.url));

export default defineConfig({
  // Relative addresses, because the files have no server.
  base: "",
  plugins: [tailwindcss(), svelte()],
  resolve: { alias: { $lib: place("../../apps/client/src/lib") } },
  build: {
    target: `chrome${manifest.minimum_chrome_version}`,
    assetsInlineLimit: 0,
    modulePreload: false,
    // The person can read what runs in their browser.
    minify: false,
    rolldownOptions: {
      input: { popup: place("popup.html"), worker: place("src/worker.ts") },
      // The names stay the same, because the manifest and the installer know them.
      output: {
        entryFileNames: "[name].js",
        chunkFileNames: "[name].js",
        assetFileNames: "[name][extname]",
      },
    },
  },
});
