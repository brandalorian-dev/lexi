import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Tauri expects a fixed port and must see Rust errors in the terminal.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    // WebView2 (Chromium) on Windows, WebKitGTK on Linux.
    target: ["chrome120", "safari16"],
    // What is in the bundle, for scripts/licenses.mjs.
    license: { fileName: ".vite/license.json" },
  },
  test: {
    include: ["src/**/*.test.ts"],
  },
});
