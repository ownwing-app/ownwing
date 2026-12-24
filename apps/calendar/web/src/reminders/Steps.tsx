// An amount you can count, as a row of plain bars, the done ones filled (docs/brand/system/draw.mjs `steps()`).

export function Steps({ done, total, label }: { done: number; total: number; label: string }) {
  // too many to count at a glance: a plain meter
  if (total > 14)
    return (
      <span className="meter rem-meter" role="img" aria-label={label}>
        <span style={{ width: `${(done / total) * 100}%` }} />
      </span>
    );
  return (
    <span className="steps" role="img" aria-label={label}>
      {Array.from({ length: total }, (_, i) => (
        <span key={i} className={i < done ? "in" : undefined} />
      ))}
    </span>
  );
}
