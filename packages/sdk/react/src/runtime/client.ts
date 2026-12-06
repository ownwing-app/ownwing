// The renderer's requests to the extension (packages/contracts/ui/README.md § 1): its own address only, the
// headers every request carries, JSON or multipart bodies, a 4 MiB answer limit, and the Server-Sent
// Events stream of a screen.
import { isLocalPath } from "./values.ts";
import type { Json } from "@ownwing/sdk/ui";

export const MEDIA_TYPE = "application/vnd.ownwing.ui+json";
export const MAX_ANSWER = 4 * 1024 * 1024;

/** The extension couldn't be reached (no connection, a reset, a timeout). */
export class NetworkError extends Error {}
/** A refused request: another host, an answer that is too large. */
export class RefusedError extends Error {}

export interface Answer {
  status: number;
  ok: boolean;
  body: Json;
  headers: Headers;
}

export interface ClientOptions {
  /** where the extension answers; "" is this origin (the web renderer runs on the extension's own) */
  base?: string;
  locale: () => string;
  timeZone: string;
  fetch?: typeof fetch;
  /** 401: a chance to renew the session once; the request is repeated when it gives true */
  renew?: () => Promise<boolean>;
  /** a 401 that stayed a 401: show OwnWing's signed-out screen */
  onSignedOut?: () => void;
  /** every answer or failure, for the offline mark */
  onReach?: (reached: boolean) => void;
  /** a request other than GET succeeded: the accessory refreshes (README § 2.1) */
  onWrite?: () => void;
  /** an event arrived on a screen's stream: the live activity is fetched again (README § 2.2) */
  onEvent?: (name: string) => void;
  /** tests: another XMLHttpRequest (uploads with progress) */
  xhr?: typeof XMLHttpRequest;
}

export interface RequestInit2 {
  method?: string;
  body?: Json | FormData;
  signal?: AbortSignal;
  /** a multipart body goes out with XMLHttpRequest and reports 0–1 here (revision 3, `http.progress`) */
  onProgress?: (fraction: number) => void;
}

export class Client {
  constructor(private o: ClientOptions) {}

  headers(extra: Record<string, string> = {}): Record<string, string> {
    return {
      "Accept-Language": this.o.locale(),
      "X-OwnWing-Time-Zone": this.o.timeZone,
      "X-OwnWing-UI": "1",
      "X-OwnWing-Platform": "web",
      ...extra,
    };
  }

  url(path: string): string {
    if (!isLocalPath(path)) throw new RefusedError(`not a path on this app: ${String(path).slice(0, 60)}`);
    return (this.o.base ?? "") + path;
  }

  async request(path: string, init: RequestInit2 = {}, retried = false): Promise<Answer> {
    const a = await this.request0(path, init, retried);
    if (a.ok && (init.method ?? "GET").toUpperCase() !== "GET") this.o.onWrite?.();
    return a;
  }

  private async request0(path: string, init: RequestInit2 = {}, retried = false): Promise<Answer> {
    const url = this.url(path);
    const method = init.method ?? "GET";
    const headers = this.headers({ Accept: `${MEDIA_TYPE}, application/json` });
    let body: BodyInit | undefined;
    if (init.body instanceof FormData) body = init.body;
    else if (init.body !== undefined && method !== "GET") {
      headers["Content-Type"] = "application/json";
      body = JSON.stringify(init.body);
    }
    if (init.onProgress && init.body instanceof FormData) {
      const a = await this.upload(url, method, headers, init.body, init.onProgress, init.signal);
      if (a.status === 401 && !retried && this.o.renew && (await this.o.renew())) return this.request0(path, init, true);
      if (a.status === 401) this.o.onSignedOut?.();
      return a;
    }
    let res: Response;
    try {
      res = await (this.o.fetch ?? fetch)(url, { method, headers, body, signal: init.signal, credentials: "same-origin" });
    } catch (e) {
      if ((e as Error).name === "AbortError") throw e;
      this.o.onReach?.(false);
      throw new NetworkError((e as Error).message);
    }
    this.o.onReach?.(true);
    if (res.status === 401 && !retried && this.o.renew && (await this.o.renew())) return this.request0(path, init, true);
    if (res.status === 401) this.o.onSignedOut?.();
    const text = await res.text();
    if (text.length > MAX_ANSWER) throw new RefusedError("This answer is too large");
    let parsed: Json = null;
    if (text) {
      try {
        parsed = JSON.parse(text) as Json;
      } catch {
        parsed = null;
      }
    }
    return { status: res.status, ok: res.ok, body: parsed, headers: res.headers };
  }

