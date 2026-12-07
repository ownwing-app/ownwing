// Skeletons: while something loads, its shape is already on the page in soft grey blocks with a
// light sweeping across them, so nothing jumps when the real content lands.
import { t } from "./i18n";

const rand = (i: number) => {
  // a fixed pseudo-random sequence, so the placeholder rows look natural and never reshuffle
  const x = Math.sin(i * 12.9898) * 43758.5453;
  return x - Math.floor(x);
};

/** A photo grid's first screen: two datelines over justified rows. */
export function GridSkeleton() {
  const rows = [0, 1, 2, 3, 4];
  return (
    <div className="skel-grid" aria-busy="true" aria-label={t("photos.skeleton.photos", "Loading photos")}>
      {rows.map((r) => (
        <div key={r} className="skel-block">
          {r % 2 === 0 && <span className="skeleton skel-line" style={{ width: `${18 + rand(r) * 14}%` }} />}
          <div className="skel-row">
            {Array.from({ length: 4 + Math.floor(rand(r + 9) * 3) }, (_, i) => (
              <span key={i} className="skeleton skel-tile" style={{ flexGrow: 0.6 + rand(r * 7 + i) * 1.1 }} />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

/** Cards (folders, albums, memories) with a photo, a title and a line. */
export function CardsSkeleton({ count = 6, className = "folders" }: { count?: number; className?: string }) {
  return (
    <div className={`cards ${className}`} aria-busy="true" aria-label={t("photos.common.loading", "Loading…")}>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="panel card skel-card">
          <span className="skeleton card-photo" />
          <span className="card-text">
            <span className="skeleton skel-line" style={{ width: `${55 + rand(i) * 30}%` }} />
            <span className="skeleton skel-line thin" style={{ width: `${35 + rand(i + 5) * 20}%` }} />
          </span>
        </div>
      ))}
    </div>
  );
}

/** People: round faces on cards. */
export function PeopleSkeleton({ count = 14 }: { count?: number }) {
  return (
    <div className="people" aria-busy="true" aria-label={t("photos.skeleton.people", "Loading people")}>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="person skel-person">
          <span className="skeleton person-face" />
          <span className="skeleton skel-line" style={{ width: `${50 + rand(i) * 25}%` }} />
          <span className="skeleton skel-line thin" style={{ width: "28%" }} />
        </div>
      ))}
    </div>
  );
}

/** A white card's worth of lines (the Desk's panels). */
export function PanelSkeleton({ lines = 3 }: { lines?: number }) {
  return (
    <div className="desk-card skel-panel" aria-busy="true">
      <span className="skeleton skel-line" style={{ width: "38%", height: 16 }} />
      {Array.from({ length: lines }, (_, i) => (
        <span key={i} className="skeleton skel-line thin" style={{ width: `${70 + rand(i) * 25}%` }} />
      ))}
    </div>
  );
}
