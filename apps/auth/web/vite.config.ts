import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// `npm run dev` in front of a running OwnWing ID (DEV_PROXY): its API, OpenID Connect endpoints,
// discovery documents and extension icons go to it; the pages come from here.
const target = process.env.DEV_PROXY ?? "http://127.0.0.1:3000";
const proxy = Object.fromEntries(["/api", "/oauth", "/.well-known", "/icons/ext"].map((p) => [p, target]));

export default defineConfig({
  plugins: [react()],
  server: { proxy },
});
