// Actions (packages/contracts/ui/README.md § 4.5): the only side effects. A list runs in order, each waiting
// for the one before; one that fails stops the list, and its failure goes to the nearest `catch`,
// else a toast. The renderer's effects (navigation, dialogs, the clipboard) come in as a `Host`.
import type { Action, Actions, Animation, Json } from "@ownwing/sdk/ui";
import { Client, NetworkError, RefusedError, type Answer } from "./client.ts";
import type { ScreenController } from "./controller.ts";
import type { EnvStore } from "./env.ts";
import type { Connectivity } from "./cache.ts";
import { ev, evDeep, isLocalPath, isMap, truthyJson, warn, type Scope } from "./values.ts";
import { t } from "../i18n/index.ts";
import { clampDuration, fileNameFor, readLimited, saveBlob, shareBlob, TooLarge } from "./download.ts";
import { runCapture } from "./capture.ts";
import { notificationState } from "./env.ts";

export type Present = "push" | "sheet" | "fullScreen" | "replace";

export interface Host {
  navigate(to: string, present: Present): Promise<void> | void;
  back(): void;
  confirm(o: { title: string; message?: string; confirm?: string; cancel?: string; role?: string }): Promise<boolean>;
  /** One toast at a time (a new one replaces the last). `action` is its one button (revision 3, "Undo"); `duration` ms, already clamped to 2,000–10,000 */
  toast(message: string, style: "info" | "success" | "error", opts?: { action?: { label: string; run: () => void }; duration?: number }): void;
  open(url: string): void;
  share(o: { text?: string; url?: string; title?: string }): Promise<void>;
  copy(text: string): Promise<void>;
  scrollTo(id: string, anchor: "start" | "center" | "end", animate: boolean): void;
  /** A fresh check of the person: true when one is fresh now, false when the round trip started or was refused */
  stepUp(reason: string | undefined, resume: { actions: Actions; scope: Scope; block?: string }): Promise<boolean>;
  /** `http` with `replace`: the answer is a screen document drawn in place of this one */
  replaceScreen(doc: Json): void;
}

export interface ActionContext {
  ctrl: ScreenController;
  client: Client;
  host: Host;
  env: EnvStore;
  connectivity: Connectivity;
  /** what the block's place adds to the roots (item, box, form, event, result…) */
  extra: Scope;
  /** the block that runs it: one `http` per block at a time */
  block?: string;
}

const running = new Set<string>();

const scopeOf = (c: ActionContext): Scope => ({ ...c.extra, ...c.ctrl.scope() });
const str = (v: Json): string | undefined => (typeof v === "string" ? v : v === null ? undefined : String(v));

export async function runActions(actions: Actions | undefined, c: ActionContext): Promise<boolean> {
  if (!actions) return true;
  for (const a of Array.isArray(actions) ? actions : [actions]) {
    if (!(await runOne(a, c))) return false;
  }
  return true;
}

