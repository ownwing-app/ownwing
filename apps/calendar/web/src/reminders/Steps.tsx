// An amount you can count, as joined puzzle pieces, the done ones filled (docs/brand/system/draw.mjs `steps()`).

/** One piece: a tab on the end side but for the last, a socket on the start side but for the first. */
function piece(w: number, h: number, tab: boolean, socket: boolean) {
  const r = Math.min(6, h * 0.18);
  const n = r * 0.6;
  const y = h / 2;
  return (
    `M0 0H${w}` +
    (tab ? `V${y - n}A${r} ${r} 0 1 1 ${w} ${y + n}` : "") +
    `V${h}H0` +
    (socket ? `V${y + n}A${r} ${r} 0 1 0 0 ${y - n}` : "") +
    "Z"
  );
}

export function Steps({ done, total, label }: { done: number; total: number; label: string }) {
  const width = 300;
  const h = 34;
  // too many to count at a glance: a plain meter
  if (total > 14)
    return (
      <span className="meter rem-meter" role="img" aria-label={label}>
        <span style={{ width: `${(done / total) * 100}%` }} />
      </span>
    );
  const w = +((width - 6) / total).toFixed(2);
  return (
    <svg className="steps" viewBox={`-3 -3 ${width} ${h + 6}`} width={width} height={h + 6} role="img" aria-label={label}>
      {Array.from({ length: total }, (_, i) => (
        <path key={i} className={i < done ? "in" : undefined} transform={`translate(${(i * w).toFixed(2)} 0)`} d={piece(w, h, i < total - 1, i > 0)} />
      ))}
    </svg>
  );
}
