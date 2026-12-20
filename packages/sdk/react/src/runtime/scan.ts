// The `scanner` block's logic without React (packages/contracts/ui/README.md § 4.13, revision 5): the formats by each
// detector's names, which code to report ("once while it stays in view"), one camera at a time, and the detectors
// themselves: the browser's BarcodeDetector where it reads every asked format, else zxing-wasm (a lazy chunk whose
// .wasm comes from the renderer's own /assets/, never a CDN).
import { BARCODE_FORMATS, DEFAULT_BARCODE_FORMATS, normalizeBarcode, type BarcodeFormat, type ScannedCode } from "@ownwing/sdk/ui";

/** How long a reported code may be out of view and still not be reported again (ms). */
export const GONE_MS = 1500;
/** At most this many reads a second. */
export const READS_PER_SECOND = 8;

/** The block's `formats`, known names only, each once; the product codes when it gives none. */
export function formatsOf(v: unknown): BarcodeFormat[] {
  const list = Array.isArray(v) ? v.filter((f): f is BarcodeFormat => (BARCODE_FORMATS as readonly string[]).includes(f as string)) : [];
  return list.length ? [...new Set(list)] : [...DEFAULT_BARCODE_FORMATS];
}

/** "Once while it stays in view" (§ 4.13): feed each frame's codes; it answers the one to report, or null. */
export class SeenCodes {
  private last: string | null = null;
  private at = 0;
  frame(codes: readonly string[], now: number, reporting: boolean): string | null {
    let out: string | null = null;
    for (const c of codes) {
      if (c === this.last && now - this.at <= GONE_MS) {
        this.at = now;
        continue;
      }
      if (reporting && out === null) out = c;
    }
    if (out !== null) {
      this.last = out;
      this.at = now;
    }
    return out;
  }
}

/** The browser's BarcodeDetector names. */
export const DETECTOR_NAMES: Record<BarcodeFormat, string> = {
  ean13: "ean_13", ean8: "ean_8", upca: "upc_a", upce: "upc_e", code128: "code_128", code39: "code_39", code93: "code_93",
  itf: "itf", codabar: "codabar", qr: "qr_code", dataMatrix: "data_matrix", pdf417: "pdf417", aztec: "aztec",
};
/** zxing-wasm's names (its `formats` option). */
export const ZXING_NAMES: Record<BarcodeFormat, string> = {
  ean13: "EAN13", ean8: "EAN8", upca: "UPCA", upce: "UPCE", code128: "Code128", code39: "Code39", code93: "Code93",
  itf: "ITF", codabar: "Codabar", qr: "QRCode", dataMatrix: "DataMatrix", pdf417: "PDF417", aztec: "Aztec",
};

/** A BarcodeDetector result's format, by the document's name (null: one the document has no name for). */
export function fromDetector(name: string): BarcodeFormat | null {
  for (const [k, v] of Object.entries(DETECTOR_NAMES)) if (v === name) return k as BarcodeFormat;
  return null;
}

/** A zxing-wasm result's format (its canonical format and family) by the document's name. */
export function fromZxing(format: string, symbology: string): BarcodeFormat | null {
  switch (format) {
    case "EAN13":
    case "ISBN":
      return "ean13";
    case "EAN8":
      return "ean8";
    case "UPCA":
      return "upca";
    case "UPCE":
      return "upce";
    case "QRCode":
    case "QRCodeModel1":
    case "QRCodeModel2":
      return "qr";
    default:
  }
  switch (symbology) {
    case "Code128":
      return "code128";
    case "Code39":
      return format === "Code32" || format === "PZN" ? null : "code39";
    case "Code93":
      return "code93";
    case "ITF":
      return "itf";
    case "Codabar":
      return "codabar";
    case "DataMatrix":
      return "dataMatrix";
    case "PDF417":
      return format === "MicroPDF417" ? null : "pdf417";
    case "Aztec":
      return format === "AztecRune" ? null : "aztec";
    default:
      return null;
  }
}

/** One raw read, the detector's text and the document's format name. */
export interface RawRead {
  text: string;
  format: BarcodeFormat;
}

/** The codes of one frame as the scanner reports them: normalized, dropped when `normalizeBarcode` says so, each once. */
export function reportable(reads: readonly RawRead[], formats: readonly BarcodeFormat[]): ScannedCode[] {
  const out: ScannedCode[] = [];
  for (const r of reads) {
    const n = normalizeBarcode(r.text, r.format, formats);
    if (n && !out.some((o) => o.code === n.code)) out.push(n);
  }
  return out;
}

