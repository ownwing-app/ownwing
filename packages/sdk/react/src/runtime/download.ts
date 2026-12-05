// The `download` action's pure parts and its browser hand-off (packages/contracts/ui/README.md § 4.5, revision 3).

/** At most 200 MiB, streamed; never in the offline cache. */
export const MAX_DOWNLOAD = 200 * 1024 * 1024;

/** The filename of a `Content-Disposition` header (`filename*=UTF-8''…` wins over `filename=`), or null. Path parts are dropped. */
export function dispositionName(header: string | null | undefined): string | null {
  if (!header) return null;
  let name: string | null = null;
  const star = /filename\*\s*=\s*([^']*)'[^']*'([^;]+)/i.exec(header);
  if (star) {
    try {
      name = decodeURIComponent(star[2]!.trim());
    } catch {
      name = null;
    }
  }
  if (name === null) {
    const q = /filename\s*=\s*"((?:[^"\\]|\\.)*)"/i.exec(header);
    const bare = /filename\s*=\s*([^;"\s]+)/i.exec(header);
    name = q ? q[1]!.replace(/\\(.)/g, "$1") : bare ? bare[1]! : null;
  }
  return clean(name);
}

function clean(name: string | null): string | null {
  if (name === null) return null;
  const last = name.split(/[\\/]/).pop() ?? "";
  // eslint-disable-next-line no-control-regex
  const n = last.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  return n && n !== "." && n !== ".." ? n : null;
}

/** The name the file is kept under: the answer's, else the action's `filename`, else the path's last part, else "download". */
export function fileNameFor(header: string | null | undefined, filename: string | undefined, path: string): string {
  const last = path.split("?")[0]!.split("#")[0]!.split("/").filter(Boolean).pop();
  let decoded = last ?? null;
  if (decoded) {
    try {
      decoded = decodeURIComponent(decoded);
    } catch {
      /* keep it */
    }
  }
  return dispositionName(header) ?? clean(filename ?? null) ?? clean(decoded) ?? "download";
}

/** A toast's time (ms): 2,000–10,000; `undefined` leaves it to the host's default. */
export function clampDuration(v: unknown): number | undefined {
  return typeof v === "number" && Number.isFinite(v) ? Math.min(10000, Math.max(2000, Math.round(v))) : undefined;
}

/** Reads a response's body into a Blob, calling `onProgress` (0–1, only when the length is known); throws `TooLarge` over the limit. */
export class TooLarge extends Error {}
export async function readLimited(res: Response, onProgress?: (p: number) => void, limit = MAX_DOWNLOAD): Promise<Blob> {
  const total = Number(res.headers.get("Content-Length") ?? NaN);
  if (Number.isFinite(total) && total > limit) {
    void res.body?.cancel().catch(() => {});
    throw new TooLarge();
  }
  const type = res.headers.get("Content-Type") ?? "application/octet-stream";
  if (!res.body) return new Blob([await res.arrayBuffer()], { type });
  const reader = res.body.getReader();
  const parts: Uint8Array<ArrayBuffer>[] = [];
  let got = 0;
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    got += value.byteLength;
    if (got > limit) {
      void reader.cancel().catch(() => {});
      throw new TooLarge();
    }
    parts.push(value as Uint8Array<ArrayBuffer>);
    if (onProgress && Number.isFinite(total) && total > 0) onProgress(Math.min(1, got / total));
  }
  return new Blob(parts, { type });
}

/** Keeps the file: a Blob behind a link with `download`, revoked at once after the click. */
export function saveBlob(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.rel = "noopener";
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 30_000);
}

/** The share sheet with the file; false when this browser can't share files (the caller saves instead), "cancelled" when the person closed it. */
export async function shareBlob(blob: Blob, name: string): Promise<boolean | "cancelled"> {
  const file = new File([blob], name, { type: blob.type });
  if (typeof navigator.canShare !== "function" || !navigator.canShare({ files: [file] })) return false;
  try {
    await navigator.share({ files: [file], title: name });
    return true;
  } catch (e) {
    if ((e as Error).name === "AbortError") return "cancelled";
    return false;
  }
}
