// Ask your files (P4): a question answered by the server's own language model from the person's
// own files, each [n] in the answer a link to the file it came from. Only with a GPU: otherwise
// a plain "needs a GPU" state, and a word that everything else works without one.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { ai, ApiError, type Answer, type Node } from "../api";
import { openById, useAiStatus } from "../ai";
import { Glyph } from "../filelook";
import { ArrowUp, ChatRound, Lock } from "../icons";
import { PageHead } from "../shell";
import { setTitle } from "../ui";
import { t } from "../i18n";
import { Empty } from "./Lists";

export function AskPage() {
  const [status] = useAiStatus();
  const [q, setQ] = useState("");
  const [asked, setAsked] = useState("");
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  useEffect(() => setTitle(t("files.title.page", "{page} · Files", { page: t("files.place.ask", "Ask") })), []);
  const send = () => {
    const question = q.trim();
    if (!question || busy) return;
    setBusy(true);
    setError(null);
    setAsked(question);
    setAnswer(null);
    ai.ask(question).then(
      (a) => setAnswer(a),
      (e) => setError(e instanceof ApiError && e.status === 409 ? t("files.ask.no_gpu_now", "The server can't answer questions right now: its GPU or language model isn't there.") : (e as Error).message),
    ).finally(() => setBusy(false));
  };
  const gpu = status?.gpu ?? true;
  return (
    <div className="page ask-page">
      <PageHead title={t("files.place.ask", "Ask")} sub={t("files.ask.sub", "Questions answered from your own files, by a model on your server. Nothing leaves it.")} />
      {status && !gpu ? (
        <Empty
          icon={<ChatRound size={30} />}
          title={t("files.ask.needs_gpu.title", "Ask needs a GPU")}
          text={t("files.ask.needs_gpu.text", "Answers and summaries come from a language model that runs on the server's GPU, and this server has none set up. Search by meaning, text in scans, document types, duplicates and tidy-up tips all work without one.")}
        />
      ) : status && !status.on ? (
        <Empty icon={<ChatRound size={30} />} title={t("files.ask.off.title", "Search & AI is off")} text={t("files.ask.off.text", "Turn it on in Settings to ask your files.")} />
      ) : (
        <>
          <form
            className="ask-box panel"
            onSubmit={(e) => {
              e.preventDefault();
              send();
            }}
          >
            <textarea
              ref={input}
              value={q}
              rows={2}
              maxLength={1000}
              autoFocus
              placeholder={t("files.ask.placeholder", "When does my lease end?")}
              aria-label={t("files.ask.question", "Your question")}
              onChange={(e) => setQ(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  send();
                }
              }}
            />
            <button className="ask-send pressable" type="submit" disabled={!q.trim() || busy} aria-label={t("files.ask.send", "Ask")}>
              <ArrowUp size={18} weight="bold" />
            </button>
          </form>
          <p className="ask-note">
            <Lock size={13} /> {t("files.ask.note", "Only your own files are read, never the Vault or files that look sensitive.")}
          </p>
          {asked && (
            <section className="ask-answer panel" aria-live="polite">
              <p className="ask-q">{asked}</p>
              {busy ? (
                <div className="ask-thinking">
                  <span />
                  <span />
                  <span />
                  <em>{t("files.ask.thinking", "Reading your files…")}</em>
                </div>
              ) : error ? (
                <p className="ask-error">{error}</p>
              ) : answer ? (
                <>
                  <p className="ask-text">{cite(answer)}</p>
                  {answer.sources.length > 0 && (
                    <>
                      <h3 className="ask-sources-head">{t("files.ask.sources", "From these files")}</h3>
                      <ol className="ask-sources">
                        {answer.sources.map((s) => (
                          <li key={s.n}>
                            <button className="ask-source pressable" onClick={() => openById(s.id)}>
                              <span className="ask-n">{s.n}</span>
                              <Glyph node={{ kind: s.kind } as Node} size={22} />
                              <span className="ask-src-text">
                                <strong>
                                  <bdi>{s.name}</bdi>
                                </strong>
                                {s.folderName && <span className="muted"><bdi>{s.folderName}</bdi></span>}
                                <span className="ask-passage">{s.passage}</span>
                              </span>
                            </button>
                          </li>
                        ))}
                      </ol>
                    </>
                  )}
                </>
              ) : null}
            </section>
          )}
        </>
      )}
    </div>
  );
}

/** The answer with each [n] a button that opens its file. */
function cite(a: Answer): ReactNode[] {
  return a.answer.split(/(\[\d+\])/).map((part, i) => {
    const m = /^\[(\d+)\]$/.exec(part);
    const src = m && a.sources.find((s) => s.n === Number(m[1]));
    if (!src) return part;
    return (
      <button key={i} className="ask-cite" onClick={() => openById(src.id)} title={src.name}>
        {src.n}
      </button>
    );
  });
}
