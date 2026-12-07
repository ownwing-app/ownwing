// SVG path data as the `path` block takes it (packages/contracts/ui/README.md § 4): M L H V C Q Z and, from revision 3, A,
// absolute and relative. Only the syntax is checked here (the renderers draw it); null when `d` parses.

const ARGS: Record<string, number> = { m: 2, l: 2, h: 1, v: 1, c: 6, q: 4, z: 0, a: 7 };

/** What is wrong with the path data `d`, or null when it parses (commands, argument counts, arc flags). */
export function pathProblem(d: string): string | null {
  let i = 0;
  const n = d.length;
  const ws = () => {
    while (i < n && /[\s,]/.test(d[i]!)) i++;
  };
  const number = (): boolean => {
    const m = /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?/.exec(d.slice(i));
    if (!m) return false;
    i += m[0].length;
    return true;
  };
  const flag = (): boolean => {
    if (d[i] === "0" || d[i] === "1") {
      i++;
      return true;
    }
    return false;
  };
  ws();
  if (i >= n) return "is empty";
  let first = true;
  while (i < n) {
    const c = d[i]!;
    const k = ARGS[c.toLowerCase()];
    if (k === undefined) return `has an unknown command ${JSON.stringify(c)} at ${i + 1} (M L H V C Q Z A are known)`;
    if (first && c.toLowerCase() !== "m") return "must start with M";
    first = false;
    i++;
    if (k === 0) {
      ws();
      continue;
    }
    let count = 0;
    for (;;) {
      ws();
      if (i >= n || /[A-Za-z]/.test(d[i]!)) break;
      for (let a = 0; a < k; a++) {
        ws();
        const arcFlag = c.toLowerCase() === "a" && (a === 3 || a === 4);
        if (!(arcFlag ? flag() : number())) return `has a bad ${arcFlag ? "arc flag" : "number"} at ${i + 1}`;
      }
      count++;
    }
    if (count === 0) return `${c} needs ${k} number${k > 1 ? "s" : ""} at ${i + 1}`;
  }
  return null;
}