/** Reads one frame of a video. */
export type Detect = (source: HTMLVideoElement | HTMLCanvasElement) => Promise<RawRead[]>;

interface NativeDetector {
  detect(source: CanvasImageSource): Promise<{ rawValue: string; format: string }[]>;
}
interface NativeDetectorClass {
  new (opts: { formats: string[] }): NativeDetector;
  getSupportedFormats(): Promise<string[]>;
}

/** The browser's own detector, when it reads every asked format; else null. */
export async function nativeDetector(formats: readonly BarcodeFormat[], g: { BarcodeDetector?: unknown } = globalThis as never): Promise<Detect | null> {
  const D = g.BarcodeDetector as NativeDetectorClass | undefined;
  if (typeof D !== "function" || typeof D.getSupportedFormats !== "function") return null;
  let supported: string[];
  try {
    supported = await D.getSupportedFormats();
  } catch {
    return null;
  }
  const names = formats.map((f) => DETECTOR_NAMES[f]);
  if (!names.every((n) => supported.includes(n))) return null;
  const d = new D({ formats: names });
  return async (source) => {
    const found = await d.detect(source);
    return found.flatMap((r) => {
      const format = fromDetector(r.format);
      return format ? [{ text: r.rawValue, format }] : [];
    });
  };
}

/** zxing-wasm on the frame's pixels (drawn into a canvas the caller keeps). */
export async function zxingDetector(formats: readonly BarcodeFormat[]): Promise<Detect> {
  const [{ prepareZXingModule, readBarcodes }, { default: wasmUrl }] = await Promise.all([import("zxing-wasm/reader"), import("zxing-wasm/reader/zxing_reader.wasm?url")]);
  prepareZXingModule({ overrides: { locateFile: (path: string, prefix: string) => (path.endsWith(".wasm") ? wasmUrl : prefix + path) } });
  const options = { formats: formats.map((f) => ZXING_NAMES[f]) as never[], tryHarder: true, tryRotate: true, maxNumberOfSymbols: 4 };
  let canvas: HTMLCanvasElement | null = null;
  return async (source) => {
    let c: HTMLCanvasElement;
    if (source instanceof HTMLCanvasElement) c = source;
    else {
      const w = source.videoWidth;
      const h = source.videoHeight;
      if (!w || !h) return [];
      // read at most 1280 wide: enough for a barcode at arm's length, and fast
      const scale = Math.min(1, 1280 / w);
      canvas ??= document.createElement("canvas");
      canvas.width = Math.round(w * scale);
      canvas.height = Math.round(h * scale);
      c = canvas;
      c.getContext("2d", { willReadFrequently: true })!.drawImage(source, 0, 0, c.width, c.height);
    }
    const data = c.getContext("2d", { willReadFrequently: true })!.getImageData(0, 0, c.width, c.height);
    const found = await readBarcodes(data, options);
    return found.flatMap((r) => {
      if (!r.isValid) return [];
      const format = fromZxing(String(r.format), String(r.symbology));
      return format ? [{ text: r.text, format }] : [];
    });
  };
}

/** The detector for these formats: the browser's own, else zxing-wasm. */
export async function detectorFor(formats: readonly BarcodeFormat[]): Promise<Detect> {
  return (await nativeDetector(formats)) ?? zxingDetector(formats);
}

/** One camera at a time (§ 4.13): the first scanner drawn holds it. */
let holder: symbol | null = null;
const waiting = new Set<() => void>();
export function claimCamera(who: symbol): boolean {
  if (holder === null || holder === who) {
    holder = who;
    return true;
  }
  return false;
}
export function releaseCamera(who: symbol): void {
  if (holder !== who) return;
  holder = null;
  for (const w of waiting) w();
}
/** Called when the camera is free again; returns the unsubscribe function. */
export function onCameraFree(fn: () => void): () => void {
  waiting.add(fn);
  return () => waiting.delete(fn);
}

/** Whether this browser can open a camera at all (a secure page with getUserMedia). */
export const cameraPossible = (): boolean => typeof window !== "undefined" && window.isSecureContext !== false && !!navigator.mediaDevices?.getUserMedia;

/** What the browser says about the camera permission, when it says: "granted", "denied", "prompt" or null (unknown). */
export async function cameraPermission(): Promise<"granted" | "denied" | "prompt" | null> {
  try {
    const p = await navigator.permissions?.query({ name: "camera" as PermissionName });
    return p ? (p.state as "granted" | "denied" | "prompt") : null;
  } catch {
    return null;
  }
}
