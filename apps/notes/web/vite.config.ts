import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Dev: proxies the API (and the live sockets) to a local Notes dev server (:8098, throwaway data).
// Production: static files served by the Notes server (NOTES_WEB).
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5180,
    host: "127.0.0.1",
    proxy: {
      "/api": { target: "http://127.0.0.1:8098", ws: true },
      "/auth": "http://127.0.0.1:8098",
    },
  },
  build: { target: "es2022", sourcemap: false, assetsInlineLimit: 0, chunkSizeWarningLimit: 1200 },
});
