import { useState } from "react";

/** OwnWing's logo ("home") and the apps' logos, each its symbol on a tile of its colour (docs/brand/system):
 * "app" any other app, "site" a protected site (a padlock), "settings" OwnWing's own Settings among them. */
export type MarkKind = "home" | "photos" | "files" | "notes" | "calendar" | "reminders" | "contacts" | "app" | "site" | "settings";

const kinds: string[] = ["photos", "files", "notes", "calendar", "reminders", "contacts"];

/** The mark for an application id; "home" for OwnWing itself (its phone app, OwnWing; `ownwing`,
 * its own notifications' app), "app" for any other. */
export function markFor(id: string): MarkKind {
  if (id === "ownwing" || id === "ownwing-ios" || id === "ownwing-id") return "home";
  return (kinds.includes(id) ? id : "app") as MarkKind;
}

/** Where a mark's drawing is: OwnWing's own files, or an extension's icon from its manifest, which OwnWing serves. */
export const markSrc = (kind: MarkKind, id = "") => (kind === "home" ? "/mark.svg" : kind === "app" && id ? `/icons/ext/${encodeURIComponent(id)}.svg` : `/icons/${kind}.svg`);

export function Mark({ kind, size = 40, className }: { kind: MarkKind; size?: number; className?: string }) {
  return <img src={markSrc(kind)} width={size} height={size} alt="" className={className} style={{ display: "block", flex: "none" }} />;
}

/** An app's logo: a core app's own; an extension's icon. One with none: its first letter on its launcher
 * colour when `name` and `color` are given (the same tile on the phones), else the "app" tile. `site`: a
 * protected site's padlock; `plain`: never look for an icon (the phone). */
export function AppMark({ id, size = 40, plain = false, site = false, name, color }: { id: string; size?: number; plain?: boolean; site?: boolean; name?: string; color?: string }) {
  const [missing, setMissing] = useState(false);
  const kind = site ? "site" : markFor(id);
  if (kind !== "app" || plain || missing) {
    return kind === "app" && name && isColor(color) ? <LetterMark name={name} color={color} size={size} /> : <Mark kind={kind} size={size} />;
  }
  return (
    <img src={markSrc("app", id)} width={size} height={size} alt="" style={{ borderRadius: "25%", display: "block", flex: "none" }} onError={() => setMissing(true)} />
  );
}

/** An app with no icon of its own: its first letter in ink on a tile of its colour, with the family's line. */
export function LetterMark({ name, color, size = 40 }: { name: string; color: string; size?: number }) {
  return (
    <span aria-hidden className="letter-mark" style={{ width: size, height: size, borderRadius: "25%", borderWidth: Math.max(1, size * 0.038), background: piece(color), fontSize: size * 0.52 }}>
      {letterOf(name)}
    </span>
  );
}

export const letterOf = (name: string) => [...name.trim()][0]?.toLocaleUpperCase() ?? "?";
export const isColor = (c?: string): c is string => !!c && /^#[0-9a-f]{6}$/i.test(c);

