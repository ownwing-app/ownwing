import { useId, useState } from "react";

/** The OwnWing icon family (docs/brand/*.svg, the style: .claude/skills/ownwing-icons): each app on a
 * gradient tile of its own colour, a bold white glyph, one pale accent. "home" is OwnWing's own
 * mark (a cloud with a padlock and a wing, docs/brand/ownwing-source.svg); "app" any other app (the grey
 * tile of `public/icons/app.svg`); "site" a protected site (the same grey tile, a padlock). */
export type MarkKind = "home" | "photos" | "files" | "notes" | "calendar" | "reminders" | "contacts" | "app" | "site";

const kinds: string[] = ["photos", "files", "notes", "calendar", "reminders", "contacts"];

/** The mark for an application id; "home" for OwnWing itself (its phone app, OwnWing; `ownwing`,
 * its own notifications' app), "app"
 * for any other. */
export function markFor(id: string): MarkKind {
  if (id === "ownwing" || id === "ownwing-ios" || id === "ownwing-id") return "home";
  return (kinds.includes(id) ? id : "app") as MarkKind;
}

/** An app's icon: a core app's own mark; an extension's icon from its manifest, which OwnWing
 * serves at `/icons/ext/<id>.svg`. One with none: its first letter on its launcher colour when
 * `name` and `color` are given (Home's letter tile, the same on the phones), else the grey "app"
 * tile. `site`: a protected site's padlock tile; `plain`: never look for an icon (the phone). */
