// What every block shares (packages/contracts/ui/README.md § 4.1): size, space, background, border, shadow,
// visual transforms, `frame` and `span` in the parent's layout, accessibility, the gestures and the
// context menu. Each block draws its own element through <Frame>.
import { useCallback, useContext, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ElementType, type KeyboardEvent, type ReactNode } from "react";
import type { Block, Json } from "@ownwing/sdk/ui";
import { runActions } from "../runtime/actions.ts";
import { GestureEngine, type GestureConfig, type Out } from "../runtime/gestures.ts";
import { color, isSolid, radius, space, transition } from "../runtime/style.ts";
import { fillCss, gradientInk, readFill, type Box } from "../runtime/fill.ts";
import { isMap, truthyJson, warn, type Scope } from "../runtime/values.ts";
import { InkContext, LayoutContext, ScopeContext, useApp, useEval, useScreen, type Axis } from "./context.tsx";
import { resolveColor, themeInk } from "./appearance.ts";
import { Menu, resolveMenu, useMenuState } from "./menu.tsx";
import { MenuShortcuts } from "./shortcuts.tsx";

const num = (v: Json | undefined): number | undefined => (typeof v === "number" && Number.isFinite(v) ? v : undefined);
const px = (n: number | undefined) => (n === undefined ? undefined : `${n}px`);

/** Runs actions in this block's place (its item, its form, its box…), with `extra` roots on top. */
export function useRun(blockId?: string) {
  const app = useApp();
  const screen = useScreen();
  const locals = useContext(ScopeContext);
  const id = useId();
  return useCallback(
    (actions: unknown, extra: Scope = {}) =>
      runActions(actions as never, {
        ctrl: screen.ctrl,
        client: app.client,
        host: screen.host,
        env: app.env,
        connectivity: app.connectivity,
        // a tap's `event` ({x, y}) adds to the `event` a block's place already has (a table row's {key, item, index})
        extra: { ...locals, ...extra, ...(isMap(locals.event) && isMap(extra.event) ? { event: { ...locals.event, ...extra.event } } : {}) },
        block: blockId ?? id,
      }),
    [app, screen.ctrl, screen.host, locals, id, blockId],
  );
}

type Pad = { top?: number; bottom?: number; start?: number; end?: number };
function padding(v: Json | undefined): Pad | undefined {
  const s = space(v);
  if (s !== undefined) return { top: s, bottom: s, start: s, end: s };
  if (!isMap(v)) return undefined;
  const p: Pad = {};
  const set = (keys: (keyof Pad)[], val: Json | undefined) => {
    const n = space(val);
    if (n !== undefined) for (const k of keys) p[k] = n;
  };
  set(["top", "bottom", "start", "end"], v.all);
  set(["start", "end"], v.horizontal);
  set(["top", "bottom"], v.vertical);
  set(["top"], v.top);
  set(["bottom"], v.bottom);
  set(["start"], v.start);
  set(["end"], v.end);
  return p;
}

/** only what floats has a shadow: `sm`, a card's, draws none */
const SHADOWS: Record<string, string> = { sm: "none", md: "var(--shadow-float)", lg: "var(--shadow-float)" };
const ALIGN_SELF: Record<string, string> = { start: "flex-start", center: "center", end: "flex-end", stretch: "stretch" };

export interface FrameProps {
  block: Block;
  as?: ElementType;
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
  /** the element is a control already: no role, no tab stop, no tap handling of its own */
  native?: boolean;
  role?: string;
  attrs?: Record<string, unknown>;
  /** the element is what `absolute` children are measured against */
  elRef?: React.Ref<HTMLElement>;
  /** the layout this block gives its own children (provided by the block) */
  childAxis?: Axis;
  /** a fill the block paints itself (a `shape`'s `fill`), evaluated: drawn as the background, without the ink rule */
  paint?: unknown;
}

