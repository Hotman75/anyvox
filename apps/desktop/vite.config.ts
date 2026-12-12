import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Port fixed for `tauri dev` (devUrl in src-tauri/tauri.conf.json).
// `data/` (dated language list) sits at the repository root.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Relative to this folder (the Vite root).
    fs: { allow: [".", "../../data"] },
  },
  build: { target: "es2022" },
});
