// Writes src/icons.tsx: the app's icons from the Solar set (480 Design, CC BY 4.0, via the pinned
// @iconify-json/solar package). Only the icons the app uses are included, under the names the code
// already uses. weight="regular" is Solar Linear, "fill" is Solar Bold, "bold" is Linear drawn with a
// heavier 2px stroke. Run: node scripts/gen-icons.mjs (fails on any missing name).
import { createRequire } from "module";
import fs from "fs";
const require = createRequire(import.meta.url);
const set = require("@iconify-json/solar/icons.json");
const { version } = require("@iconify-json/solar/package.json");

const MAP = {
  Bell: "bell",
  // navigation and sections
  House: "home-2", SquaresFour: "gallery", Sparkle: "stars", UserCircle: "user-circle", MapTrifold: "map",
  Images: "album", FolderSimple: "folder", Tray: "inbox", Heart: "heart", FilmStrip: "videocamera-record",
  Archive: "archive", Trash: "trash-bin-trash", GearSix: "settings", SignOut: "logout-2",
  DotsThree: "menu-dots", DotsThreeOutline: "menu-dots-circle", MagnifyingGlass: "magnifer",
  SidebarCollapse: "panel-left-close", SidebarExpand: "panel-left-open", ArrowUpRight: "arrow-right-up", User: "user", Clock: "clock-circle", Globe: "global",
  // look
  Sun: "sun-2", Moon: "moon", Desktop: "monitor", Monitor: "monitor", Palette: "palette-round",
  // photo lists and views
  Newspaper: "widget-4", Rows: "widget-5", GridFour: "widget", ListBullets: "hamburger-menu",
  Plus: "add", Minus: "minus", Check: "check", X: "close",
  // places, dates, files
  MapPin: "map-point", CalendarBlank: "calendar", Camera: "camera", Aperture: "play-stream",
  FileImage: "file", FileText: "document-text", ImagesSquare: "gallery-wide", Smiley: "emoji-funny-circle",
  Folder: "folder", FolderOpen: "folder-open", FolderSimplePlus: "add-folder",
  // actions
  ShareNetwork: "share", DownloadSimple: "download-minimalistic", PencilSimple: "pen", Sliders: "tuning-2",
  ArrowCounterClockwise: "undo-left-round", RotateLeft: "rotate-anticlockwise", ArrowsClockwise: "refresh",
  ArrowsCounterClockwise: "restart", ArrowUUpLeft: "undo-left-round", ArrowUUpRight: "undo-right-round",
  FlipHorizontal: "flip-horizontal", Broom: "broom", Eye: "eye", EyeSlash: "eye-closed",
  UsersThree: "users-group-rounded", Info: "info-circle", Warning: "danger-triangle", Play: "play",
  // arrows
  ArrowLeft: "arrow-left", ArrowRight: "arrow-right", ArrowUp: "arrow-up",
  CaretLeft: "alt-arrow-left", CaretRight: "alt-arrow-right", CaretDown: "alt-arrow-down",
  // private photos, text in photos, smart tools
  Lock: "lock-keyhole-minimalistic", LockOpen: "lock-keyhole-minimalistic-unlocked", Copy: "copy", TextT: "text-selection",
  MagicWand: "magic-stick-3", Paw: "paw",
};

