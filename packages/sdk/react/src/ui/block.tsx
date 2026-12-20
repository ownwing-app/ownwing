// The dispatcher: a block's `type` to the component that draws it (packages/contracts/ui/README.md § 4),
// the children of a parent (repeat, if, switch expanded), and the placeholder for what this
// renderer doesn't know (§ 13). A block that throws draws nothing: never an error screen.
import { Component, lazy, Suspense, useContext, useMemo, type ComponentType, type ReactNode } from "react";
import type { Block } from "@ownwing/sdk/ui";
import { KNOWN_BLOCKS, type Entry } from "../runtime/expand.ts";
import { LayoutContext, ScopeProvider, useEval, type Axis, type Layout } from "./context.tsx";
import { t } from "../i18n/index.ts";
import { warn } from "../runtime/values.ts";

export type BlockProps = { block: Block };
const registry: Record<string, ComponentType<BlockProps>> = {};
/** Blocks register themselves (layout.tsx, content.tsx, lists.tsx, forms.tsx, overlays.tsx). */
export function register(types: Record<string, ComponentType<BlockProps>>) {
  Object.assign(registry, types);
}
export const registered = (type: string) => !!registry[type];
// the heavy ones load when first drawn
export const Chart = lazy(() => import("./chart.tsx"));
export const MapBlock = lazy(() => import("./map.tsx"));
export const Scanner = lazy(() => import("./scanner.tsx"));

class Guard extends Component<{ children: ReactNode; what: string }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch(e: Error) {
    warn(`${this.props.what} threw: ${e.message}`);
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

export function BlockView({ entry }: { entry: Entry }) {
  return (
    <ScopeProvider scope={entry.scope}>
      <Guard what={`a ${entry.block.type} block`}>
        <Dispatch block={entry.block} />
      </Guard>
    </ScopeProvider>
  );
}

function Dispatch({ block }: BlockProps) {
  const Comp = registry[block.type];
  if (Comp && KNOWN_BLOCKS.has(block.type)) return <Comp block={block} />;
  if (block.fallback && typeof block.fallback === "object") return <Kids list={[block.fallback as Block]} />;
  return <Unknown />;
}

/** `type` not known to this renderer, and no `fallback` (README § 13). */
export function Unknown() {
  return (
    <div className="ow-unknown" role="note">
      <span>{t("ui.unknown.block", "This needs a newer version of the app")}</span>
      <button type="button" className="ow-link" onClick={() => location.reload()}>
        {t("ui.unknown.update", "Update")}
      </button>
    </div>
  );
}

export function Kids({ list }: { list: Block[] | undefined }) {
  const x = useEval();
  const entries = x.expand(list);
  return (
    <>
      {entries.map((e) => (
        <BlockView key={e.key} entry={e} />
      ))}
    </>
  );
}

/** The children's layout: how `fill`, `grow`, `frame` and `span` read, and where gestures measure. */
export function ChildLayout({ axis, scroll, abs, children }: { axis: Axis; scroll?: "x" | "y" | "both"; abs?: Layout["abs"]; children: ReactNode }) {
  const outer = useContext(LayoutContext);
  const value = useMemo<Layout>(
    () => ({
      axis,
      scrolls: scroll ? { x: outer.scrolls.x || scroll === "x" || scroll === "both", y: outer.scrolls.y || scroll === "y" || scroll === "both" } : outer.scrolls,
      abs: abs ?? outer.abs,
    }),
    [axis, scroll, abs, outer],
  );
  return <LayoutContext.Provider value={value}>{children}</LayoutContext.Provider>;
}

/** One block in a single-block slot (a row's content, a sheet's body): its repeats expand too. */
export function Slot({ block, axis = "col" }: { block: Block | undefined; axis?: Axis }) {
  if (!block) return null;
  return (
    <ChildLayout axis={axis}>
      <Kids list={[block]} />
    </ChildLayout>
  );
}

export { Suspense };

register({
  chart: (p) => (
    <Suspense fallback={<div className="ow-chart-ph" style={{ height: typeof p.block.height === "number" ? p.block.height : 220 }} />}>
      <Chart {...p} />
    </Suspense>
  ),
  map: (p) => (
    <Suspense fallback={<div className="ow-chart-ph" style={{ height: 240 }} />}>
      <MapBlock {...p} />
    </Suspense>
  ),
  scanner: (p) => (
    <Suspense fallback={<div className="ow-chart-ph" style={{ height: typeof p.block.height === "number" ? p.block.height : 280 }} />}>
      <Scanner {...p} />
    </Suspense>
  ),
});
