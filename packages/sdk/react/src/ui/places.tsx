// The shell's places (ownwing-design references/app-shell.md): the first page's `tabs` block is the app's places.
// From 768 × 500 its list moves into the shell's sidebar (a portal into the sidebar's nav); below, it is the phone's
// floating tab bar. Either way one indicator (an ink capsule on the paint, a drop of the app's colour in the phone's ink bar) slides to the open place.
import { createContext, useCallback, useEffect, useLayoutEffect, useRef } from "react";

export interface PlacesHost {
  /** the sidebar's list, where the places go (null in the phone's layout) */
  slot: HTMLElement | null;
  /** over the places, where the first page's New button goes (toolbar.tsx); null without a sidebar */
  add: HTMLElement | null;
  /** a tabs block's list is in the sidebar (or no longer is); `settings` opens its Settings place, if it has one */
  claim: (on: boolean, settings?: () => void) => void;
  /** a page pushed over the first one: choosing a place goes back to it */
  covered: boolean;
  toRoot: () => void;
}

/** Given by the first page of the stack only; a tabs block inside it hides it from its own children. */
export const PlacesContext = createContext<PlacesHost | null>(null);

/** The indicator that slides between a list's items (`[data-active]`), measured again when the list resizes
 * (the sidebar opening or closing ends a width transition). Before it is placed, the active item paints its own. */
export function useSlider(active: string | undefined, axis: "x" | "y") {
  const list = useRef<HTMLDivElement | null>(null);
  const ind = useRef<HTMLSpanElement | null>(null);
  const first = useRef(true);
  const place = useCallback(() => {
    const l = list.current;
    const i = ind.current;
    if (!l || !i) return;
    const on = l.querySelector<HTMLElement>('[data-active="true"]');
    if (!on) {
      i.style.opacity = "0";
      return;
    }
    const s = i.style;
    if (first.current) s.transition = "none";
    s.width = `${on.offsetWidth}px`;
    s.height = `${on.offsetHeight}px`;
    s.transform = `translate(${on.offsetLeft}px, ${on.offsetTop}px)`;
    s.opacity = "1";
    l.dataset.slideReady = "";
    if (first.current) {
      void i.offsetWidth;
      s.transition = "";
      first.current = false;
    }
  }, []);
  useLayoutEffect(place, [active, place]);
  useEffect(() => {
    const l = list.current;
    if (!l || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(place);
    ro.observe(l);
    for (const c of l.children) ro.observe(c);
    const end = () => place();
    window.addEventListener("transitionend", end);
    return () => {
      ro.disconnect();
      window.removeEventListener("transitionend", end);
    };
  }, [place, axis]);
  return { list, ind };
}
