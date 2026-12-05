// A note's plain blocks (packages/contracts/notes/README.md § Block), drawn read-only: a version's preview.
import type { ReactNode } from "react";
import { attachmentUrl, type Block, type Run } from "./api";
import { bytes } from "./format";

function Runs({ runs }: { runs: Run[] }) {
  return (
    <>
      {runs.map((r, i) => {
        let el: ReactNode = r.text;
        if (r.code) el = <code>{el}</code>;
        if (r.bold) el = <strong>{el}</strong>;
        if (r.italic) el = <em>{el}</em>;
        if (r.underline) el = <u>{el}</u>;
        if (r.strike) el = <s>{el}</s>;
        if (r.link && /^(https?|mailto|tel):/i.test(r.link))
          el = (
            <a href={r.link} target="_blank" rel="noopener noreferrer">
              {el}
            </a>
          );
        return (
          <span key={i} style={r.color ? { color: r.color } : undefined}>
            {el}
          </span>
        );
      })}
    </>
  );
}

export function Blocks({ blocks }: { blocks: Block[] }) {
  return (
    <div className="note-body readonly">
      {blocks.map((b, i) => {
        const indent = "indent" in b && b.indent ? { marginInlineStart: b.indent * 24 } : undefined;
        switch (b.type) {
          case "heading": {
            const H = (`h${Math.min(3, Math.max(1, b.level))}` as "h1" | "h2" | "h3");
            return (
              <H key={i}>
                <Runs runs={b.runs} />
              </H>
            );
          }
          case "paragraph":
            return (
              <p key={i}>
                <Runs runs={b.runs} />
              </p>
            );
          case "quote":
            return (
              <blockquote key={i}>
                <Runs runs={b.runs} />
              </blockquote>
            );
          case "bullet":
          case "ordered":
            return (
              <div key={i} className={`ro-item ${b.type}`} style={indent}>
                <span className="ro-mark">{b.type === "bullet" ? "•" : "–"}</span>
                <span>
                  <Runs runs={b.runs} />
                </span>
              </div>
            );
          case "check":
            return (
              <div key={i} className="ro-item check" data-checked={b.checked} style={indent}>
                <input type="checkbox" checked={b.checked} readOnly tabIndex={-1} />
                <span>
                  <Runs runs={b.runs} />
                </span>
              </div>
            );
          case "code":
            return (
              <pre key={i}>
                <code>{b.text}</code>
              </pre>
            );
          case "divider":
            return <hr key={i} />;
          case "image":
            return <img key={i} src={attachmentUrl(b.attachment)} alt={b.name ?? ""} />;
          case "file":
            return (
              <a key={i} className="file-chip" href={attachmentUrl(b.attachment)} download={b.name}>
                <span className="file-chip-name">{b.name}</span>
                <span className="file-chip-size">{b.size ? bytes(b.size) : ""}</span>
              </a>
            );
          case "table":
            return (
              <table key={i}>
                <tbody>
                  {b.rows.map((row, r) => (
                    <tr key={r}>
                      {row.map((cell, c) => (r === 0 ? <th key={c}>{cell}</th> : <td key={c}>{cell}</td>))}
                    </tr>
                  ))}
                </tbody>
              </table>
            );
          default:
            return null;
        }
      })}
    </div>
  );
}