export function Frame({ block, as: Tag = "div", className, style, children, native, role, attrs, elRef, paint }: FrameProps) {
  const x = useEval();
  const app = useApp();
  const { snap } = useScreen();
  const layout = useContext(LayoutContext);
  const run = useRun();
  const ownRef = useRef<HTMLElement | null>(null);
  const val = x.val;
  const rtl = app.rtl;
  const sign = rtl ? -1 : 1;

  // --- style ---------------------------------------------------------------------------------
  const s: CSSProperties = {};
  const pad = padding(x.deep(block.padding));
  if (pad) {
    if (pad.top !== undefined) s.paddingBlockStart = pad.top;
    if (pad.bottom !== undefined) s.paddingBlockEnd = pad.bottom;
    if (pad.start !== undefined) s.paddingInlineStart = pad.start;
    if (pad.end !== undefined) s.paddingInlineEnd = pad.end;
  }
  const w = val(block.width);
  const h = val(block.height);
  if (w === "fill") {
    if (layout.axis === "row") Object.assign(s, { flex: "1 1 0", minWidth: 0 });
    else s.width = "100%";
  } else if (num(w) !== undefined) Object.assign(s, { width: px(num(w)), flexShrink: 0 });
  if (h === "fill") {
    if (layout.axis === "col") Object.assign(s, { flex: "1 1 0", minHeight: 0 });
    else s.height = "100%";
  } else if (num(h) !== undefined) Object.assign(s, { height: px(num(h)), flexShrink: 0 });
  const minW = num(val(block.minWidth));
  const minH = num(val(block.minHeight));
  if (minW !== undefined) s.minWidth = minW;
  if (minH !== undefined) s.minHeight = minH;
  const maxW = val(block.maxWidth);
  const maxH = val(block.maxHeight);
  if (maxW === "readable") Object.assign(s, { maxWidth: 680, marginInline: "auto", width: s.width ?? "100%" });
  else if (maxW === "fill") s.maxWidth = "100%";
  else if (num(maxW) !== undefined) s.maxWidth = num(maxW);
  if (maxH === "fill") s.maxHeight = "100%";
  else if (num(maxH) !== undefined) s.maxHeight = num(maxH);
  const ar = num(val(block.aspectRatio));
  if (ar) s.aspectRatio = String(ar);
  const grow = num(val(block.grow));
  // a share of the stack's leftover main-axis space (README § 5.1). In a column the content's height stays the floor
  // (min-height auto): a vertical stack with no height of its own (in a scroll) has nothing left over, and the child
  // keeps its own height instead of collapsing to zero, as on the iPhone and Android.
  if (grow !== undefined && grow > 0) {
    if (layout.axis === "col") Object.assign(s, { flex: `${grow} 1 0`, minWidth: s.minWidth ?? 0 });
    else Object.assign(s, { flex: `${grow} 1 0`, minWidth: s.minWidth ?? 0, minHeight: s.minHeight ?? 0 });
  }
  const self = val(block.alignSelf);
  if (typeof self === "string" && ALIGN_SELF[self]) s.alignSelf = ALIGN_SELF[self];

  // fills: a colour or a gradient (README § 3); a radial gradient's radius needs the box
  const bgFill = block.background === undefined ? null : readFill(x.deep(block.background), warn);
  const paintFill = paint === undefined ? null : readFill(paint as Json, warn);
  const drawn = paintFill ?? bgFill;
  const radial = drawn?.kind === "gradient" && drawn.gradient.kind === "radial";
  const [box, setBox] = useState<Box | null>(null);
  useEffect(() => {
    const el = ownRef.current;
    if (!radial || !el) return;
    const measure = () => setBox((b) => (b && b.w === el.offsetWidth && b.h === el.offsetHeight ? b : { w: el.offsetWidth, h: el.offsetHeight }));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [radial]);
  const bg = fillCss(drawn, rtl, box);
  if (bg) {
    s.background = bg;
    if (drawn?.kind === "gradient" || drawn?.kind === "pattern") s.backgroundOrigin = "border-box"; // a border must not repeat the other end of the gradient
  }
  // the ink rule: text in ink, ink2, ink3 on a gradient takes the ink that reads best, down to a plain background of its own
  const inRegion = useContext(InkContext);
  const scheme = String(x.env.colorScheme ?? "light");
  let region: boolean | null = null;
  if (bgFill?.kind === "gradient" || bgFill?.kind === "pattern") {
    const resolve = resolveColor(scheme);
    const ink = gradientInk(bgFill, resolve, resolve("surface") ?? [255, 255, 255, 1]);
    if (ink) {
      Object.assign(s, { "--ink": ink.ink, "--ink-2": ink.ink2, "--ink-3": ink.ink3 });
      region = true;
    }
  } else if (bgFill && isSolid(bgFill.value)) region = true; // a body of colour: `.ow-on-solid` sets its inks (styles/ui.css)
  else if (bgFill && bgFill.value !== "clear" && inRegion) {
    const t = themeInk();
    Object.assign(s, { "--ink": t.ink, "--ink-2": t.ink2, "--ink-3": t.ink3 });
    region = false;
  }
  const rad = radius(val(block.cornerRadius));
  if (rad !== undefined) s.borderRadius = rad;
  const bd = x.deep(block.border);
  if (isMap(bd)) {
    s.border = `${num(bd.width) ?? 1}px solid ${color(bd.color) ?? "var(--line)"}`;
    s.boxSizing = "border-box";
  }
  const sh = val(block.shadow);
  if (typeof sh === "string" && SHADOWS[sh]) s.boxShadow = SHADOWS[sh];
  if (block.clip !== undefined && truthyJson(val(block.clip))) s.overflow = "hidden";

  const disabled = block.disabled !== undefined && truthyJson(val(block.disabled));
  const op = num(val(block.opacity));
  if (op !== undefined || disabled) s.opacity = (op ?? 1) * (disabled ? 0.4 : 1);
  const off = x.deep(block.offset);
  const rot = num(val(block.rotation));
  const sc = num(val(block.scale));
  const fr = x.deep(block.frame);
  const transforms: string[] = [];
  if (layout.axis === "abs" && isMap(fr)) {
    Object.assign(s, { position: "absolute", insetInlineStart: 0, top: 0 });
    if (num(fr.width) !== undefined) s.width = num(fr.width);
    if (num(fr.height) !== undefined) s.height = num(fr.height);
    transforms.push(`translate(${(num(fr.x) ?? 0) * sign}px, ${num(fr.y) ?? 0}px)`);
  }
  if (isMap(off)) transforms.push(`translate(${(num(off.x) ?? 0) * sign}px, ${num(off.y) ?? 0}px)`);
  if (rot) transforms.push(`rotate(${rot * sign}deg)`);
  if (sc !== undefined && sc !== 1) transforms.push(`scale(${sc})`);
  if (transforms.length) s.transform = transforms.join(" ");
  const z = num(val(block.zIndex));
  if (z) s.zIndex = z;
  const span = num(val(block.span));
  if (layout.axis === "grid" && span && span > 1) s.gridColumn = `span ${span}`;

  // animations run while a `set` with `animate` settles; the block's own `animate` wins (README § 4.1)
  const anim = snap.animating ? ((block.animate as typeof snap.animating | undefined) ?? snap.animating) : null;
  const tr = transition(anim, "transform, opacity, background-color, width, height, box-shadow", app.reducedMotion);
  if (tr) s.transition = tr;

  // --- accessibility -------------------------------------------------------------------------
  const a11y = block.a11y;
  const label = a11y?.label === undefined ? undefined : String(val(a11y.label) ?? "");
  const hint = a11y?.hint === undefined ? undefined : String(val(a11y.hint) ?? "");
  const aval = a11y?.value === undefined ? undefined : String(val(a11y.value) ?? "");
  const hidden = a11y?.hidden !== undefined && truthyJson(val(a11y.hidden));

  // --- gestures and the menu -----------------------------------------------------------------
  const menuItems = useMemo(() => resolveMenu(block.menu, val), [block.menu, val]);
  const hasMenu = menuItems.length > 0;
  const od = block.onDrag;
  const interactive = !!(block.onTap || block.onLongPress || od || block.onPinch);
  const cfg = (): GestureConfig => ({
    tap: !!block.onTap,
    longPress: !!block.onLongPress,
    menu: hasMenu,
    drag: od ? { axis: od.axis ?? "both", minDistance: od.minDistance ?? 8, activation: od.activation ?? "immediate", start: !!od.start, change: !!od.change, end: !!od.end, cancel: !!od.cancel } : undefined,
    pinch: !!block.onPinch,
    scrolls: layout.scrolls,
  });
  const latest = useRef({ block, run, cfg, layout, rtl });
  useEffect(() => {
    latest.current = { block, run, cfg, layout, rtl };
  });
  const menu = useMenuState();
  const engine = useRef<GestureEngine | null>(null);
  const frame = useRef<{ raf: number; ev: Record<string, Json> } | null>(null);

  const place = useCallback((cx: number, cy: number) => {
    const l = latest.current;
    const el = (l.layout.abs?.current ?? ownRef.current) as HTMLElement | null;
    const r = el?.getBoundingClientRect();
    if (!r) return { x: cx, y: cy };
    return { x: l.rtl ? r.right - cx : cx - r.left, y: cy - r.top };
  }, []);

  if (!engine.current && (interactive || hasMenu)) {
    engine.current = new GestureEngine(
      () => latest.current.cfg(),
      (o: Out) => {
        const l = latest.current;
        const b = l.block;
        const m = l.rtl ? -1 : 1;
        switch (o.type) {
          case "tap":
            void l.run(b.onTap, { event: place(o.x, o.y) });
            break;
          case "longPress":
            void l.run(b.onLongPress, { event: place(o.x, o.y) });
            break;
          case "menu":
            menu.openAt({ x: o.x, y: o.y });
            break;
          case "dragStart":
            void l.run(b.onDrag?.start, { event: { dx: 0, dy: 0, ...place(o.x, o.y), vx: 0, vy: 0 } });
            break;
          case "dragChange": {
            const e = { dx: o.dx * m, dy: o.dy, ...place(o.x, o.y), vx: 0, vy: 0 };
            // coalesced to one run per frame; the `set`s inside run synchronously (README § 4.6)
            if (frame.current) frame.current.ev = e;
            else {
              frame.current = { ev: e, raf: requestAnimationFrame(() => {
                const f = frame.current;
                frame.current = null;
                if (f) void latest.current.run(latest.current.block.onDrag?.change, { event: f.ev });
              }) };
            }
            break;
          }
          case "dragEnd":
            if (frame.current) {
              cancelAnimationFrame(frame.current.raf);
              frame.current = null;
            }
            void l.run(b.onDrag?.end, { event: { dx: o.dx * m, dy: o.dy, ...place(o.x, o.y), vx: o.vx * m, vy: o.vy } });
            break;
          case "dragCancel":
            if (frame.current) {
              cancelAnimationFrame(frame.current.raf);
              frame.current = null;
            }
            void l.run(b.onDrag?.cancel, {});
            break;
          case "pinchChange":
            void l.run(b.onPinch?.change, { event: { scale: o.scale, ...place(o.x, o.y) } });
            break;
          case "pinchEnd":
            void l.run(b.onPinch?.end, { event: { scale: o.scale, ...place(o.x, o.y) } });
            break;
        }
      },
    );
  }
  useEffect(() => () => engine.current?.dispose(), []);

  // a trackpad pinch arrives as ctrl + wheel
  useEffect(() => {
    const el = ownRef.current;
    if (!el || !block.onPinch) return;
    let scale = 1;
    let idle: ReturnType<typeof setTimeout> | undefined;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      scale *= Math.exp(-e.deltaY * 0.01);
      const p = place(e.clientX, e.clientY);
      void latest.current.run(latest.current.block.onPinch?.change, { event: { scale, ...p } });
      clearTimeout(idle);
      idle = setTimeout(() => {
        void latest.current.run(latest.current.block.onPinch?.end, { event: { scale, ...p } });
        scale = 1;
      }, 160);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [block.onPinch, place]);

  const pe = (e: React.PointerEvent, kind?: string) => ({ id: e.pointerId, x: e.clientX, y: e.clientY, kind: (kind ?? e.pointerType) as "mouse" | "touch" | "pen", button: e.button, t: e.timeStamp });
  const handlers: Record<string, unknown> = {};
  if (engine.current) {
    handlers.onPointerDown = (e: React.PointerEvent) => {
      engine.current?.down(pe(e));
    };
    handlers.onPointerMove = (e: React.PointerEvent) => {
      const g = engine.current;
      if (!g) return;
      g.move(pe(e));
      if (g.dragging && !(e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    };
    handlers.onPointerUp = (e: React.PointerEvent) => engine.current?.up(pe(e));
    handlers.onPointerCancel = (e: React.PointerEvent) => engine.current?.cancel(e.pointerId);
    handlers.onClickCapture = (e: React.MouseEvent) => {
      // a click that follows a drag or a long press is not a second tap
      if (engine.current?.swallowClick) {
        e.stopPropagation();
        e.preventDefault();
        if (engine.current) engine.current.moved = false;
      }
    };
    handlers.onContextMenu = (e: React.MouseEvent) => {
      if (!hasMenu) return;
      e.preventDefault();
      menu.openAt({ x: e.clientX, y: e.clientY });
    };
    if (od) {
      const eff = od.activation === "longPress" || (od.axis === "y" && layout.scrolls.y) || (od.axis === "x" && layout.scrolls.x);
      s.touchAction = eff ? "none" : od.axis === "x" ? "pan-y" : od.axis === "y" ? "pan-x" : "none";
      s.userSelect = "none";
      s.WebkitUserSelect = "none";
    } else if (block.onPinch) s.touchAction = "none";
    if (block.onLongPress || hasMenu) s.WebkitTouchCallout = "none";
  }
  // pointer taps on a native control are its own click; the keyboard reaches everything else
  const key = (e: KeyboardEvent) => {
    if (native || e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      const r = ownRef.current?.getBoundingClientRect();
      const p = r ? place(r.left + r.width / 2, r.top + r.height / 2) : { x: 0, y: 0 };
      void run(block.onTap, { event: p });
    } else if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
      if (hasMenu && ownRef.current) {
        e.preventDefault();
        menu.openAt({ el: ownRef.current });
      }
    }
  };
  const tappable = !!block.onTap && !native;
  const [pressed, setPressed] = useState(false);
  const setRef = (el: HTMLElement | null) => {
    ownRef.current = el;
    if (typeof elRef === "function") elRef(el);
    else if (elRef) (elRef as { current: HTMLElement | null }).current = el;
  };

  const roleAttr = role ?? a11y?.role ?? (tappable ? "button" : undefined);
  const aria: Record<string, unknown> = {};
  if (label !== undefined) aria["aria-label"] = label;
  if (hint) aria["aria-description"] = hint;
  if (aval !== undefined) aria["aria-valuetext"] = aval;
  if (hidden) aria["aria-hidden"] = true;
  if (roleAttr && roleAttr !== "none") aria.role = roleAttr === "toggle" ? "switch" : roleAttr === "adjustable" ? "slider" : roleAttr === "header" ? "heading" : roleAttr;
  else if (roleAttr === "none") aria.role = "presentation";
  if (aria.role === "heading") aria["aria-level"] = 2;
  if (label !== undefined && !aria.role && !native && Tag === "div") aria.role = "group";

  const cls = [className, bgFill && isSolid(bgFill.value) ? "ow-on-solid" : region === false ? "ow-on-plain" : "", interactive && !native ? "ow-tap" : "", pressed ? "is-pressed" : "", disabled ? "is-disabled" : "", block.transition && block.transition !== "opacity" ? `ow-enter-${block.transition}` : ""].filter(Boolean).join(" ");
  return (
    <>
      <Tag
        ref={setRef}
        className={cls || undefined}
        style={{ ...style, ...s }}
        data-block-id={block.id}
        data-bg={bgFill?.kind === "color" ? (bgFill.value as string) : undefined}
        tabIndex={tappable || (od && !native) ? 0 : undefined}
        aria-disabled={disabled || undefined}
        {...aria}
        {...handlers}
        onKeyDown={interactive && !native ? key : undefined}
        onPointerDownCapture={tappable ? () => setPressed(true) : undefined}
        onPointerUpCapture={tappable ? () => setPressed(false) : undefined}
        onPointerLeave={tappable ? () => setPressed(false) : undefined}
        {...attrs}
      >
        {region === null ? children : <InkContext.Provider value={region}>{children}</InkContext.Provider>}
      </Tag>
      {hasMenu ? <MenuShortcuts items={menuItems} run={(a) => void run(a)} /> : null}
      {menu.anchor && hasMenu ? (
        <Menu
          items={menuItems}
          anchor={menu.anchor}
          onClose={menu.close}
          onPick={(a) => {
            menu.close();
            void run(a);
          }}
        />
      ) : null}
    </>
  );
}
