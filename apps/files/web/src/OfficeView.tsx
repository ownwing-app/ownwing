// Light Office previews (P3): the server reads a .docx .xlsx .pptx .odt .ods .odp into plain JSON
// (paragraphs, headings, lists, tables, sheets, slides with their pictures) and this draws it as
// a page, a grid or slides. Nothing from the file runs; there's no conversion and no office suite.
import { Fragment, useEffect, useState } from "react";
import { api, type Block, type Node, type OfficePreview, type Run } from "./api";
import { t } from "./i18n";

export function OfficeView({ node, onFail }: { node: Node; onFail: (why?: string) => void }) {
  const [p, setP] = useState<OfficePreview | null>(null);
  const [sheet, setSheet] = useState(0);
  useEffect(() => {
    let live = true;
    api.get<{ preview: OfficePreview }>(`/api/nodes/${node.id}/preview?v=${node.ver}`).then(
      (r) => live && setP(r.preview),
      (e) => live && onFail((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [node.id, node.ver, onFail]);
  if (!p) return <div className="v-loading">{t("files.viewer.opening", "Opening…")}</div>;
  const more = p.truncated && <p className="office-more">{t("files.office.truncated", "The preview shows the beginning. Download the file for all of it.")}</p>;
  if (p.kind === "sheet") {
    const sheets = p.sheets ?? [];
    const s = sheets[Math.min(sheet, sheets.length - 1)];
    return (
      <div className="office office-sheet" tabIndex={0}>
        {sheets.length > 1 && (
          <div className="office-tabs" role="tablist" aria-label={t("files.office.sheets", "Sheets")}>
            {sheets.map((x, i) => (
              <button key={i} role="tab" aria-selected={i === sheet} className={`office-tab${i === sheet ? " on" : ""}`} onClick={() => setSheet(i)}>
                <bdi>{x.name}</bdi>
              </button>
            ))}
          </div>
        )}
        {s && s.rows.length ? (
          <div className="office-grid-wrap">
            <table className="office-grid">
              <thead>
                <tr>
                  <th />
                  {s.rows[0].map((_, c) => (
                    <th key={c}>{column(c)}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {s.rows.map((r, i) => (
                  <tr key={i}>
                    <th>{i + 1}</th>
                    {s.rows[0].map((_, c) => (
                      <td key={c} className={/^-?[\d.,]+%?$/.test(r[c] ?? "") ? "num" : undefined}>
                        {r[c] ?? ""}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="office-empty">{t("files.office.empty_sheet", "This sheet is empty.")}</p>
        )}
        {s && s.totalRows > s.rows.length && <p className="office-more">{t("files.office.rows", "The first {shown, number} of {total, number} rows.", { shown: s.rows.length, total: s.totalRows })}</p>}
        {more}
      </div>
    );
  }
  if (p.kind === "slides") {
    return (
      <div className="office office-slides" tabIndex={0}>
        {(p.slides ?? []).map((s) => (
          <section key={s.n} className="office-slide" aria-label={t("files.office.slide", "Slide {n, number}", { n: s.n })}>
            <span className="office-slide-n">{s.n}</span>
            {s.title && <h2>{s.title}</h2>}
            <Blocks blocks={s.blocks} />
            {s.images.length > 0 && (
              <div className="office-pics">
                {s.images.map((im, i) => im.url && <img key={i} src={im.url} alt="" loading="lazy" />)}
              </div>
            )}
          </section>
        ))}
        {more}
      </div>
    );
  }
  return (
    <div className="office office-doc" tabIndex={0}>
      <article className="office-page">
        <Blocks blocks={p.blocks ?? []} />
        {(p.blocks ?? []).length === 0 && <p className="office-empty">{t("files.office.empty_doc", "This document has no text.")}</p>}
      </article>
      {more}
    </div>
  );
}

/** 0 → A, 26 → AA */
function column(i: number): string {
  let s = "";
  let n = i + 1;
  while (n > 0) {
    const r = (n - 1) % 26;
    s = String.fromCharCode(65 + r) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

function Runs({ runs }: { runs: Run[] }) {
  return (
    <>
      {runs.map((r, i) => {
        let el: React.ReactNode = r.text;
        if (r.italic) el = <em>{el}</em>;
        if (r.bold) el = <strong>{el}</strong>;
        return <Fragment key={i}>{el}</Fragment>;
      })}
    </>
  );
}

/** Blocks, with list items gathered into lists (nested by level). */
export function Blocks({ blocks }: { blocks: Block[] }) {
  const out: React.ReactNode[] = [];
  let i = 0;
  while (i < blocks.length) {
    const b = blocks[i];
    if (b.type === "item") {
      const items: Extract<Block, { type: "item" }>[] = [];
      while (i < blocks.length && blocks[i].type === "item") items.push(blocks[i++] as Extract<Block, { type: "item" }>);
      out.push(<List key={`l${i}`} items={items} />);
      continue;
    }
    if (b.type === "heading") {
      const H = `h${Math.min(6, Math.max(1, b.level)) + 1}` as "h2";
      out.push(
        <H key={i} className="office-h">
          <Runs runs={b.runs} />
        </H>,
      );
    } else if (b.type === "paragraph")
      out.push(
        <p key={i}>
          <Runs runs={b.runs} />
        </p>,
      );
    else if (b.type === "table")
      out.push(
        <div key={i} className="office-table-wrap">
          <table className="office-table">
            <tbody>
              {b.rows.map((r, ri) => (
                <tr key={ri}>
                  {r.map((c, ci) => (
                    <td key={ci}>{c}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
    i++;
  }
  return <>{out}</>;
}

function List({ items }: { items: Extract<Block, { type: "item" }>[] }) {
  const Tag = items[0]?.ordered ? "ol" : "ul";
  return (
    <Tag className="office-list">
      {items.map((it, i) => (
        <li key={i} style={{ marginInlineStart: `${it.level * 1.4}em` }} data-ordered={it.ordered || undefined}>
          <Runs runs={it.runs} />
        </li>
      ))}
    </Tag>
  );
}
