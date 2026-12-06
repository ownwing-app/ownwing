// Runs the justified layout off the main thread; boxes come back as a transferred buffer.
import { layout, type LayoutInput } from "./layout";

self.onmessage = (e: MessageEvent<LayoutInput & { seq: number }>) => {
  const { seq, ...inp } = e.data;
  const out = layout(inp);
  (self as unknown as Worker).postMessage({ seq, ...out }, [out.boxes.buffer]);
};