const channels = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
/** A launcher colour as a bright piece: one too dark to carry ink is lightened until it does (docs/brand/system/tokens.mjs `app`). */
export function piece(color: string): string {
  const light = (c: number[]) => {
    const [r, g, b] = c.map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ink = light(channels("#14183D"));
  const from = channels(color);
  for (let w = 0; ; w += 0.02) {
    const c = from.map((v) => v + (255 - v) * w);
    if ((light(c) + 0.05) / (ink + 0.05) >= 4.5) return `rgb(${c.map(Math.round).join(" ")})`;
  }
}

export type GlyphKind =
  | "faceid" | "touchid" | "key" | "phone" | "tablet" | "laptop" | "desktop" | "globe" | "arrow" | "plus" | "lock" | "out" | "contrast" | "check" | "apps"
  | "chevron" | "back" | "updown" | "person" | "people" | "gear" | "server" | "clock" | "shield" | "info" | "x" | "alert" | "link" | "hand" | "code" | "tag" | "copy" | "list" | "timer" | "door" | "badge" | "asterisk" | "bell";

export function Glyph({ kind, size = 20, weight = 1.8 }: { kind: GlyphKind; size?: number; weight?: number }) {
  const p = { fill: "none", stroke: "currentColor", strokeWidth: weight, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden style={{ display: "block", flex: "none" }}>
      {kind === "faceid" && (
        <g {...p}>
          <path d="M3 8V6a3 3 0 0 1 3-3h2M16 3h2a3 3 0 0 1 3 3v2M21 16v2a3 3 0 0 1-3 3h-2M8 21H6a3 3 0 0 1-3-3v-2" />
          <path d="M9 9v1.5M15 9v1.5M12 9v4.5h-1M9.5 16.5c1.4 1 3.6 1 5 0" />
        </g>
      )}
      {kind === "touchid" && (
        <g {...p}>
          <path d="M6.5 6.2A8 8 0 0 1 20 12v1.5M4 12a8 8 0 0 1 .9-3.7M4 15.5V12" />
          <path d="M8 18.5V12a4 4 0 0 1 8 0v3M16 18v2M12 12v8.5" />
        </g>
      )}
      {kind === "key" && (
        <g {...p}>
          <circle cx="8" cy="15" r="4" />
          <path d="M11 12l8-8M16 7l2 2M14 9l2 2" />
        </g>
      )}
      {kind === "phone" && (
        <g {...p}>
          <rect x="6.5" y="2.5" width="11" height="19" rx="3" />
          <path d="M10.5 5.5h3" />
        </g>
      )}
      {kind === "tablet" && (
        <g {...p}>
          <rect x="4" y="2.5" width="16" height="19" rx="2.5" />
          <path d="M11 18.5h2" />
        </g>
      )}
      {kind === "laptop" && (
        <g {...p}>
          <rect x="4.5" y="5" width="15" height="10.5" rx="1.5" />
          <path d="M2 19h20" />
        </g>
      )}
      {kind === "desktop" && (
        <g {...p}>
          <rect x="3" y="4" width="18" height="12" rx="1.8" />
          <path d="M9 20h6M12 16v4" />
        </g>
      )}
      {kind === "globe" && (
        <g {...p}>
          <circle cx="12" cy="12" r="9" />
          <path d="M3 12h18M12 3c2.5 2.6 3.7 5.6 3.7 9s-1.2 6.4-3.7 9c-2.5-2.6-3.7-5.6-3.7-9S9.5 5.6 12 3z" />
        </g>
      )}
      {kind === "arrow" && <path {...p} d="M7 17L17 7M9 7h8v8" />}
      {kind === "plus" && <path {...p} d="M12 5v14M5 12h14" />}
      {kind === "check" && <path {...p} d="M5 12.5l4.5 4.5L19 7.5" />}
      {kind === "apps" && (
        <g {...p}>
          <rect x="4" y="4" width="6.5" height="6.5" rx="1.8" />
          <rect x="13.5" y="4" width="6.5" height="6.5" rx="1.8" />
          <rect x="4" y="13.5" width="6.5" height="6.5" rx="1.8" />
          <rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.8" />
        </g>
      )}
      {kind === "lock" && (
        <g {...p}>
          <rect x="5" y="10.5" width="14" height="10" rx="2.5" />
          <path d="M8 10.5V8a4 4 0 0 1 8 0v2.5" />
        </g>
      )}
      {kind === "out" && <path {...p} d="M14 4h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3M10 16l-4-4 4-4M6 12h9" />}
      {kind === "contrast" && (
        <>
          <circle {...p} cx="12" cy="12" r="8" />
          <path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor" />
        </>
      )}
      {kind === "chevron" && <path {...p} d="M9.5 5.5L16 12l-6.5 6.5" />}
      {kind === "back" && <path {...p} d="M15 4.5L7.5 12l7.5 7.5" />}
      {kind === "updown" && <path {...p} d="M8 9.5l4-4 4 4M8 14.5l4 4 4-4" />}
      {kind === "person" && (
        <g {...p}>
          <circle cx="12" cy="8" r="3.8" />
          <path d="M4.5 20.5c.8-3.9 3.8-6 7.5-6s6.7 2.1 7.5 6" />
        </g>
      )}
      {kind === "people" && (
        <g {...p}>
          <circle cx="9" cy="8.5" r="3.3" />
          <path d="M2.8 19.5c.6-3.3 3.1-5.2 6.2-5.2s5.6 1.9 6.2 5.2" />
          <path d="M15.5 5.6a3.2 3.2 0 0 1 0 6.1M17.5 14.6c2 .7 3.3 2.4 3.7 4.9" />
        </g>
      )}
      {kind === "gear" && (
        <g {...p}>
          <circle cx="12" cy="12" r="3" />
          <path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M5.5 18.5l1.7-1.7M16.8 7.2l1.7-1.7" />
          <circle cx="12" cy="12" r="6.8" />
        </g>
      )}
      {kind === "server" && (
        <g {...p}>
          <rect x="3.5" y="4" width="17" height="7" rx="2" />
          <rect x="3.5" y="13" width="17" height="7" rx="2" />
          <path d="M7.5 7.5h.01M7.5 16.5h.01" strokeWidth={weight * 1.6} />
        </g>
      )}
      {kind === "bell" && (
        <g {...p}>
          <path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15L6 16.5Z" />
          <path d="M10 20.5a2.2 2.2 0 0 0 4 0" />
        </g>
      )}
      {kind === "clock" && (
        <g {...p}>
          <circle cx="12" cy="12" r="8.5" />
          <path d="M12 7.5V12l3 2" />
        </g>
      )}
      {kind === "shield" && (
        <g {...p}>
          <path d="M12 3l7.5 3v5.5c0 4.6-3.2 8.3-7.5 9.5-4.3-1.2-7.5-4.9-7.5-9.5V6z" />
          <path d="M8.8 12.2l2.3 2.3 4.3-4.6" />
        </g>
      )}
      {kind === "info" && (
        <g {...p}>
          <circle cx="12" cy="12" r="8.5" />
          <path d="M12 11v5.5M12 7.6h.01" />
        </g>
      )}
      {kind === "x" && <path {...p} d="M6.5 6.5l11 11M17.5 6.5l-11 11" />}
      {kind === "alert" && (
        <g {...p}>
          <path d="M10.3 4.2L2.9 17.5A2 2 0 0 0 4.6 20.5h14.8a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z" />
          <path d="M12 9.5v4.5M12 17.2h.01" />
        </g>
      )}
      {kind === "link" && (
        <g {...p}>
          <path d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1" />
          <path d="M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1" />
        </g>
      )}
      {kind === "hand" && (
        <g {...p}>
          <path d="M8 12.5V5.8a1.5 1.5 0 0 1 3 0V11M11 10.5V4.5a1.5 1.5 0 0 1 3 0v6M14 10.5V6a1.5 1.5 0 0 1 3 0v7.5c0 4.1-2.7 7-6.4 7-2.6 0-4.3-1.3-5.6-3.4L3.6 13.4a1.5 1.5 0 0 1 2.5-1.6L8 14" />
        </g>
      )}
      {kind === "code" && <path {...p} d="M8.5 7L3.5 12l5 5M15.5 7l5 5-5 5M13.5 4.5l-3 15" />}
      {kind === "tag" && (
        <g {...p}>
          <path d="M3.5 12.2V5a1.5 1.5 0 0 1 1.5-1.5h7.2a1.5 1.5 0 0 1 1 .4l7.4 7.4a1.5 1.5 0 0 1 0 2.1l-7.2 7.2a1.5 1.5 0 0 1-2.1 0l-7.4-7.4a1.5 1.5 0 0 1-.4-1z" />
          <circle cx="8.3" cy="8.3" r="1.3" />
        </g>
      )}
      {kind === "copy" && (
        <g {...p}>
          <rect x="8.5" y="8.5" width="12" height="12" rx="2.5" />
          <path d="M15.5 5.5V5a1.5 1.5 0 0 0-1.5-1.5H5A1.5 1.5 0 0 0 3.5 5v9A1.5 1.5 0 0 0 5 15.5h.5" />
        </g>
      )}
      {kind === "list" && <path {...p} d="M9 6.5h11M9 12h11M9 17.5h11M4.5 6.5h.01M4.5 12h.01M4.5 17.5h.01" />}
      {kind === "timer" && (
        <g {...p}>
          <circle cx="12" cy="13.5" r="7.5" />
          <path d="M12 13.5V10M9.5 2.8h5M18.5 6.5l1.3-1.3" />
        </g>
      )}
      {kind === "door" && (
        <g {...p}>
          <path d="M6 20.5V4.5A1.5 1.5 0 0 1 7.5 3h9A1.5 1.5 0 0 1 18 4.5v16M3.5 20.5h17" />
          <path d="M14.5 12h.01" strokeWidth={weight * 1.6} />
        </g>
      )}
      {kind === "badge" && (
        <g {...p}>
          <rect x="3.5" y="5.5" width="17" height="13" rx="2.5" />
          <circle cx="9" cy="11" r="2" />
          <path d="M6 15.5c.6-1.3 1.7-2 3-2s2.4.7 3 2M14.5 10h3M14.5 13.5h3" />
        </g>
      )}
      {kind === "asterisk" && <path {...p} d="M12 4v16M5.1 8l13.8 8M5.1 16l13.8-8" />}
    </svg>
  );
}

/** The glyph for a kind of device. */
export function deviceGlyph(kind?: string): GlyphKind {
  switch (kind) {
    case "iphone":
    case "android":
      return "phone";
    case "ipad":
      return "tablet";
    case "mac":
      return "laptop";
    case "windows":
    case "linux":
    case "chromeos":
      return "desktop";
    default:
      return "globe";
  }
}

/** The glyph for a device's built-in unlock. */
export function unlockGlyph(method: string): GlyphKind {
  if (/Face ID/.test(method)) return "faceid";
  if (/Touch ID|fingerprint|Fingerprint/i.test(method)) return "touchid";
  return "key";
}
