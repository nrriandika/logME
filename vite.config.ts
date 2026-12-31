import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/target/**", "**/src-tauri/**", "**/crates/**"] } },
  build: {
    target: "es2023",
    rollupOptions: { input: ["index.html", "capture.html"] },
  },
  test: { include: ["src/**/*.test.ts"] },
});
