// @ownwing/sdk/ui: the adaptive UI's core (packages/contracts/ui/README.md): screen document types, the
// validator, the expression evaluator. Browser-safe, no dependencies; the web renderer and the
// SDK's builders stand on it.
export * from "./types.js";
export { validateDocument, validateAccessory, validateLive, validate, assertValid, assertValidAccessory, assertValidLive, formatProblems, ScreenInvalid, schema, DOCUMENT_LIMITS, LIVE_LIMITS, ROOTS, type Problem, type Validation } from "./validate.js";
export { evaluate, parse, ParseError, truthy, equal, str, typeOf, HELPERS, HELPER_NAMES, LIMITS, type Env, type Json, type Parsed, type Result, type Warning, type WarningCode } from "./expr.js";
export { DATE_STYLES } from "./format.js";
export * from "./builders.js";
export { formatDurationMs, DURATION_FORMATS, MAX_DURATION_MS } from "./format.js";
export { timerMillis, timerShownMillis, timerText, nextChange, nextSecond, ringFraction, type TimerSpec, type RingSpec } from "./timer.js";
export { checkFill, isColorValue, parseHex, relativeLuminance, colorLuminance, fillLuminance, inkOn, INK_ON, INK_THRESHOLD, COLOR_TOKEN_NAMES, PATTERN_DEFAULTS, type FillCheck, type RGBA, type ResolveColor } from "./fill.js";
export { htmlToRichText, markdownToRichText, safeHref, safeColor, decodeEntities, MAX_INPUT, type RichTextOptions } from "./richtext.js";
export { parseShortcut, normalizeShortcut, REFUSED_SHORTCUTS, SHORTCUT_KEYS, MAX_SHORTCUTS, type ShortcutParse, type ShortcutRefusal, type ShortcutStep } from "./shortcut.js";
export { pathProblem } from "./pathdata.js";
export { normalizeBarcode, barcodeChecks, gtinCheckDigit, upceToUpca, BARCODE_FORMATS, DEFAULT_BARCODE_FORMATS, MAX_BARCODE_TEXT, type BarcodeFormat, type ScannedCode } from "./barcode.js";
export { richTextProblems, RICHTEXT_LIMITS } from "./richtext-limits.js";