// drawn here, not from Solar: Memories, Brain and Cards match the iPhone app (SF Symbols memories,
// brain, rectangle.on.rectangle.angled) in the same 1.5 px line style
const CUSTOM = "/* Memories, Brain and Cards replace the sparkles, matching the iPhone app (SF Symbols memories,\n   brain, rectangle.on.rectangle.angled), drawn in the same 1.5 px line style. */\nexport const Memories = icon(\"Memories\", \"<g fill=\\\"none\\\" stroke=\\\"currentColor\\\" stroke-linecap=\\\"round\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\"><path d=\\\"M4.6 15.4A8 8 0 1 0 4.1 10.4\\\"/><path d=\\\"M3 6.6V10.6H7\\\"/><path d=\\\"M10.3 9.2V14.8L14.9 12Z\\\"/></g>\", \"<g fill=\\\"none\\\" stroke=\\\"currentColor\\\" stroke-linecap=\\\"round\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\"><path d=\\\"M4.6 15.4A8 8 0 1 0 4.1 10.4\\\"/><path d=\\\"M3 6.6V10.6H7\\\"/></g><path fill=\\\"currentColor\\\" stroke=\\\"currentColor\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\" d=\\\"M10.3 9.2V14.8L14.9 12Z\\\"/>\");\nexport const Brain = icon(\"Brain\", \"<g fill=\\\"none\\\" stroke=\\\"currentColor\\\" stroke-linecap=\\\"round\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\"><path d=\\\"M12 5.5C11.2 4 9.4 3.4 7.9 4.1C6.6 4.7 6 6 6.2 7.3C4.6 7.8 3.7 9.4 4.1 11C3.2 12 3.1 13.6 4 14.7C3.8 16.4 5 18 6.7 18.2C7.3 19.6 8.9 20.4 10.4 19.9C11.1 19.7 11.7 19.2 12 18.5\\\"/><path d=\\\"M12 5.5C12.8 4 14.6 3.4 16.1 4.1C17.4 4.7 18 6 17.8 7.3C19.4 7.8 20.3 9.4 19.9 11C20.8 12 20.9 13.6 20 14.7C20.2 16.4 19 18 17.3 18.2C16.7 19.6 15.1 20.4 13.6 19.9C12.9 19.7 12.3 19.2 12 18.5V5.5\\\"/><path d=\\\"M8.5 9.5C9.4 9.5 10 10.2 10 11M15.5 9.5C14.6 9.5 14 10.2 14 11M8.5 14.5C9.4 14.5 10 15.1 10 16M15.5 14.5C14.6 14.5 14 15.1 14 16\\\"/></g>\", null);\nexport const Cards = icon(\"Cards\", \"<g fill=\\\"none\\\" stroke=\\\"currentColor\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\"><rect x=\\\"8\\\" y=\\\"3.5\\\" width=\\\"12\\\" height=\\\"15\\\" rx=\\\"2.5\\\" transform=\\\"rotate(8 14 11)\\\"/><rect x=\\\"4\\\" y=\\\"5.5\\\" width=\\\"12\\\" height=\\\"15\\\" rx=\\\"2.5\\\"/></g>\", \"<g stroke=\\\"currentColor\\\" stroke-linejoin=\\\"round\\\" stroke-width=\\\"1.5\\\"><rect x=\\\"8\\\" y=\\\"3.5\\\" width=\\\"12\\\" height=\\\"15\\\" rx=\\\"2.5\\\" transform=\\\"rotate(8 14 11)\\\" fill=\\\"none\\\"/><rect x=\\\"4\\\" y=\\\"5.5\\\" width=\\\"12\\\" height=\\\"15\\\" rx=\\\"2.5\\\" fill=\\\"currentColor\\\"/></g>\");";

// plain aliases point at another icon; aliases that flip or rotate are not used here
const body = (n) => {
  const al = set.aliases?.[n];
  if (al && !al.hFlip && !al.vFlip && !al.rotate) return body(al.parent);
  return set.icons[n]?.body;
};
const missing = [];
const rows = Object.entries(MAP).sort(([a], [b]) => a.localeCompare(b)).map(([name, solar]) => {
  const r = body(`${solar}-linear`);
  if (!r) { missing.push(`${name}: ${solar}-linear`); return ""; }
  const f = body(`${solar}-bold`) ?? r;
  return `export const ${name} = icon("${name}", ${JSON.stringify(r)}, ${f === r ? "null" : JSON.stringify(f)});`;
});
if (missing.length) {
  console.error("Missing Solar icons:\n  " + missing.join("\n  "));
  process.exit(1);
}

const out = `// GENERATED by scripts/gen-icons.mjs from @iconify-json/solar ${version}. Do not edit by hand.
// Icons: Solar by 480 Design (https://www.figma.com/community/file/1166831539721848736), CC BY 4.0.
import type { SVGProps } from "react";

export type IconWeight = "regular" | "fill" | "bold";
export interface IconProps extends Omit<SVGProps<SVGSVGElement>, "ref" | "dangerouslySetInnerHTML"> {
  size?: number | string;
  weight?: IconWeight;
}
export type Icon = ((props: IconProps) => React.JSX.Element) & { displayName?: string };

function icon(name: string, regular: string, fill: string | null): Icon {
  let bold: string | undefined;
  const html = (w: IconWeight) =>
    w === "fill" ? fill ?? regular : w === "bold" ? (bold ??= regular.replaceAll('stroke-width="1.5"', 'stroke-width="2"')) : regular;
  const C = ({ size = "1em", weight = "regular", ...rest }: IconProps) => (
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width={size} height={size} focusable="false"
      aria-hidden={rest["aria-label"] ? undefined : true} data-icon={name} {...rest}
      dangerouslySetInnerHTML={{ __html: html(weight) }} />
  );
  C.displayName = name;
  return C;
}

${rows.join("\n")}

${CUSTOM}
`;
fs.writeFileSync(new URL("../src/icons.tsx", import.meta.url), out);
console.log(`icons.tsx: ${rows.length} icons from Solar ${version}`);
