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
  build: {
    target: "es2022",
    // Flags (src/lib/flags.ts) stay separate files, fetched only when shown,
    // instead of some 260 inlined copies in the script.
    assetsInlineLimit: (file) => (file.includes("country-flag-icons") ? false : undefined),
  },
});
