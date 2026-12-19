import fs from "node:fs";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  define: { __HAS_THEMES__: fs.existsSync(new URL("public/chess_theme", import.meta.url)) },
  server: { port: 5183, strictPort: true },
  build: { target: "es2022", outDir: "dist" },
});
