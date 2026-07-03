import { defineConfig } from "vite";

export default defineConfig({
  // Tauri expects fixed port
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});