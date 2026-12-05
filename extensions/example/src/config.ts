import { fileURLToPath } from "node:url";
import { configFromEnv as signInFromEnv, type SignInConfig } from "@ownwing/sdk";
import manifest from "../ownwing-extension.json" with { type: "json" };

/**
 * Everything Links knows about the machine comes from the environment (the stack sets it from
 * `.env`; tools/agent/design/ownwing.md § The configuration contract). No default names anyone's server.
 */
export type Config = {
  port: number;
  /** our own address, as browsers see it: https://links.<domain> */
  publicUrl: string;
  /** the shared list lives here (OWNWING_DATA/extensions/links in the stack) */
  dataDir: string;
  /** everyone's own folders: <usersDir>/<username>/Links (OWNWING_USERS in the stack) */
  usersDir: string;
  /** where the MCP server answers: the manifest's `mcp.path` (OwnWing ID tells the gateway); keep the two the same */
  mcpPath: string;
  /** the web renderer's build (`packages/sdk/react`'s dist; `/app/web` in the image): Links serves it at its root, it has no web code of its own */
  webDir: string;
  /** the first screen: the manifest's `ui.entry` */
  uiEntry: string;
  /** the manifest's `ui.accessory`, when it has one (README § 2.1) */
  uiAccessory?: string;
  /** the app as the renderer shows it: the manifest's name and colour */
  app: { id: string; name: string; color: string };
  /** OwnWing ID: where it is, who we are to it, its public key */
  signIn: SignInConfig;
};

export function configFromEnv(env: Record<string, string | undefined> = process.env): Config {
  const domain = env.OWNWING_DOMAIN?.trim() || "ownwing.localhost";
  const publicUrl = (env.LINKS_PUBLIC_URL?.trim() || `https://links.${domain}`).replace(/\/+$/, "");
  return {
    port: Number(env.PORT) || 3000,
    publicUrl,
    dataDir: env.LINKS_DATA?.trim() || "/data",
    usersDir: env.LINKS_USERS?.trim() || "/users",
    // OWNWING_ID_ISSUER, OWNWING_ID_URL, OWNWING_ID_TOKEN_URL, OWNWING_ID_PUBLIC_KEY; our client id is the manifest's `id`
    mcpPath: "/mcp",
    webDir: env.LINKS_WEB?.trim() || fileURLToPath(new URL("../web", import.meta.url)),
    uiEntry: manifest.ui.entry,
    uiAccessory: (manifest.ui as { accessory?: string }).accessory,
    app: { id: manifest.id, name: manifest.name, color: manifest.launcher.color },
    signIn: signInFromEnv(env, { clientId: env.LINKS_CLIENT_ID?.trim() || "links", publicUrl }),
  };
}
