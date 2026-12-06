import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Dev: proxies the API to a local Contacts server (apps/contacts/scripts/dev-server.sh, :8100).
// Production: static files served by the Rust server.
const server = "http://127.0.0.1:8100";
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5182,
    host: "127.0.0.1",
    proxy: { "/api": server, "/auth": server, "/dav": server },
  },
  build: { target: "es2022", sourcemap: false, assetsInlineLimit: 0 },
});
