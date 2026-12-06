// Activity: who did what to an item, or in a folder and everything below it (the newest first).
import { useEffect, useState } from "react";
import { when } from "./format";
import { History } from "./icons";
import { activityOf, type Activity } from "./sharing";
import { useStoreVersion } from "./store";
import { t } from "./i18n";

/** One line of activity, in words. */
export function sentence(a: Activity): string {
  const who = a.who.name || t("files.activity.someone", "Someone");
  const item = a.item;
  switch (a.what) {
    case "upload":
      return t("files.activity.upload", "{who} added {item}", { who, item });
    case "request":
      return t("files.activity.request", "{who} sent {item} through a file request", { who, item });
    case "folder":
      return t("files.activity.folder", "{who} made the folder {item}", { who, item });
    case "rename":
      return t("files.activity.rename", "{who} renamed {before} to {item}", { who, item, before: a.detail ?? "" });
    case "move":
      return t("files.activity.move", "{who} moved {item}", { who, item });
    case "trash":
      return t("files.activity.trash", "{who} moved {item} to the trash", { who, item });
    case "restore":
      return t("files.activity.restore", "{who} restored {item}", { who, item });
    case "version":
      return t("files.activity.version", "{who} restored an earlier version of {item}", { who, item });
    case "snapshot":
      return t("files.activity.snapshot", "{who} brought back {item} as it was on {day}", { who, item, day: a.detail ?? "" });
    case "share":
      return t("files.activity.share", "{who} shared {item} with {whom}", { who, item, whom: a.detail ?? "" });
    case "unshare":
      return t("files.activity.unshare", "{who} stopped sharing {item} with {whom}", { who, item, whom: a.detail ?? "" });
    case "link":
      return a.detail === "request" ? t("files.activity.link_request", "{who} made a file request for {item}", { who, item }) : t("files.activity.link", "{who} made a link to {item}", { who, item });
    case "unlink":
      return t("files.activity.unlink", "{who} removed a link to {item}", { who, item });
    default:
      return t("files.activity.other", "{who} changed {item}", { who, item });
  }
}

export function ActivityList({ id, sharedKey, limit = 50 }: { id: number; sharedKey?: string; limit?: number }) {
  const v = useStoreVersion();
  const [items, setItems] = useState<Activity[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    activityOf(id, sharedKey).then(
      (r) => live && (setItems(r.items), setErr(null)),
      (e) => live && setErr((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [id, sharedKey, v]);
  if (err) return <p className="muted small">{err}</p>;
  if (!items) return <div className="activity-skel" />;
  if (!items.length) return <p className="muted small">{t("files.activity.none", "Nothing has happened here yet.")}</p>;
  return (
    <ol className="activity">
      {items.slice(0, limit).map((a) => (
        <li key={a.id}>
          <span className="activity-dot" aria-hidden>
            <History size={14} />
          </span>
          <span className="activity-text">
            <bdi>{sentence(a)}</bdi>
            <time dateTime={new Date(a.at).toISOString()}>{when(a.at)}</time>
          </span>
        </li>
      ))}
    </ol>
  );
}
