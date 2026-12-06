// The live activity's sounds on the web (packages/contracts/ui/README.md § 2.2): a focus sound (white, pink or brown
// noise, or a soft tick each second) and a short chime for an alert while the page is in front, all synthesized with
// Web Audio (no file). A browser starts audio only after a tap or key: until the page has had one, the sound waits for
// the next pointer or key.

export type FocusKind = "white" | "pink" | "brown" | "tick";

/** Samples of `kind` at `rate` Hz, peaking at 0.9: noise for `seconds` (looped), or one second holding one soft tick. */
export function focusSamples(kind: FocusKind, rate: number, seconds = 4, random: () => number = Math.random): Float32Array {
  if (kind === "tick") {
    const out = new Float32Array(rate);
    const n = Math.floor(rate * 0.03);
    for (let i = 0; i < n; i++) out[i] = Math.sin((2 * Math.PI * 1600 * i) / rate) * Math.exp(-i / (rate * 0.006)) * 0.9;
    return out;
  }
  const out = new Float32Array(Math.floor(rate * seconds));
  let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0, last = 0;
  for (let i = 0; i < out.length; i++) {
    const w = random() * 2 - 1;
    if (kind === "white") out[i] = w;
    else if (kind === "pink") {
      // Paul Kellet's filter
      b0 = 0.99886 * b0 + w * 0.0555179; b1 = 0.99332 * b1 + w * 0.0750759; b2 = 0.969 * b2 + w * 0.153852;
      b3 = 0.8665 * b3 + w * 0.3104856; b4 = 0.55 * b4 + w * 0.5329522; b5 = -0.7616 * b5 - w * 0.016898;
      out[i] = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
      b6 = w * 0.115926;
    } else {
      last = (last + 0.02 * w) / 1.02;
      out[i] = last;
    }
  }
  let peak = 0;
  for (const v of out) peak = Math.max(peak, Math.abs(v));
  if (peak > 0) for (let i = 0; i < out.length; i++) out[i] = (out[i]! / peak) * 0.9;
  return out;
}

type Ctx = AudioContext;

export class LiveSound {
  private ctx: Ctx | null = null;
  private node: { src: AudioBufferSourceNode; gain: GainNode; kind: FocusKind } | null = null;
  private wanted: { kind: FocusKind; volume: number } | null = null;
  private waiting = false;
  constructor(private makeContext: () => Ctx | null = () => (typeof AudioContext === "undefined" ? null : new AudioContext())) {}

  /** The focus sound to play now, or null for silence. */
  want(w: { kind: FocusKind; volume: number } | null) {
    this.wanted = w;
    this.sync();
  }

  /** A short two-note chime (an alert while the page is in front). */
  chime() {
    const ctx = this.context();
    if (!ctx) return;
    const t0 = ctx.currentTime + 0.02;
    for (const [i, f] of [880, 1318.5].entries()) {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = "sine";
      o.frequency.value = f;
      const at = t0 + i * 0.16;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(0.25, at + 0.01);
      g.gain.exponentialRampToValueAtTime(0.0001, at + 0.6);
      o.connect(g).connect(ctx.destination);
      o.start(at);
      o.stop(at + 0.65);
    }
  }

  dispose() {
    this.wanted = null;
    this.stopNode();
    this.unlisten();
    void this.ctx?.close().catch(() => {});
    this.ctx = null;
  }

  /** The context, if the page may play sound now (it had a tap or key); else null and a wait for the next one. */
  private context(): Ctx | null {
    const activated = typeof navigator !== "undefined" && (navigator as Navigator & { userActivation?: { hasBeenActive: boolean } }).userActivation?.hasBeenActive;
    if (!this.ctx && activated) this.ctx = this.makeContext();
    if (this.ctx?.state === "suspended") void this.ctx.resume().catch(() => {});
    if (!this.ctx || this.ctx.state === "closed") {
      this.listen();
      return null;
    }
    return this.ctx;
  }

  private sync() {
    const w = this.wanted;
    if (!w) return this.stopNode();
    const ctx = this.context();
    if (!ctx) return;
    if (this.node && this.node.kind === w.kind) {
      this.node.gain.gain.setTargetAtTime(gainOf(w), ctx.currentTime, 0.1);
      return;
    }
    this.stopNode();
    const data = focusSamples(w.kind, ctx.sampleRate);
    const buf = ctx.createBuffer(1, data.length, ctx.sampleRate);
    buf.getChannelData(0).set(data);
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;
    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0, ctx.currentTime);
    gain.gain.setTargetAtTime(gainOf(w), ctx.currentTime, 0.3);
    src.connect(gain).connect(ctx.destination);
    src.start();
    this.node = { src, gain, kind: w.kind };
  }

  private stopNode() {
    const n = this.node;
    if (!n || !this.ctx) return void (this.node = null);
    this.node = null;
    const t = this.ctx.currentTime;
    n.gain.gain.setTargetAtTime(0, t, 0.08);
    try {
      n.src.stop(t + 0.4);
    } catch {
      /* already stopped */
    }
  }

  // the first pointer or key after the sound was asked for starts it (the browser's autoplay rule)
  private gesture = () => {
    this.unlisten();
    if (!this.ctx) this.ctx = this.makeContext();
    if (this.ctx?.state === "suspended") void this.ctx.resume().catch(() => {});
    this.sync();
  };
  private listen() {
    if (this.waiting || typeof window === "undefined") return;
    this.waiting = true;
    window.addEventListener("pointerdown", this.gesture, true);
    window.addEventListener("keydown", this.gesture, true);
  }
  private unlisten() {
    if (!this.waiting) return;
    this.waiting = false;
    window.removeEventListener("pointerdown", this.gesture, true);
    window.removeEventListener("keydown", this.gesture, true);
  }
}

/** The gain for a volume: noise is loud at full scale, a tick is short. */
const gainOf = (w: { kind: FocusKind; volume: number }) => w.volume * (w.kind === "tick" ? 0.5 : w.kind === "white" ? 0.18 : 0.3);
