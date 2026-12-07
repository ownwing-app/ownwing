import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Dev: proxies the API to a local Calendar server (apps/calendar/server, :8095); `?app=reminders` shows
// Reminders on the same dev server. Production: static files served by the Rust server, which picks
// Calendar or Reminders by host (`app` in /api/me).
const server = "http://127.0.0.1:8095";
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5181,
    host: "127.0.0.1",
    proxy: { "/api": server, "/auth": server, "/dav": server },
  },
  build: { target: "es2022", sourcemap: false, assetsInlineLimit: 0 },
});
