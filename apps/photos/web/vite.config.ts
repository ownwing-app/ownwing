import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Dev: proxies the API to the test server (scripts/test-server.sh). Production: static files served by axum.
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5178,
    host: "127.0.0.1",
    proxy: { "/api": "http://127.0.0.1:8097", "^/t/": "http://127.0.0.1:8097", "/auth": "http://127.0.0.1:8097" },
  },
  build: { target: "es2022", sourcemap: false, assetsInlineLimit: 0 },
  worker: { format: "es" },
});