  /** The same request, answered as the raw `Response` (a download streams it): headers, 401 and reach handled as `request` does; the status is the caller's to judge. */
  async raw(path: string, init: RequestInit2 = {}, retried = false): Promise<Response> {
    const url = this.url(path);
    const method = init.method ?? "GET";
    const headers = this.headers({ Accept: "*/*" });
    let body: BodyInit | undefined;
    if (init.body !== undefined && method !== "GET") {
      headers["Content-Type"] = "application/json";
      body = JSON.stringify(init.body);
    }
    let res: Response;
    try {
      res = await (this.o.fetch ?? fetch)(url, { method, headers, body, signal: init.signal, credentials: "same-origin" });
    } catch (e) {
      if ((e as Error).name === "AbortError") throw e;
      this.o.onReach?.(false);
      throw new NetworkError((e as Error).message);
    }
    this.o.onReach?.(true);
    if (res.status === 401 && !retried && this.o.renew && (await this.o.renew())) return this.raw(path, init, true);
    if (res.status === 401) this.o.onSignedOut?.();
    return res;
  }

  private upload(url: string, method: string, headers: Record<string, string>, body: FormData, onProgress: (f: number) => void, signal?: AbortSignal): Promise<Answer> {
    return new Promise((resolve, reject) => {
      const X = this.o.xhr ?? XMLHttpRequest;
      const xhr = new X();
      xhr.open(method, url);
      for (const [k, v] of Object.entries(headers)) xhr.setRequestHeader(k, v);
      xhr.withCredentials = true;
      xhr.upload.onprogress = (e) => {
        if (e.lengthComputable && e.total > 0) onProgress(Math.min(1, e.loaded / e.total));
      };
      xhr.onerror = xhr.ontimeout = () => {
        this.o.onReach?.(false);
        reject(new NetworkError("upload failed"));
      };
      xhr.onabort = () => reject(Object.assign(new Error("aborted"), { name: "AbortError" }));
      xhr.onload = () => {
        this.o.onReach?.(true);
        const text = xhr.responseText ?? "";
        if (text.length > MAX_ANSWER) return reject(new RefusedError("This answer is too large"));
        let parsed: Json;
        try {
          parsed = text ? (JSON.parse(text) as Json) : null;
        } catch {
          parsed = null;
        }
        resolve({ status: xhr.status, ok: xhr.status >= 200 && xhr.status < 300, body: parsed, headers: parseHeaders(xhr.getAllResponseHeaders()) });
      };
      signal?.addEventListener("abort", () => xhr.abort());
      xhr.send(body);
    });
  }

  /** The event names of a Server-Sent Events stream until it ends or `signal` aborts. */
  async stream(path: string, onEvent: (name: string) => void, signal: AbortSignal): Promise<void> {
    const res = await (this.o.fetch ?? fetch)(this.url(path), {
      headers: this.headers({ Accept: "text/event-stream" }),
      signal,
      credentials: "same-origin",
    });
    if (!res.ok || !res.body) throw new NetworkError(`events: ${res.status}`);
    const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
    let buf = "";
    let name = "message";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      buf += value;
      let i: number;
      while ((i = buf.search(/\r?\n/)) >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(buf[i] === "\r" && buf[i + 1] === "\n" ? i + 2 : i + 1);
        if (line === "") {
          onEvent(name);
          this.o.onEvent?.(name);
          name = "message";
        } else if (line.startsWith("event:")) name = line.slice(6).trim();
      }
    }
  }
}

function parseHeaders(raw: string): Headers {
  const h = new Headers();
  for (const line of raw.trim().split(/\r?\n/)) {
    const i = line.indexOf(":");
    if (i > 0) h.append(line.slice(0, i).trim(), line.slice(i + 1).trim());
  }
  return h;
}
