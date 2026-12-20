// What a `scanner` block reports (packages/contracts/ui/README.md § 4.13, revision 5): the one rule every renderer
// applies to what its camera's detector read, held equal by `barcodes` in packages/contracts/ui/vectors.json
// (the iPhone's port is UICore/Barcode.swift, Android's adaptive/Barcode.kt).

/** Every format a scanner can read, by the name the document uses. */
export const BARCODE_FORMATS = ["ean13", "ean8", "upca", "upce", "code128", "code39", "code93", "itf", "codabar", "qr", "dataMatrix", "pdf417", "aztec"] as const;
export type BarcodeFormat = (typeof BARCODE_FORMATS)[number];

/** What a scanner reads when the block gives no `formats`: the retail product codes. */
export const DEFAULT_BARCODE_FORMATS: readonly BarcodeFormat[] = ["ean13", "ean8", "upca", "upce"];

/** The longest text a scanner reports (code points); a longer read is dropped. */
export const MAX_BARCODE_TEXT = 4096;

export interface ScannedCode {
  code: string;
  format: BarcodeFormat;
}

const DIGITS: Partial<Record<BarcodeFormat, number>> = { ean13: 13, ean8: 8, upca: 12, upce: 8 };

/** The GS1 check digit of `body` (the digits before the check digit): weights 3, 1, 3… from the right. */
export function gtinCheckDigit(body: string): number {
  let sum = 0;
  for (let i = 0; i < body.length; i++) sum += Number(body[body.length - 1 - i]) * (i % 2 === 0 ? 3 : 1);
  return (10 - (sum % 10)) % 10;
}

/** A UPC-E code (8 digits: number system 0 or 1, six digits, the check digit) written out as its UPC-A, or null. */
export function upceToUpca(code: string): string | null {
  if (!/^[01][0-9]{7}$/.test(code)) return null;
  const n = code[0]!;
  const d = code.slice(1, 7);
  const c = code[7]!;
  const last = d[5]!;
  let body: string;
  if (last <= "2") body = `${n}${d[0]}${d[1]}${last}0000${d[2]}${d[3]}${d[4]}`;
  else if (last === "3") body = `${n}${d[0]}${d[1]}${d[2]}00000${d[3]}${d[4]}`;
  else if (last === "4") body = `${n}${d[0]}${d[1]}${d[2]}${d[3]}00000${d[4]}`;
  else body = `${n}${d.slice(0, 5)}0000${last}`;
  return body + c;
}

/** Whether a numeric code of this format has the right length and check digit. */
export function barcodeChecks(code: string, format: "ean13" | "ean8" | "upca" | "upce"): boolean {
  if (code.length !== DIGITS[format] || !/^[0-9]+$/.test(code)) return false;
  const full = format === "upce" ? upceToUpca(code) : code;
  if (full === null) return false;
  return gtinCheckDigit(full.slice(0, -1)) === Number(full[full.length - 1]);
}

/**
 * What the scanner reports for a read: `text` as the detector gave it, `format` by the document's name, `formats` the
 * block's list (absent or empty: the product codes). Null when it isn't reported: a format the block doesn't ask for,
 * a product code with a wrong length or check digit, an empty text or one longer than 4,096 code points. A UPC-A is an
 * EAN-13 that starts with 0, and detectors differ in which they say (Apple's never says UPC-A): an EAN-13 starting with
 * 0 is reported as the UPC-A (its last 12 digits) when the block asks for `upca`, and a UPC-A as the EAN-13 (a 0 in
 * front) when the block asks for `ean13` and not `upca`.
 */
export function normalizeBarcode(text: string, format: string, formats?: readonly string[] | null): ScannedCode | null {
  const wanted = new Set<string>(formats && formats.length ? formats : DEFAULT_BARCODE_FORMATS);
  if (!(BARCODE_FORMATS as readonly string[]).includes(format)) return null;
  if (format === "ean13" || format === "upca" || format === "ean8" || format === "upce") {
    if (!barcodeChecks(text, format)) return null;
    if (format === "ean13" && text[0] === "0" && wanted.has("upca")) return { code: text.slice(1), format: "upca" };
    if (format === "upca" && !wanted.has("upca") && wanted.has("ean13")) return { code: `0${text}`, format: "ean13" };
    return wanted.has(format) ? { code: text, format } : null;
  }
  if (!wanted.has(format)) return null;
  const length = [...text].length;
  if (length === 0 || length > MAX_BARCODE_TEXT) return null;
  return { code: text, format: format as BarcodeFormat };
}
