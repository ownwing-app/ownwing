// The year index down the right edge: drag anywhere on it to jump through the whole library in one
// gesture, or type a month and year ("août 2023", "July 2019", "مارس 2024") to go straight there.
import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import type { Timeline } from "../api";
import { monthLine, parseGoto } from "../format";
import { t } from "../i18n";
import type { Layout } from "./layout";
import { sectionAt } from "./Grid";

interface Props {
  layout: Layout;
  timeline: Timeline;
  hostRef: RefObject<HTMLDivElement | null>;
}

export function Scrubber({ layout: L, timeline: tl, hostRef }: Props) {
  const track = useRef<HTMLDivElement>(null);
  const [frac, setFrac] = useState(0);
  const [active, setActive] = useState(false);
  const [label, setLabel] = useState("");
  const [going, setGoing] = useState(false);
  const [q, setQ] = useState("");
  const idle = useRef(0);

  const years = useMemo(() => {
    const out: { year: number; y: number }[] = [];
    let last = -1;
    for (const s of L.sections) {
      const yr = new Date(tl.taken[s.start] * 1000).getUTCFullYear();
      if (yr !== last) {
        out.push({ year: yr, y: s.y });
        last = yr;
      }
    }
    return out;
  }, [L, tl]);

  const gridTop = () => (hostRef.current ? hostRef.current.getBoundingClientRect().top + window.scrollY : 0);
  const span = () => Math.max(1, L.height - window.innerHeight * 0.6);

  useEffect(() => {
    let raf = 0;
    let first = true;
    const on = () => {
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const y = window.scrollY - gridTop();
        setFrac(Math.min(1, Math.max(0, y / span())));
        const s = sectionAt(L, Math.max(0, y + 140));
        if (L.sections[s]) setLabel(monthLine(tl.taken[L.sections[s].start]));
        // only real scrolling shows the index, not the first render
        if (first) {
          first = false;
          return;
        }
        setActive(true);
        clearTimeout(idle.current);
        idle.current = window.setTimeout(() => setActive(false), 1400);
      });
    };
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => {
      window.removeEventListener("scroll", on);
      cancelAnimationFrame(raf);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [L, tl]);

  const jumpTo = (clientY: number) => {
    const r = track.current!.getBoundingClientRect();
    const f = Math.min(1, Math.max(0, (clientY - r.top) / r.height));
    window.scrollTo({ top: gridTop() + f * span(), behavior: "instant" as ScrollBehavior });
  };

  const onDown = (e: React.PointerEvent) => {
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    document.documentElement.classList.add("scrubbing");
    jumpTo(e.clientY);
  };
  const onMove = (e: React.PointerEvent) => {
    if ((e.target as HTMLElement).hasPointerCapture?.(e.pointerId)) jumpTo(e.clientY);
  };
  const onUp = () => document.documentElement.classList.remove("scrubbing");

  const go = (e: React.FormEvent) => {
    e.preventDefault();
    const g = parseGoto(q);
    if (!g) return;
    // newest first: the first section on or before the end of the requested month/year
    const end = g.month === undefined ? Date.UTC(g.year + 1, 0, 1) / 1000 : Date.UTC(g.year, g.month + 1, 1) / 1000;
    const s = L.sections.find((sec) => tl.taken[sec.start] < end) ?? L.sections[L.sections.length - 1];
    window.scrollTo({ top: gridTop() + s.y - 8, behavior: "instant" as ScrollBehavior });
    setGoing(false);
    setQ("");
  };

  return (
    <div className={`scrubber${active ? " active" : ""}`} aria-label={t("photos.scrubber.label", "Jump to a date")}>
      <div className="scrub-track" ref={track} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
        {years.map((y, i) => {
          const top = Math.min(1, y.y / span());
          // keep labels from colliding on short tracks
          const prev = years[i - 1];
          if (prev && top - Math.min(1, prev.y / span()) < 0.035) return null;
          return (
            <span key={y.year} className="scrub-year" style={{ top: `${top * 100}%` }}>
              {y.year}
            </span>
          );
        })}
        <span className="scrub-thumb" style={{ top: `${frac * 100}%` }}>
          <button type="button" className="scrub-label" onClick={() => setGoing(true)} title={t("photos.scrubber.go_month", "Go to a month")}>
            {label}
          </button>
        </span>
      </div>
      {going && (
        <form className="scrub-go" onSubmit={go}>
          <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} onBlur={() => setTimeout(() => setGoing(false), 150)}
            placeholder={t("photos.scrubber.go_hint", "July 2019")} aria-label={t("photos.scrubber.go_label", "Go to month and year")} dir="auto" />
        </form>
      )}
    </div>
  );
}