/** Runs one action; false: the list stops here. */
export async function runOne(a: Action, c: ActionContext): Promise<boolean> {
  const e = c.env.get();
  const val = (v: unknown) => ev(v, scopeOf(c), e);
  if ("if" in a && a.if !== undefined && !truthyJson(val(a.if))) return true;
  switch (a.do) {
    case "set": {
      const animate = a.animate as Animation | undefined;
      if (a.values) {
        const out: Record<string, Json> = {};
        for (const [k, v] of Object.entries(a.values)) out[k] = evDeep(v, scopeOf(c), e);
        c.ctrl.setMany(out, animate);
      } else if (a.state) c.ctrl.setState(a.state, evDeep(a.value, scopeOf(c), e), animate);
      return true;
    }
    case "refresh":
      await c.ctrl.refresh(a.sources);
      return true;
    case "more":
      await c.ctrl.more(a.source);
      return true;
    case "back":
      c.host.back();
      return true;
    case "navigate": {
      const to = val(a.to);
      if (!isLocalPath(to)) return fail(c, `navigate: not a path on this app`), false;
      await c.host.navigate(to, a.present ?? "push");
      return true;
    }
    case "open": {
      const url = val(a.url);
      if (typeof url !== "string" || !/^https:\/\//i.test(url)) return warn(`open: https:// only`), true;
      c.host.open(url);
      return true;
    }
    case "share":
      await c.host.share({ text: str(val(a.text)), url: str(val(a.url)), title: str(val(a.title)) });
      return true;
    case "copy": {
      await c.host.copy(str(val(a.text)) ?? "");
      const msg = a.toast === undefined ? null : str(val(a.toast));
      if (msg) c.host.toast(msg, "info");
      return true;
    }
    case "haptic":
      return true; // nothing on the web
    case "toast": {
      const label = a.action ? str(val(a.action.label)) : undefined;
      const act = a.action;
      c.host.toast(str(val(a.message)) ?? "", a.style ?? "info", {
        action: act && label ? { label, run: () => void runActions(act.action, c) } : undefined,
        duration: clampDuration(val(a.duration)),
      });
      return true;
    }
    case "capture": {
      const field = val(a.field);
      if (typeof field !== "string" || !runCapture(field)) warn(`capture: no photo field "${String(field)}" on this screen`);
      return true;
    }
    case "download":
      return download(a, c);
    case "scroll":
      c.host.scrollTo(String(val(a.to)), (a.anchor ?? "start") as "start", a.animate === undefined ? true : truthyJson(val(a.animate)));
      return true;
    case "confirm": {
      const ok = await c.host.confirm({
        title: str(val(a.title)) ?? "",
        message: str(val(a.message)),
        confirm: str(val(a.confirm)),
        cancel: str(val(a.cancel)),
        role: a.role,
      });
      if (!ok) return false;
      if (truthyJson(val(a.stepUp))) {
        const fresh = await c.host.stepUp(str(val(a.reason)), { actions: a.then, scope: c.extra, block: c.block });
        if (!fresh) return false;
      }
      return runActions(a.then, c);
    }
    case "http":
      return http(a, c);
    case "allowNotifications":
      return allowNotifications(a, c);
    default:
      warn(`unknown action "${(a as { do?: string }).do}": ignored`);
      return true;
  }
}

/** The browser's Notifications API as `allowNotifications` uses it (tests pass their own). */
export interface NotificationApi {
  permission: string;
  requestPermission(cb?: (p: string) => void): Promise<string> | void;
}

/**
 * `allowNotifications` (README § 4.5, revision 4): asks once, from the tap or key that ran the action: the browser
 * refuses a request made after an `await`, so `requestPermission` is called before anything awaits (the list runs its
 * first action synchronously). Already decided, or no API: the answer at once. Then `then` with
 * `result: {status: 200, body: {granted}}`; a request that throws goes to `catch`.
 */
export function allowNotifications(a: Extract<Action, { do: "allowNotifications" }>, c: ActionContext, N: NotificationApi | undefined = typeof Notification === "undefined" ? undefined : (Notification as unknown as NotificationApi)): Promise<boolean> {
  let asked: Promise<string>;
  try {
    if (!N) asked = Promise.resolve("unsupported");
    else if (N.permission !== "default") asked = Promise.resolve(N.permission);
    else
      asked = new Promise<string>((resolve, reject) => {
        // older Safari answers through the callback only; the rest return a promise (and may call both)
        const r = N.requestPermission((p) => resolve(p));
        if (r && typeof (r as Promise<string>).then === "function") (r as Promise<string>).then(resolve, reject);
      });
  } catch (err) {
    asked = Promise.reject(err);
  }
  return asked.then(
    (p) => {
      c.env.set({ notifications: notificationState(N ? { permission: p } : undefined) });
      const result: Json = { status: 200, body: { granted: p === "granted" } };
      return runActions(a.then, { ...c, extra: { ...c.extra, result } });
    },
    async () => {
      c.env.set({ notifications: notificationState(N) });
      const result: Json = { status: 0, body: { granted: false } };
      if (a.catch) await runActions(a.catch, { ...c, extra: { ...c.extra, result } });
      return false;
    },
  );
}

function fail(c: ActionContext, message: string) {
  warn(message);
  c.host.toast(t("ui.error.generic", "Something went wrong"), "error");
}

async function http(a: Extract<Action, { do: "http" }>, c: ActionContext): Promise<boolean> {
  const e = c.env.get();
  const sc = () => scopeOf(c);
  const path = ev(a.path, sc(), e);
  if (!isLocalPath(path)) return fail(c, `http: not a path on this app`), false;
  const method = (a.method ?? "POST").toUpperCase();
  const key = `${c.block ?? "?"}|${method} ${path}`;
  if (running.has(key)) return false; // one at a time per block: the second tap is ignored
  if (c.connectivity.offline && method !== "GET") {
    c.host.toast(t("ui.offline.action", "You're offline"), "error");
    return false;
  }
  running.add(key);
  if (a.busy) c.ctrl.setState(a.busy, true);
  try {
    const body = a.body === undefined ? undefined : evDeep(a.body, sc(), e);
    const payload = a.encoding === "multipart" ? multipart(body) : body;
    const reason = a.reason === undefined ? undefined : str(ev(a.reason, sc(), e));
    if (truthyJson(ev(a.stepUp, sc(), e))) {
      if (!(await c.host.stepUp(reason, { actions: a, scope: c.extra, block: c.block }))) return false;
    }
    const progress = a.progress && a.encoding === "multipart" ? a.progress : undefined;
    const send = () => c.client.request(path, { method, body: payload === undefined ? undefined : (payload as Json | FormData), onProgress: progress ? (f) => c.ctrl.setState(progress, f) : undefined });
    let res: Answer;
    try {
      res = await send();
      if (res.status === 403 && stepUpRequired(res)) {
        if (await c.host.stepUp(reason, { actions: a, scope: c.extra, block: c.block })) res = await send();
        else return false;
      }
    } catch (err) {
      if (!(err instanceof NetworkError) && !(err instanceof RefusedError)) throw err;
      const result: Json = { status: 0, body: { error: err instanceof RefusedError ? err.message : null } };
      return onFailure(a, c, result);
    }
    const result: Json = { status: res.status, body: res.body };
    if (!res.ok) return onFailure(a, c, result);
    if (a.replace) c.host.replaceScreen(res.body);
    if (a.refresh === true) await c.ctrl.refresh();
    else if (Array.isArray(a.refresh)) await c.ctrl.refresh(a.refresh);
    const inner: ActionContext = { ...c, extra: { ...c.extra, result } };
    return runActions(a.then, inner);
  } finally {
    running.delete(key);
    if (a.busy) c.ctrl.setState(a.busy, false);
    if (a.progress && a.encoding === "multipart") c.ctrl.setState(a.progress, null);
  }
}

/** `download` (README § 4.5): the file from the extension, kept or shared; held in memory only until handed over, never cached. */
async function download(a: Extract<Action, { do: "download" }>, c: ActionContext): Promise<boolean> {
  const e = c.env.get();
  const sc = () => scopeOf(c);
  const path = ev(a.path, sc(), e);
  if (!isLocalPath(path)) return fail(c, `download: not a path on this app`), false;
  const method = String(ev(a.method, sc(), e) ?? "GET").toUpperCase();
  const key = `${c.block ?? "?"}|download ${method} ${path}`;
  if (running.has(key)) return false;
  if (c.connectivity.offline) {
    c.host.toast(t("ui.offline.action", "You're offline"), "error");
    return false;
  }
  running.add(key);
  const setProgress = (v: Json) => a.progress && c.ctrl.setState(a.progress, v);
  try {
    const body = a.body === undefined ? undefined : evDeep(a.body, sc(), e);
    const reason = a.reason === undefined ? undefined : str(ev(a.reason, sc(), e));
    if (truthyJson(ev(a.stepUp, sc(), e))) {
      if (!(await c.host.stepUp(reason, { actions: a, scope: c.extra, block: c.block }))) return false;
    }
    const send = () => c.client.raw(path, { method, body });
    let res: Response;
    try {
      res = await send();
      if (res.status === 403 && (res.headers.get("X-OwnWing-Step-Up-Required") === "1" || (await res.clone().text().then((x) => /"stepUp"\s*:\s*true/.test(x), () => false)))) {
        if (await c.host.stepUp(reason, { actions: a, scope: c.extra, block: c.block })) res = await send();
        else return false;
      }
    } catch (err) {
      if (!(err instanceof NetworkError) && !(err instanceof RefusedError)) throw err;
      return downloadFailed(a, c, { status: 0, body: { error: err instanceof RefusedError ? err.message : null } });
    }
    if (!res.ok) {
      let parsed: Json = null;
      try {
        parsed = JSON.parse(await res.text()) as Json;
      } catch {
        parsed = null;
      }
      return downloadFailed(a, c, { status: res.status, body: parsed });
    }
    let blob: Blob;
    try {
      setProgress(0);
      blob = await readLimited(res, setProgress);
    } catch (err) {
      if (err instanceof TooLarge) return downloadFailed(a, c, { status: res.status, body: { error: t("ui.download.tooLarge", "This file is too large to download (200 MB at most)") } });
      return downloadFailed(a, c, { status: 0, body: { error: null } });
    }
    const name = fileNameFor(res.headers.get("Content-Disposition"), a.filename === undefined ? undefined : str(ev(a.filename, sc(), e)), path);
    if (a.mode === "share") {
      const shared = await shareBlob(blob, name);
      if (shared === "cancelled") return true; // stops quietly
      if (shared === false) saveBlob(blob, name);
    } else saveBlob(blob, name);
    const result: Json = { status: res.status, body: { filename: name, size: blob.size } };
    return runActions(a.then, { ...c, extra: { ...c.extra, result } });
  } finally {
    running.delete(key);
    setProgress(null);
  }
}

function downloadFailed(a: Extract<Action, { do: "download" }>, c: ActionContext, result: { status: number; body: Json }) {
  return onFailure(a as never, c, result as Json);
}

const stepUpRequired = (r: Answer) => (isMap(r.body) && r.body.stepUp === true) || r.headers.get("X-OwnWing-Step-Up-Required") === "1";

async function onFailure(a: Extract<Action, { do: "http" }>, c: ActionContext, result: Json): Promise<boolean> {
  const inner: ActionContext = { ...c, extra: { ...c.extra, result } };
  if (a.catch) {
    await runActions(a.catch, inner);
    return false;
  }
  const r = result as { status: number; body: Json };
  const msg = isMap(r.body) && typeof r.body.error === "string" ? r.body.error : r.status === 0
    ? t("ui.error.unreachable", "Couldn't reach {app}", { app: appName(c.env) })
    : t("ui.error.generic", "Something went wrong");
  c.host.toast(msg, "error");
  return false;
}

export const appName = (env: EnvStore): string => {
  const app = env.get().app;
  return isMap(app as Json) && typeof (app as Record<string, Json>).name === "string" ? ((app as Record<string, Json>).name as string) : "";
};

// ---- multipart: the body names the form's file fields (README § 4.3), the bytes come from the inputs ----

/** The files the form's `file`/`photo` fields hold, by `name|size|type`: filled by the field blocks. */
export const fileRegistry = new Map<string, File>();
export const fileKey = (f: { name: string; size: number; type: string }) => `${f.name}|${f.size}|${f.type}`;

function multipart(body: Json | undefined): FormData {
  const fd = new FormData();
  if (!isMap(body)) return fd;
  for (const [k, v] of Object.entries(body)) {
    const files = Array.isArray(v) ? v.map((x) => (isMap(x) ? fileRegistry.get(fileKey(x as { name: string; size: number; type: string })) : undefined)) : [];
    if (Array.isArray(v) && v.length && files.every(Boolean)) for (const f of files) fd.append(k, f!);
    else if (v !== null) fd.append(k, typeof v === "string" ? v : JSON.stringify(v));
  }
  return fd;
}
