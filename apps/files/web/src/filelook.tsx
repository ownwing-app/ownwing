// How a file looks: its family's icon in the room's colour, or its thumbnail (pictures, PDFs, videos).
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

/** The colours a person can give a folder: the pieces of the house. */
export const FOLDER_COLORS: Record<string, string> = { red: "#FF6152", orange: "#FF9A3D", yellow: "#FFC83D", green: "#2DBE8D", teal: "#17B8C4", blue: "#36A9FF", iris: "#9A7BFF", pink: "#FF7FA8", grey: "#8FA9CC" };

/** A folder's own colour (`--c`), for the icon and its card. */
const own = (node: Node) => (node.kind === "folder" && node.color ? ({ "--c": FOLDER_COLORS[node.color] } as React.CSSProperties) : undefined);

export function FileIcon({ node, size = 20 }: { node: Pick<Node, "kind" | "color" | "emoji">; size?: number }) {
  const I = ICON[node.kind] ?? File;
  if (node.kind === "folder" && node.emoji) return <span className="emoji-icon" style={{ fontSize: size * 0.9 }} aria-hidden>{node.emoji}</span>;
  return <I size={size} weight={node.kind === "folder" ? "fill" : "regular"} aria-hidden />;
}

/** The small square before a name in lists. */
export function Glyph({ node, size = 22 }: { node: Node; size?: number }) {
  return (
    <span className="glyph" style={{ ...own(node), width: size, height: size }}>
      {node.thumb ? <ThumbOr node={node} size={size} /> : <FileIcon node={node} size={size} />}
    </span>
  );
}

function ThumbOr({ node, size }: { node: Node; size: number }) {
  const [failed, setFailed] = useState(false);
  if (failed) return <FileIcon node={node} size={size} />;
  return <img src={thumbUrl(node, "s")} alt="" loading="lazy" decoding="async" draggable={false} onError={() => setFailed(true)} />;
}

/** A grid card's picture: the thumbnail filling the card, or the family icon large. */
export function Cover({ node }: { node: Node }) {
  const [failed, setFailed] = useState(false);
  const [loaded, setLoaded] = useState(false);
  if (node.thumb && !failed)
    return (
      <span className={`cover has-img${loaded ? " loaded" : ""}`}>
        <img src={thumbUrl(node, "m")} alt="" loading="lazy" decoding="async" draggable={false} onLoad={() => setLoaded(true)} onError={() => setFailed(true)} />
      </span>
    );
  return (
    <span className="cover" style={own(node)}>
      <FileIcon node={node} size={node.kind === "folder" ? 46 : 40} />
    </span>
  );
}
