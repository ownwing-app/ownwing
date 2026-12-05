// Primitives that lay out: stacks, zstack, overlay, absolute, grid, scroll, spacer, divider
// (packages/contracts/ui/README.md §§ 4.2, 5).
import { useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { Block, Json } from "@ownwing/sdk/ui";
import { color, space } from "../runtime/style.ts";
import { truthyJson } from "../runtime/values.ts";
import { Frame, useRun } from "./frame.tsx";
import { BlockView, ChildLayout, Kids, register, type BlockProps } from "./block.tsx";
import { LayoutContext, ScopeContext, ScopeProvider, useApp, useEval } from "./context.tsx";

const gap = (v: Json | undefined, dflt = 8) => space(v) ?? dflt;
const CROSS: Record<string, string> = { start: "flex-start", center: "center", end: "flex-end", stretch: "stretch", top: "flex-start", bottom: "flex-end", baseline: "baseline" };

function Stack({ block, axis }: BlockProps & { axis: "row" | "col" }) {
  const x = useEval();
  const spacing = gap(x.val(block.spacing));
  const align = String(x.val(block.align) ?? (axis === "col" ? "start" : "center"));
  const lazy = block.lazy !== undefined && truthyJson(x.val(block.lazy));
  const style: CSSProperties = { display: "flex", flexDirection: axis === "col" ? "column" : "row", gap: spacing, alignItems: CROSS[align] ?? "center" };
  // a stack that stretches its children fills its own parent's cross axis too
  if (align === "stretch" && axis === "col") style.alignSelf = "stretch";
  return (
    <Frame block={block} className={`ow-${axis === "col" ? "vstack" : "hstack"}${lazy ? " ow-lazy" : ""}`} style={style}>
      <ChildLayout axis={axis}>
        <Kids list={block.children as Block[]} />
      </ChildLayout>
    </Frame>
  );
}

const A9: Record<string, [string, string]> = {
  topStart: ["start", "start"], top: ["center", "start"], topEnd: ["end", "start"], start: ["start", "center"], center: ["center", "center"],
  end: ["end", "center"], bottomStart: ["start", "end"], bottom: ["center", "end"], bottomEnd: ["end", "end"],
};
const nine = (v: Json | undefined) => A9[String(v ?? "center")] ?? A9.center!;

function ZStack({ block }: BlockProps) {
  const x = useEval();
  const [jx, ay] = nine(x.val(block.align));
  return (
    <Frame block={block} className="ow-zstack" style={{ display: "grid", justifyItems: jx, alignItems: ay }}>
      <ChildLayout axis="none">
        <Kids list={block.children as Block[]} />
      </ChildLayout>
    </Frame>
  );
}

function Overlay({ block }: BlockProps) {
  const x = useEval();
  const [jx, ay] = nine(x.val(block.align));
  const [first, ...rest] = x.expand(block.children as Block[]);
  return (
    <Frame block={block} className="ow-overlay" style={{ position: "relative", display: "flex" }}>
      <ChildLayout axis="none">
        {first ? <BlockView entry={first} /> : null}
        {rest.length ? (
          <div className="ow-overlay-layer" style={{ justifyItems: jx, alignItems: ay }}>
            {rest.map((e) => (
              <BlockView key={e.key} entry={e} />
            ))}
          </div>
        ) : null}
      </ChildLayout>
    </Frame>
  );
}

/** Children placed by `frame`; `box` is its laid-out size, measured before paint (README § 5.3). */
function Absolute({ block }: BlockProps) {
  const ref = useRef<HTMLElement | null>(null);
  const [box, setBox] = useState<{ width: number; height: number } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const r = { width: el.clientWidth, height: el.clientHeight };
      setBox((b) => (b && Math.abs(b.width - r.width) < 0.01 && Math.abs(b.height - r.height) < 0.01 ? b : r));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const outer = useContext(ScopeContext);
  const scope = useMemo(() => ({ ...outer, box: box ?? { width: 0, height: 0 } }), [outer, box]);
  return (
    <Frame block={block} className="ow-absolute" style={{ position: "relative" }} elRef={ref}>
      {box ? (
        <ScopeProvider scope={scope}>
          <ChildLayout axis="abs" abs={ref}>
            <Kids list={block.children as Block[]} />
          </ChildLayout>
        </ScopeProvider>
      ) : null}
    </Frame>
  );
}

function Grid({ block }: BlockProps) {
  const x = useEval();
  const cols = x.val(block.columns);
  const spacing = gap(x.val(block.spacing));
  const rowSpacing = block.rowSpacing === undefined ? spacing : gap(x.val(block.rowSpacing));
  const min = typeof x.val(block.minColumnWidth) === "number" ? (x.val(block.minColumnWidth) as number) : 120;
  const template = cols === "adaptive" ? `repeat(auto-fill, minmax(${min}px, 1fr))` : `repeat(${Math.max(1, Math.min(24, typeof cols === "number" ? Math.floor(cols) : 2))}, minmax(0, 1fr))`;
  return (
    <Frame block={block} className={`ow-grid${block.lazy ? " ow-lazy" : ""}`} style={{ display: "grid", gridTemplateColumns: template, columnGap: spacing, rowGap: rowSpacing }}>
      <ChildLayout axis="grid">
        <Kids list={block.children as Block[]} />
      </ChildLayout>
    </Frame>
  );
}

function Scroll({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const { rtl } = useApp();
  const axis = String(x.val(block.axis) ?? "vertical") as "vertical" | "horizontal" | "both";
  const horizontal = axis === "horizontal";
  const ref = useRef<HTMLElement | null>(null);
  const spacing = gap(x.val(block.spacing), 0);
  const indicators = block.indicators === undefined || truthyJson(x.val(block.indicators));
  const start = block.start as { id?: string; x?: Json; y?: Json } | undefined;
  const startKey = start ? JSON.stringify([x.val(start.id), x.val(start.x), x.val(start.y)]) : "";
  // `start` places the first view, once
  const placed = useRef(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || !start || placed.current) return;
    placed.current = true;
    const id = x.val(start.id);
    if (typeof id === "string") el.querySelector(`[data-block-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "start", inline: "start" });
    else {
      const sx = x.val(start.x);
      const sy = x.val(start.y);
      el.scrollTo({ left: typeof sx === "number" ? sx * (rtl ? -1 : 1) : 0, top: typeof sy === "number" ? sy : 0 });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [startKey]);
  // pull to refresh (touch) and "near the end"
  const [pull, setPull] = useState(0);
  const [refreshing, setRefreshing] = useState(false);
  const touch = useRef<{ y: number; active: boolean } | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!block.onEnd || !endRef.current || !ref.current) return;
    const io = new IntersectionObserver((en) => en.some((e) => e.isIntersecting) && void run(block.onEnd), { root: ref.current, rootMargin: "0px 0px 240px 0px" });
    io.observe(endRef.current);
    return () => io.disconnect();
  }, [block.onEnd, run]);
  const pulling = block.onRefresh
    ? {
        onTouchStart: (e: React.TouchEvent) => {
          const el = ref.current;
          touch.current = el && el.scrollTop <= 0 ? { y: e.touches[0]!.clientY, active: true } : null;
        },
        onTouchMove: (e: React.TouchEvent) => {
          const t = touch.current;
          if (!t?.active) return;
          const d = e.touches[0]!.clientY - t.y;
          setPull(d > 0 ? Math.min(90, d * 0.5) : 0);
        },
        onTouchEnd: async () => {
          const t = touch.current;
          touch.current = null;
          if (!t?.active) return;
          if (pull >= 56) {
            setRefreshing(true);
            setPull(48);
            await run(block.onRefresh);
            setRefreshing(false);
          }
          setPull(0);
        },
      }
    : {};
  const style: CSSProperties = {
    display: "flex",
    flexDirection: horizontal ? "row" : "column",
    gap: spacing,
    alignItems: horizontal ? undefined : "stretch",
    overflowX: axis === "vertical" ? "hidden" : "auto",
    overflowY: horizontal ? "hidden" : "auto",
    minHeight: 0,
    minWidth: 0,
    scrollSnapType: block.paged ? (horizontal ? "x mandatory" : "y mandatory") : undefined,
    scrollbarWidth: indicators ? undefined : "none",
    overscrollBehavior: "contain",
  };
  return (
    <Frame block={block} className={`ow-scroll${block.paged ? " is-paged" : ""}${block.lazy ? " ow-lazy" : ""}`} style={style} elRef={ref} attrs={{ ...pulling, tabIndex: 0 }}>
      {block.onRefresh ? (
        <div className="ow-pull" style={{ height: pull, marginBottom: -0 }} aria-hidden={!refreshing}>
          {pull > 8 ? <span className={refreshing ? "ow-spinner" : "ow-pull-dot"} style={{ opacity: Math.min(1, pull / 56) }} /> : null}
        </div>
      ) : null}
      <ChildLayout axis={horizontal ? "row" : "col"} scroll={axis === "vertical" ? "y" : axis === "horizontal" ? "x" : "both"}>
        <Kids list={block.children as Block[]} />
      </ChildLayout>
      {block.onEnd ? <div ref={endRef} className="ow-end" aria-hidden /> : null}
    </Frame>
  );
}

function Spacer({ block }: BlockProps) {
  const x = useEval();
  const min = space(x.val(block.min)) ?? 0;
  return <Frame block={block} className="ow-spacer" style={{ flex: "1 1 0", minWidth: min, minHeight: min }} attrs={{ "aria-hidden": true }} />;
}

function Divider({ block }: BlockProps) {
  const x = useEval();
  const layout = useContext(LayoutContext);
  const vertical = layout.axis === "row";
  const c = color(x.val(block.color)) ?? "var(--line)";
  const inset = block.inset === true || truthyJson(x.val(block.inset)) ? 16 : 0;
  const style: CSSProperties = vertical
    ? { width: 1, alignSelf: "stretch", background: c, flexShrink: 0 }
    : layout.axis === "abs"
      ? { background: c }
      : { height: 1, background: c, flexShrink: 0, marginInlineStart: inset, alignSelf: "stretch" };
  return <Frame block={block} className="ow-divider" role="separator" style={style} />;
}

register({
  vstack: (p) => <Stack {...p} axis="col" />,
  hstack: (p) => <Stack {...p} axis="row" />,
  zstack: ZStack,
  overlay: Overlay,
  absolute: Absolute,
  grid: Grid,
  scroll: Scroll,
  spacer: Spacer,
  divider: Divider,
});