export function AppMark({ id, size = 40, plain = false, site = false, name, color }: { id: string; size?: number; plain?: boolean; site?: boolean; name?: string; color?: string }) {
  const [missing, setMissing] = useState(false);
  const kind = site ? "site" : markFor(id);
  if (kind === "app" && (plain || missing) && name && color && /^#[0-9a-f]{6}$/i.test(color)) return <LetterMark name={name} color={color} size={size} />;
  if (kind !== "app" || plain || missing) return <Mark kind={kind} size={size} />;
  return (
    <img
      src={`/icons/ext/${encodeURIComponent(id)}.svg`}
      width={size}
      height={size}
      alt=""
      aria-hidden
      style={{ borderRadius: size * 0.23, display: "block", flex: "none" }}
      onError={() => setMissing(true)}
    />
  );
}

/** An app with no icon of its own: its first letter, white, on its launcher colour, in the icon
 * family's squircle (the phones draw the same tile). */
export function LetterMark({ name, color, size = 40 }: { name: string; color: string; size?: number }) {
  const letter = [...name.trim()][0]?.toLocaleUpperCase() ?? "?";
  return (
    <span aria-hidden style={{ width: size, height: size, borderRadius: size * 0.225, background: color, color: "#fff", display: "grid", placeItems: "center", flex: "none", fontSize: size * 0.5, fontWeight: 600, lineHeight: 1 }}>
      {letter}
    </span>
  );
}

// OwnWing's mark on the 120 grid, generated from docs/brand/ownwing-source.svg (docs/brand/README.md)
const OW_CLOUD = "M36.705 87.437 C35.008 87.205 34.372 87.086 33.187 86.781 C25.578 84.823 19.892 78.948 18.234 71.33 C17.922 69.898 17.922 66.192 18.234 64.761 C19.527 58.826 23.572 53.641 29.216 50.684 C31.409 49.535 32.993 49.009 36.304 48.331 C37.57 48.071 38.552 47.185 39.118 45.788 C40.809 41.629 44.09 37.746 47.932 35.361 C54.196 31.469 61.924 30.982 68.587 34.062 C72.387 35.816 76.026 39.05 78.251 42.647 C79.657 44.919 80.776 47.546 80.78 48.579 C80.782 49.453 80.348 50.233 79.629 50.643 C76.252 52.569 76.302 52.545 75.702 52.545 C75.291 52.545 74.962 52.454 74.592 52.237 C73.963 51.868 73.73 51.54 73.409 50.559 C72.635 48.201 71.063 45.694 69.187 43.828 C67.793 42.44 66.812 41.719 65.224 40.913 C63.214 39.895 61.405 39.467 59.072 39.46 C53.469 39.444 48.38 42.807 45.82 48.216 C45.527 48.835 45.076 49.975 44.819 50.746 C44.313 52.265 43.927 52.928 43.225 53.484 C42.427 54.117 41.819 54.306 40.162 54.441 C38.306 54.59 37.206 54.807 35.827 55.294 C33.616 56.074 31.797 57.216 30.16 58.854 C28.411 60.602 27.325 62.396 26.618 64.706 C26.324 65.665 26.296 65.938 26.288 67.795 C26.279 70.092 26.4 70.74 27.176 72.548 C28.463 75.547 31.091 78.196 34.447 79.879 C35.333 80.322 38.141 81.396 38.416 81.396 C38.452 81.396 38.12 81.022 37.679 80.564 C36.819 79.674 36.3 78.719 36.06 77.585 C35.969 77.156 35.926 74.646 35.927 69.856 C35.93 63.952 35.96 62.634 36.111 61.995 C36.612 59.868 38.259 58.147 40.303 57.614 C41.329 57.346 51.163 57.343 52.06 57.609 C52.967 57.877 54.05 58.637 54.611 59.395 C55.448 60.529 55.166 60.478 60.85 60.546 C65.271 60.599 65.876 60.63 66.293 60.818 C67.129 61.195 67.762 61.817 68.184 62.675 C68.574 63.471 68.579 63.497 68.566 65.098 C68.542 67.926 67.86 70.541 66.405 73.377 C64.711 76.682 61.989 79.549 58.394 81.818 C55.646 83.551 51.384 85.261 46.89 86.433 C43.86 87.224 42.551 87.407 39.641 87.449 C38.224 87.47 36.903 87.464 36.705 87.437 Z M54.149 75.439 C54.34 75.328 54.586 75.046 54.695 74.815 C54.892 74.399 54.889 74.38 54.256 72.458 L53.619 70.521 L54.046 70.145 C55.396 68.96 55.061 66.651 53.421 65.824 C52.8 65.511 52.289 65.448 51.59 65.595 C51.084 65.703 50.847 65.846 50.35 66.342 C49.854 66.839 49.711 67.076 49.603 67.582 C49.391 68.584 49.627 69.352 50.394 70.152 L50.816 70.593 L50.261 72.267 C49.668 74.06 49.589 74.714 49.918 75.119 C50.29 75.575 50.561 75.637 52.205 75.64 C53.501 75.643 53.869 75.606 54.149 75.439 Z";
const OW_WING = "M70.158 69.203 C70.251 68.199 70.565 66.026 70.751 65.099 C71.149 63.121 72.302 60.292 73.328 58.777 C74.5 57.044 76.302 55.273 78.165 54.022 C78.627 53.712 80.568 52.685 82.479 51.74 C87.411 49.301 89.887 47.614 92.349 45.015 C93.573 43.724 94.711 42.186 95.285 41.049 C95.991 39.649 96.928 39.026 98.179 39.127 C101.566 39.399 103.029 44.448 101.215 49.614 C99.946 53.23 97.577 55.892 94.041 57.671 C92.236 58.579 89.862 59.37 86.134 60.306 C80.056 61.832 76.913 63.263 73.792 65.93 C72.689 66.87 71.064 68.586 70.521 69.382 C70.376 69.596 70.223 69.771 70.181 69.771 C70.14 69.772 70.13 69.516 70.158 69.203 Z M55.039 87.913 C53.488 87.748 51.084 87.288 51.195 87.176 C51.221 87.15 52.043 86.862 53.021 86.535 C54.946 85.893 58.01 84.449 59.652 83.411 C61.332 82.348 62.952 81.075 64.415 79.669 C66.076 78.072 67.225 76.716 69.147 74.086 C69.941 72.998 71.027 71.602 71.559 70.982 C73.994 68.145 77.323 65.939 81.161 64.62 C81.952 64.348 84.293 63.698 86.363 63.175 C88.433 62.651 90.698 62.028 91.395 61.79 C93.538 61.057 95.628 59.917 96.997 58.732 C98.091 57.785 98.986 57.574 99.847 58.062 C101.398 58.941 101.283 61.895 99.591 64.59 C98.284 66.673 96.613 68.149 94.162 69.385 C91.788 70.583 89.503 71.094 84.665 71.511 C82.231 71.722 80.903 71.932 79.349 72.352 C76.224 73.197 73.679 74.617 71.412 76.782 C70.373 77.776 68.879 79.471 68.879 79.659 C68.879 79.703 69.081 79.579 69.328 79.384 C70.675 78.322 73.179 76.921 75.045 76.186 C76.891 75.457 79.529 74.829 81.82 74.574 C82.447 74.504 83.713 74.363 84.636 74.26 C86.913 74.005 88.487 73.673 89.762 73.18 C91.108 72.662 91.627 72.647 92.153 73.118 C92.528 73.454 92.544 73.504 92.542 74.346 C92.54 75.128 92.491 75.317 92.091 76.063 C90.637 78.793 87.81 80.75 83.887 81.747 C83.376 81.876 81.88 82.176 80.562 82.412 C77.272 83.004 75.601 83.457 71.695 84.818 C66.682 86.564 64.148 87.241 60.97 87.683 C59.612 87.871 55.974 88.013 55.039 87.913 Z";

/** Each core app's tile, top to bottom, and its pale accent (docs/brand/<app>-mark.svg). */
const TILES: Record<MarkKind, { top: string; bottom: string; pale: string }> = {
  home: { top: "#4A94FF", bottom: "#1060F0", pale: "#CFE2FF" },
  photos: { top: "#FFD54A", bottom: "#FF9F0A", pale: "#FFF1C4" },
  files: { top: "#8A93FF", bottom: "#4B57F0", pale: "#DADDFF" },
  notes: { top: "#FFA05C", bottom: "#F2711C", pale: "#FFE2CC" },
  calendar: { top: "#FF7A6B", bottom: "#E5383B", pale: "#FFDAD5" },
  reminders: { top: "#4FD8C4", bottom: "#0FA394", pale: "#CDF5EF" },
  contacts: { top: "#A6B4CA", bottom: "#5A6A84", pale: "#E2E8F1" },
  app: { top: "#8E8E93", bottom: "#636366", pale: "#E5E5EA" },
  site: { top: "#8E8E93", bottom: "#636366", pale: "#E5E5EA" },
};

/** `bare`: the glyph alone, in the text colour, for a header (the tile is for app icons); the
 * core apps' accent at half strength. */
export function Mark({ kind, size = 40, className, bare = false }: { kind: MarkKind; size?: number; className?: string; bare?: boolean }) {
  const uid = `mark${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const t = TILES[kind];
  // white and the app's pale tint on its own tile, or the text colour when bare
  const glyph = bare ? "currentColor" : "#FFFFFF";
  const pale = bare ? "currentColor" : t.pale;
  // OwnWing's wing stays full strength when bare (its mark is the owner's drawing); the apps' accents halve
  const accent = bare && kind !== "home" ? 0.5 : 1;
  return (
    <svg className={className} width={size} height={size} viewBox={bare ? "16 16 88 88" : "0 0 120 120"} aria-hidden style={{ display: "block", flex: "none" }}>
      <defs>
        {!bare && (
          <linearGradient id={`${uid}-bg`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor={t.top} />
            <stop offset="1" stopColor={t.bottom} />
          </linearGradient>
        )}
        {kind === "photos" && (
          <clipPath id={`${uid}-frame`}>
            <rect x="26" y="32" width="68" height="56" rx="12" />
          </clipPath>
        )}
      </defs>
      {!bare && <rect width="120" height="120" rx="28" fill={`url(#${uid}-bg)`} />}
      {kind === "home" && (
        <>
          {/* the owner's drawing (docs/brand/ownwing-source.svg): a cloud whose arch is a padlock's
              shackle, a folder with its keyhole cut out, a wing */}
          <path fillRule="evenodd" fill={glyph} d={OW_CLOUD} />
          <path fillRule="evenodd" fill={pale} d={OW_WING} />
        </>
      )}
      {kind === "photos" && (
        <>
          {/* a pale sun over two white hills, in a rounded frame */}
          <path d="M38 30 H82 A14 14 0 0 1 96 44 V76 A14 14 0 0 1 82 90 H38 A14 14 0 0 1 24 76 V44 A14 14 0 0 1 38 30 Z" fill="none" stroke={glyph} strokeWidth="9" strokeLinecap="round" strokeLinejoin="round" />
          <circle cx="74" cy="48" r="8" fill={pale} fillOpacity={accent} />
          <path clipPath={`url(#${uid}-frame)`} d="M20 96 V90 L50 61 A4 4 0 0 1 56 61 L66 73 L73 66 A4 4 0 0 1 79 66 L100 90 V96 Z" fill={glyph} />
        </>
      )}
      {kind === "app" && (
        <>
          {/* four rounded squares, one of them pale (public/icons/app.svg) */}
          <rect x="28" y="28" width="28" height="28" rx="8" fill={glyph} />
          <rect x="64" y="28" width="28" height="28" rx="8" fill={pale} fillOpacity={accent} />
          <rect x="28" y="64" width="28" height="28" rx="8" fill={glyph} />
          <rect x="64" y="64" width="28" height="28" rx="8" fill={glyph} />
        </>
      )}
      {kind === "site" && (
        <>
          {/* a padlock: a pale shackle over a white body with its keyhole cut out */}
          <path d="M44 56 V46 A16 16 0 0 1 76 46 V56" fill="none" stroke={pale} strokeOpacity={accent} strokeWidth="10" strokeLinecap="round" />
          <path fillRule="evenodd" fill={glyph} d="M38 54 H82 A8 8 0 0 1 90 62 V86 A8 8 0 0 1 82 94 H38 A8 8 0 0 1 30 86 V62 A8 8 0 0 1 38 54 Z M60 66 A5 5 0 0 1 63 75 L65 82 H55 L57 75 A5 5 0 0 1 60 66 Z" />
        </>
      )}
      {kind === "notes" && (
        <>
          {/* a white page with three lines cut through it, under a pale binding */}
          <path d="M43 20 H77 A7 7 0 0 1 77 34 H43 A7 7 0 0 1 43 20 Z" fill={pale} fillOpacity={accent} />
          <path
            fillRule="evenodd"
            fill={glyph}
            d="M39 28 H81 A11 11 0 0 1 92 39 V87 A11 11 0 0 1 81 98 H39 A11 11 0 0 1 28 87 V39 A11 11 0 0 1 39 28 Z M43.5 48 H76.5 A3.5 3.5 0 0 1 76.5 55 H43.5 A3.5 3.5 0 0 1 43.5 48 Z M43.5 61 H76.5 A3.5 3.5 0 0 1 76.5 68 H43.5 A3.5 3.5 0 0 1 43.5 61 Z M43.5 74 H62.5 A3.5 3.5 0 0 1 62.5 81 H43.5 A3.5 3.5 0 0 1 43.5 74 Z"
          />
        </>
      )}
      {kind === "calendar" && (
        <>
          {/* a white page on two white rings under a pale header notched around them, its days and
              today (the circle) cut through it */}
          <path fill={pale} fillOpacity={accent} d="M26 49 V43 A12 12 0 0 1 38 31 H39 V36 A7 7 0 0 0 53 36 V31 H67 V36 A7 7 0 0 0 81 36 V31 H82 A12 12 0 0 1 94 43 V49 Z" />
          <path fill={glyph} d="M42 26 A4 4 0 0 1 50 26 V36 A4 4 0 0 1 42 36 Z M70 26 A4 4 0 0 1 78 26 V36 A4 4 0 0 1 70 36 Z" />
          <path fillRule="evenodd" fill={glyph} d="M26 53 H94 V85 A12 12 0 0 1 82 97 H38 A12 12 0 0 1 26 85 Z M38 62 H44 A3 3 0 0 1 47 65 V69 A3 3 0 0 1 44 72 H38 A3 3 0 0 1 35 69 V65 A3 3 0 0 1 38 62 Z M57 62 H63 A3 3 0 0 1 66 65 V69 A3 3 0 0 1 63 72 H57 A3 3 0 0 1 54 69 V65 A3 3 0 0 1 57 62 Z M38 78 H44 A3 3 0 0 1 47 81 V85 A3 3 0 0 1 44 88 H38 A3 3 0 0 1 35 85 V81 A3 3 0 0 1 38 78 Z M57 78 H63 A3 3 0 0 1 66 81 V85 A3 3 0 0 1 63 88 H57 A3 3 0 0 1 54 85 V81 A3 3 0 0 1 57 78 Z M76 78 H82 A3 3 0 0 1 85 81 V85 A3 3 0 0 1 82 88 H76 A3 3 0 0 1 73 85 V81 A3 3 0 0 1 76 78 Z M72 67 A7 7 0 1 0 86 67 A7 7 0 1 0 72 67 Z" />
        </>
      )}
      {kind === "reminders" && (
        <>
          {/* a checklist: the first circle pale with its tick cut through, two open circles */}
          <path fillRule="evenodd" fill={pale} fillOpacity={accent} d="M25 35 A11 11 0 1 0 47 35 A11 11 0 1 0 25 35 Z M29.586 36.914 L33.086 40.414 A2 2 0 0 0 35.962 40.365 L42.962 32.865 A2 2 0 0 0 40.038 30.135 L34.45 36.122 L32.414 34.086 A2 2 0 0 0 29.586 36.914 Z" />
          <path fillRule="evenodd" fill={glyph} d="M61 30 H91 A5 5 0 0 1 96 35 V35 A5 5 0 0 1 91 40 H61 A5 5 0 0 1 56 35 V35 A5 5 0 0 1 61 30 Z M25 60 A11 11 0 1 0 47 60 A11 11 0 1 0 25 60 Z M31 60 A5 5 0 1 0 41 60 A5 5 0 1 0 31 60 Z M61 55 H91 A5 5 0 0 1 96 60 V60 A5 5 0 0 1 91 65 H61 A5 5 0 0 1 56 60 V60 A5 5 0 0 1 61 55 Z M25 85 A11 11 0 1 0 47 85 A11 11 0 1 0 25 85 Z M31 85 A5 5 0 1 0 41 85 A5 5 0 1 0 31 85 Z M61 80 H79 A5 5 0 0 1 84 85 V85 A5 5 0 0 1 79 90 H61 A5 5 0 0 1 56 85 V85 A5 5 0 0 1 61 80 Z" />
        </>
      )}
      {kind === "contacts" && (
        <>
          {/* an address book's card with a person cut through it, three pale index tabs */}
          <path fill={pale} fillOpacity={accent} d="M92 34 H92 A4 4 0 0 1 96 38 V42 A4 4 0 0 1 92 46 H92 A4 4 0 0 1 88 42 V38 A4 4 0 0 1 92 34 Z M92 54 H92 A4 4 0 0 1 96 58 V62 A4 4 0 0 1 92 66 H92 A4 4 0 0 1 88 62 V58 A4 4 0 0 1 92 54 Z M92 74 H92 A4 4 0 0 1 96 78 V82 A4 4 0 0 1 92 86 H92 A4 4 0 0 1 88 82 V78 A4 4 0 0 1 92 74 Z" />
          <path fillRule="evenodd" fill={glyph} d="M36 24 H72 A12 12 0 0 1 84 36 V84 A12 12 0 0 1 72 96 H36 A12 12 0 0 1 24 84 V36 A12 12 0 0 1 36 24 Z M44 48 A10 10 0 1 0 64 48 A10 10 0 1 0 44 48 Z M37 80 A17 17 0 0 1 71 80 V82 A3 3 0 0 1 68 85 H40 A3 3 0 0 1 37 82 Z" />
        </>
      )}
      {kind === "files" && (
        <>
          {/* OwnWing's folder with a slot cut through it, holding a pale sheet */}
          <path d="M44 30 H76 A6 6 0 0 1 82 36 V58 H38 V36 A6 6 0 0 1 44 30 Z" fill={pale} fillOpacity={accent} />
          <path
            fillRule="evenodd"
            fill={glyph}
            d="M28 86 V50 A7 7 0 0 1 35 43 H50 A5 5 0 0 1 54 45 L58 49 H85 A7 7 0 0 1 92 56 V86 A8 8 0 0 1 84 94 H36 A8 8 0 0 1 28 86 Z M50 66 H70 A4 4 0 0 1 70 74 H50 A4 4 0 0 1 50 66 Z"
          />
        </>
      )}
    </svg>
  );
}

/** Line glyphs on a 24 grid in the current colour, SF Symbols' weight: rows, chips, buttons. */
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
