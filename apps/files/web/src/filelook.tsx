// How a file looks: its family's icon on a soft tile, or its thumbnail (pictures, PDFs, videos).
import { useState } from "react";
import { thumbUrl, type Kind, type Node } from "./api";
import { File, FileAudio, FileCode, FileImage, FilePdf, FileSheet, FileSlides, FileText, FileVideo, FileZip, Folder, type Icon } from "./icons";

const ICON: Record<Kind, Icon> = {
  folder: Folder,
  image: FileImage,
  video: FileVideo,
  audio: FileAudio,
  pdf: FilePdf,
  doc: FileText,
  sheet: FileSheet,
  slides: FileSlides,
  text: FileText,
  code: FileCode,
  archive: FileZip,
  other: File,
};

/** Each family has a hue (quiet: the tile is a wash, the glyph a deeper tone of it). */
const HUE: Record<Kind, number | null> = {
  folder: null,
  image: 330,
  video: 20,
  audio: 300,
  pdf: 25,
  doc: 255,
  sheet: 150,
  slides: 55,
  text: null,
  code: 200,
  archive: 80,
  other: null,
};

export const FOLDER_COLORS: Record<string, number> = { red: 25, orange: 55, yellow: 95, green: 150, teal: 190, blue: 250, iris: 268, pink: 350, grey: -1 };

export function FileIcon({ node, size = 20 }: { node: Pick<Node, "kind" | "color" | "emoji">; size?: number }) {
  const I = ICON[node.kind] ?? File;
  if (node.kind === "folder" && node.emoji) return <span className="emoji-icon" style={{ fontSize: size * 0.9 }} aria-hidden>{node.emoji}</span>;
  return <I size={size} weight={node.kind === "folder" ? "fill" : "regular"} aria-hidden />;
}

/** The small square before a name in lists. */
export function Glyph({ node, size = 36 }: { node: Node; size?: number }) {
  const hue = node.kind === "folder" ? (node.color ? FOLDER_COLORS[node.color] : 268) : HUE[node.kind];
  const style = hue === null || hue === undefined || hue < 0 ? undefined : ({ "--h": hue } as React.CSSProperties);
  return (
    <span className={`glyph k-${node.kind}${hue === null || hue === undefined || hue < 0 ? " plain" : ""}`} style={{ ...style, width: size, height: size }}>
      {node.thumb ? <ThumbOr node={node} size={size} /> : <FileIcon node={node} size={Math.round(size * 0.55)} />}
    </span>
  );
}

function ThumbOr({ node, size }: { node: Node; size: number }) {
  const [failed, setFailed] = useState(false);
  if (failed) return <FileIcon node={node} size={Math.round(size * 0.55)} />;
  return <img src={thumbUrl(node, "s")} alt="" loading="lazy" decoding="async" draggable={false} onError={() => setFailed(true)} />;
}

/** A grid card's picture: the thumbnail filling the card, or the family icon large. */
export function Cover({ node }: { node: Node }) {
  const [failed, setFailed] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const hue = node.kind === "folder" ? (node.color ? FOLDER_COLORS[node.color] : 268) : HUE[node.kind];
  const style = hue === null || hue === undefined || hue < 0 ? undefined : ({ "--h": hue } as React.CSSProperties);
  if (node.thumb && !failed)
    return (
      <span className={`cover has-img${loaded ? " loaded" : ""}`}>
        <img src={thumbUrl(node, "m")} alt="" loading="lazy" decoding="async" draggable={false} onLoad={() => setLoaded(true)} onError={() => setFailed(true)} />
      </span>
    );
  return (
    <span className={`cover k-${node.kind}${style ? "" : " plain"}`} style={style}>
      <FileIcon node={node} size={node.kind === "folder" ? 46 : 40} />
    </span>
  );
}
