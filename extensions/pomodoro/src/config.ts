import { fileURLToPath } from "node:url";
import { configFromEnv as signInFromEnv, type SignInConfig } from "@ownwing/sdk";
import manifest from "../ownwing-extension.json" with { type: "json" };
import { languages } from "./i18n.js";

/**
 * Everything Pomodoro knows about the machine comes from the environment (the stack sets it from
 * `.env`; tools/agent/design/ownwing.md § The configuration contract). No default names anyone's server.
 */
export type Config = {
  port: number;
  /** our own address, as browsers see it: https://pomodoro.<domain> */
  publicUrl: string;
  /** the app's own folder (OWNWING_DATA/extensions/pomodoro in the stack); every person's data is in their own folder */
  dataDir: string;
  /** everyone's own folders: <usersDir>/<username>/Pomodoro (OWNWING_USERS in the stack) */
  usersDir: string;
  /** where the MCP server answers: the manifest's `mcp.path` (OwnWing tells the gateway); keep the two the same */
  mcpPath: string;
  /** the web renderer's build (`packages/sdk/react`'s dist; `/app/web` in the image): Pomodoro serves it at its root, it has no web code of its own */
  webDir: string;
  /** the first screen: the manifest's `ui.entry` */
  uiEntry: string;
  /** the manifest's `ui.accessory`, when it has one (README § 2.1) */
  uiAccessory?: string;
  /** the manifest's `ui.live`: the live document the platforms show outside the app (README § 2.2) */
  uiLive?: string;
  /** it posts notifications (the manifest's `notifications`): the renderer draws its Notifications place */
  notifications: boolean;
  /** OwnWing's service address, where notifications go (`OWNWING_ID_INTERNAL_URL`; the SDK's default `http://id:3000`) */
  ownwingInternal?: string;
  /** the app as the renderer shows it: the manifest's name, colour and languages */
  app: { id: string; name: string; color: string; languages?: readonly string[] };
  /** OwnWing: where it is, who we are to it, its public key */
  signIn: SignInConfig;
};

export function configFromEnv(env: Record<string, string | undefined> = process.env): Config {
  const domain = env.OWNWING_DOMAIN?.trim() || "ownwing.localhost";
  const publicUrl = (env.POMODORO_PUBLIC_URL?.trim() || `https://pomodoro.${domain}`).replace(/\/+$/, "");
  const ui = manifest.ui as { entry: string; accessory?: string; live?: string };
  return {
    port: Number(env.PORT) || 3000,
    publicUrl,
    dataDir: env.POMODORO_DATA?.trim() || "/data",
    usersDir: env.POMODORO_USERS?.trim() || "/users",
    // OWNWING_ID_ISSUER, OWNWING_ID_URL, OWNWING_ID_TOKEN_URL, OWNWING_ID_PUBLIC_KEY; our client id is the manifest's `id`
    mcpPath: "/mcp",
    webDir: env.POMODORO_WEB?.trim() || fileURLToPath(new URL("../web", import.meta.url)),
    uiEntry: ui.entry,
    uiAccessory: ui.accessory,
    uiLive: ui.live,
    notifications: "notifications" in manifest,
    ownwingInternal: env.OWNWING_ID_INTERNAL_URL?.trim() || undefined,
    app: { id: manifest.id, name: manifest.name, color: manifest.launcher.color, languages },
    signIn: signInFromEnv(env, { clientId: env.POMODORO_CLIENT_ID?.trim() || "pomodoro", publicUrl }),
  };
}
