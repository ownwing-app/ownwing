// The frame's motion, as in Files and Photos (their motion.tsx), drawn with CSS transitions: an
// ink capsule that slides under the open place of a group.
import { useLayoutEffect, useRef } from "react";

export const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const SLIDE = "transform .42s var(--ease-in-out), width .42s var(--ease-in-out), height .42s var(--ease-in-out), opacity .15s ease";

/**
 * A pill that slides under the active item of a group. Items mark themselves with
 * [data-active="true"]; the indicator glides from wherever it is (a second click retargets it
 * mid-flight), and follows at once when the same item only changes size (the sidebar opening).
 */
export function useSlideIndicator<C extends HTMLElement, I extends HTMLElement>(key: string) {
  const container = useRef<C>(null);
  const indicator = useRef<I>(null);
  const placed = useRef(false);
  const shown = useRef<HTMLElement | null>(null);
  const until = useRef(0);
  useLayoutEffect(() => {
    const c = container.current;
    const ind = indicator.current;
    if (!c || !ind) return;
    const place = () => {
      const active = c.querySelector<HTMLElement>('[data-active="true"]');
      if (!active) {
        ind.style.transition = "opacity .15s ease";
        ind.style.opacity = "0";
        shown.current = null;
        return;
      }
      const moving = performance.now() < until.current;
      const slide = placed.current && !reduced() && shown.current !== null && (shown.current !== active || moving);
      if (slide && shown.current !== active) until.current = performance.now() + 420;
      ind.style.transition = slide ? SLIDE : "none";
      ind.style.transform = `translate(${active.offsetLeft}px, ${active.offsetTop}px)`;
      ind.style.width = `${active.offsetWidth}px`;
      ind.style.height = `${active.offsetHeight}px`;
      ind.style.opacity = "1";
      shown.current = active;
      placed.current = true;
      c.dataset.slideReady = "";
    };
    place();
    // follow the items' sizes (a tab growing its label, the window resizing), never the indicator's own
    const ro = new ResizeObserver((entries) => {
      if (entries.some((e) => e.target !== ind)) place();
    });
    ro.observe(c);
    for (const el of c.children) if (el !== ind) ro.observe(el);
    // and once more when a width transition around it ends (the sidebar opening or closing)
    const ended = (e: TransitionEvent) => {
      if (e.propertyName === "width" && e.target instanceof Node && e.target !== ind && e.target.contains(c)) place();
    };
    document.addEventListener("transitionend", ended);
    return () => {
      ro.disconnect();
      document.removeEventListener("transitionend", ended);
    };
  }, [key]);
  return { container, indicator };
}
