// The motion grammar, shared with the other OwnWing apps: a strong ease-out for anything arriving or settling,
// a gentle in-out for things moving across the screen, blur for things coming into focus.
import { useLayoutEffect, useRef, type ElementType } from "react";
import { flushSync } from "react-dom";
import gsap from "gsap";
import { CustomEase } from "gsap/CustomEase";

gsap.registerPlugin(CustomEase);
CustomEase.create("notes.out", "0.23, 1, 0.32, 1");
CustomEase.create("notes.inOut", "0.77, 0, 0.175, 1");
gsap.defaults({ ease: "notes.out", duration: 0.28 });
gsap.config({ nullTargetWarn: false });

export { gsap };

export const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;

// The first paint shows the page complete; entrances play only on screens reached by navigating.
let booted = false;
export const isBooting = () => !booted;
export const markBooted = () => {
  booted = true;
};

/**
 * A pill that slides under the active item of a group. Items mark themselves with
 * [data-active="true"]; the indicator glides from wherever it is, so a quick second click
 * retargets mid-flight instead of jumping.
 */
export function useSlideIndicator<C extends HTMLElement, I extends HTMLElement>(key: string) {
  const container = useRef<C>(null);
  const indicator = useRef<I>(null);
  const placed = useRef(false);
  const slide = useRef<gsap.core.Tween | null>(null);
  const shown = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const c = container.current;
    const ind = indicator.current;
    if (!c || !ind) return;
    const place = () => {
      const active = c.querySelector<HTMLElement>('[data-active="true"]');
      if (!active) {
        gsap.to(ind, { opacity: 0, duration: 0.15, overwrite: true });
        shown.current = null;
        return;
      }
      const box = { x: active.offsetLeft, y: active.offsetTop, width: active.offsetWidth, height: active.offsetHeight, opacity: 1 };
      // a new place slides; the same place growing or shrinking (the sidebar opening, the window
      // resizing) follows at once, unless a slide is still running: then it retargets (never snaps
      // under it), so a tab growing its label mid-slide just bends the path
      const moving = slide.current?.isActive() ?? false;
      if (!placed.current || reduced() || (shown.current === active && !moving)) gsap.set(ind, { ...box, overwrite: true });
      else slide.current = gsap.to(ind, { ...box, duration: 0.42, ease: "notes.inOut", overwrite: true });
      shown.current = active;
      placed.current = true;
      c.dataset.slideReady = "";
    };
    place();
    // follow the items' sizes (the phone tab grows a label, the window resizes), never the
    // indicator's own: its width changes on every frame of a slide
    const ro = new ResizeObserver((entries) => {
      if (entries.some((e) => e.target !== ind)) place();
    });
    ro.observe(c);
    for (const el of c.children) if (el !== ind) ro.observe(el);
    // and once more when a width transition around it ends (the sidebar opening or closing)
    const ended = (e: TransitionEvent) => {
      if (e.propertyName === "width" && e.target instanceof Node && e.target.contains(c)) place();
    };
    document.addEventListener("transitionend", ended);
    return () => {
      ro.disconnect();
      document.removeEventListener("transitionend", ended);
    };
  }, [key]);
  return { container, indicator };
}

/** Words arrive one by one out of a blur. They stay real words, so the title reads and selects normally. */
export function BlurText({ text, as: Tag = "span", className, delay = 0 }: { text: string; as?: ElementType; className?: string; delay?: number }) {
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!ref.current || isBooting() || reduced()) return;
    const tw = gsap.from(ref.current.querySelectorAll("[data-word]"), { opacity: 0, y: 10, filter: "blur(10px)", duration: 0.7, stagger: 0.07, delay, ease: "notes.out", clearProps: "all" });
    return () => void tw.revert();
  }, [text, delay]);
  const words = text.split(" ");
  return (
    <Tag ref={ref} className={className}>
      <bdi>
        {words.map((w, i) => (
          <span key={`${w}-${i}`} data-word className="word">
            {w}
            {i < words.length - 1 ? " " : ""}
          </span>
        ))}
      </bdi>
    </Tag>
  );
}

/**
 * Cards marked [data-enter] rise out of a soft blur in a cascade when a screen opens.
 * Call again with new `deps` (content arrived) and only the newcomers animate.
 */
export function useEnter<T extends HTMLElement>(deps: unknown[] = []) {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const root = ref.current;
    if (!root || isBooting() || reduced()) return;
    const items = [...root.querySelectorAll<HTMLElement>("[data-enter]:not([data-entered])")];
    items.forEach((el) => (el.dataset.entered = ""));
    if (!items.length) return;
    gsap.from(items, { y: 18, scale: 0.985, opacity: 0, filter: "blur(8px)", duration: 0.65, stagger: { each: 0.06, amount: Math.min(0.5, items.length * 0.06) }, ease: "notes.out", clearProps: "transform,opacity,filter" });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return ref;
}

type VTDoc = Document & { startViewTransition?: (cb: () => void) => { finished: Promise<void> } };

/**
 * Runs a look change as a View Transition: "theme" spreads the new light or dark look from `origin`
 * as a soft circle; "fade" cross-fades (an accent change, or any change under reduced motion).
 */
export function transition(change: () => void, kind: "theme" | "fade", origin?: HTMLElement | { x: number; y: number } | null) {
  const d = document as VTDoc;
  if (!d.startViewTransition || document.visibilityState !== "visible") {
    change();
    return;
  }
  const html = document.documentElement;
  const k = kind === "theme" && reduced() ? "fade" : kind;
  html.dataset.vt = k;
  if (k === "theme") {
    let x = innerWidth / 2;
    let y = 0;
    if (origin instanceof HTMLElement) {
      const r = origin.getBoundingClientRect();
      x = r.left + r.width / 2;
      y = r.top + r.height / 2;
    } else if (origin) ({ x, y } = origin);
    const reach = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)) + 120;
    html.style.setProperty("--vt-x", `${x}px`);
    html.style.setProperty("--vt-y", `${y}px`);
    html.style.setProperty("--vt-reach", `${reach}px`);
  }
  const t = d.startViewTransition(() => flushSync(change));
  t.finished.finally(() => {
    delete html.dataset.vt;
  });
}
