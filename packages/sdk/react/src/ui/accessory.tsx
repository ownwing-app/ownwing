// The accessory (packages/contracts/ui/README.md § 2.1, revision 3): a small screen document drawn on every screen of the
// extension, one instance alive while any of its screens is. From 768 px it sits in the shell's top bar between the
// search and the avatar (at most 360 × 32 px), below that as a bar over the tab bar (at most 52 px). It is hidden when
// it draws nothing or failed; its sources refresh on their own `interval` and `on` events and after every successful
// `http` other than GET on the extension's screens.
import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import type { ScreenDocument } from "@ownwing/sdk/ui";
import type { Host } from "../runtime/actions.ts";
import { runActions } from "../runtime/actions.ts";
import { NetworkError } from "../runtime/client.ts";
import { judge } from "../runtime/document.ts";
import { ScreenController } from "../runtime/controller.ts";
import type { CachedScreen } from "../runtime/cache.ts";
import { BlockView } from "./block.tsx";
import { ScopeProvider, ScreenContext, useApp, useEval, useScreen, useSnapshot } from "./context.tsx";

/** The accessory's document keeps only what the contract allows it: a title, toolbar, search, persist, shortcuts or accent is ignored. */
export function accessoryDocument(doc: ScreenDocument): ScreenDocument {
  const { version, state, data, events, onAppear, cache, body } = doc;
  return { $schema: doc.$schema, version, state, data, events, onAppear, cache, body } as ScreenDocument;
}

type Loaded = { doc: ScreenDocument; cached: CachedScreen | null } | null;

export function Accessory({ path, host, top, bottom, wide, retry }: { path: string; host: Host; top: HTMLElement | null; bottom: HTMLElement | null; wide: boolean; retry: number }) {
  const app = useApp();
  const [loaded, setLoaded] = useState<Loaded>(null);
  useEffect(() => {
    if (loaded) return;
    let live = true;
    void (async () => {
      try {
        const res = await app.client.request(path);
        if (!live || !res.ok) return;
        if (!judge(res.body, JSON.stringify(res.body).length).ok) return;
        const doc = accessoryDocument(res.body as unknown as ScreenDocument);
        const cached = await app.cache.get(path);
        if (live) setLoaded({ doc, cached });
      } catch (e) {
        if (!live || !(e instanceof NetworkError)) return;
        const cached = await app.cache.get(path);
        if (live && cached) setLoaded({ doc: accessoryDocument(cached.doc), cached });
      }
    })();
    return () => {
      live = false;
    };
    // a failed one is tried again with the next screen (`retry` changes)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.client, app.cache, path, retry, loaded === null]);
  const target = wide ? top : bottom;
  if (!loaded || !target) return null;
  return createPortal(<AccessoryScreen key={path} path={path} loaded={loaded} host={host} />, target);
}

function AccessoryScreen({ path, loaded, host }: { path: string; loaded: NonNullable<Loaded>; host: Host }) {
  const app = useApp();
  const [ctrl] = useState(() => new ScreenController({ doc: loaded.doc, path, client: app.client, cache: app.cache, env: app.env, connectivity: app.connectivity, cached: loaded.cached }));
  const snap = useSnapshot(ctrl);
  // `back` does nothing; `navigate` pushes in the stack of the screen on top (the host is that screen's); `set` is its own
  const own = useMemo<Host>(() => ({ ...host, back: () => {} }), [host]);
  useEffect(() => {
    ctrl.start();
    let live = true;
    void ctrl.ready.then(() => {
      if (live && loaded.doc.onAppear) void runActions(loaded.doc.onAppear, { ctrl, client: app.client, host: own, env: app.env, connectivity: app.connectivity, extra: {}, block: "accessory" });
    });
    const off = app.onWrite(() => void ctrl.refresh(undefined, true));
    return () => {
      live = false;
      off();
      ctrl.stop();
    };
    // the controller is the screen
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ctrl]);
  const value = useMemo(() => ({ ctrl, host: own, snap, screenId: "accessory" }), [ctrl, own, snap]);
  return (
    <ScreenContext.Provider value={value}>
      <ScopeProvider scope={{}}>
        <Body doc={loaded.doc} />
      </ScopeProvider>
    </ScreenContext.Provider>
  );
}

function Body({ doc }: { doc: ScreenDocument }) {
  const x = useEval();
  useScreen();
  const entries = x.expand([doc.body]);
  const [el, setEl] = useState<HTMLDivElement | null>(null);
  useBottomSpace(el);
  if (entries.length === 0) return null;
  return (
    <div ref={setEl} className="ow-accessory" role="status" aria-live="off">
      {entries.map((e) => (
        <BlockView key={e.key} entry={e} />
      ))}
    </div>
  );
}

/** On the phone the bar floats over the page: the page ends above it (`--ow-accessory-space` on `.ow-main`, its height
 * and an 8 px gap on each side), so nothing ever hides behind it. */
function useBottomSpace(el: HTMLElement | null) {
  useEffect(() => {
    const main = el?.closest(".ow-accessory-slot.is-bottom")?.closest<HTMLElement>(".ow-main");
    if (!el || !main) return;
    const measure = () => {
      const h = el.getBoundingClientRect().height;
      if (h > 0) main.style.setProperty("--ow-accessory-space", `${Math.ceil(h) + 16}px`);
      else main.style.removeProperty("--ow-accessory-space");
    };
    measure();
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    ro?.observe(el);
    return () => {
      ro?.disconnect();
      main.style.removeProperty("--ow-accessory-space");
    };
  }, [el]);
}
