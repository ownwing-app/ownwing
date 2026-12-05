// The Vault (P3): a folder at the top of My Drive that opens only after a fresh OwnWing ID check,
// for ten minutes in this browser. It is a lock, not encryption, and the page says so. Its files
// never show in Recent, Starred or search.
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { api, openVault, type VaultState } from "../api";
import { Lock } from "../icons";
import { PageHead } from "../shell";
import { useStoreVersion } from "../store";
import { setTitle } from "../ui";
import { t } from "../i18n";
import { FolderPage, ListSkeleton } from "./FolderPage";

export function VaultPage() {
  const [s, setS] = useState<VaultState | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [again, setAgain] = useState(0);
  const v = useStoreVersion();
  useEffect(() => {
    let live = true;
    api.get<VaultState>("/api/vault").then(
      (r) => live && (setS(r), setErr(null)),
      (e) => live && setErr((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [again, v]);
  // it closes by itself: ask again when the time is up
  useEffect(() => {
    if (!s?.open || !s.until) return;
    const id = setTimeout(() => setAgain((n) => n + 1), Math.max(1000, s.until - Date.now() + 500));
    return () => clearTimeout(id);
  }, [s]);
  useEffect(() => setTitle(t("files.title.page", "{page} · Files", { page: t("files.vault", "Vault") })), []);
  if (err && !s)
    return (
      <div className="page">
        <PageHead title={t("files.vault", "Vault")} sub={err} />
      </div>
    );
  if (!s)
    return (
      <div className="page">
        <PageHead title={t("files.vault", "Vault")} sub=" " />
        <ListSkeleton />
      </div>
    );
  const make = () => api.post<VaultState>("/api/vault").then(setS, (e) => toast.error((e as Error).message));
  const lock = () => api.post<VaultState>("/api/vault/lock").then(setS, (e) => toast.error((e as Error).message));
  if (!s.node)
    return (
      <div className="page">
        <PageHead title={t("files.vault", "Vault")} sub={t("files.vault.sub", "A folder that opens only after you confirm it's you with OwnWing ID.")} />
        <VaultCard
          title={t("files.vault.make.title", "Keep private files behind a fresh check")}
          text={t("files.vault.make.text", "The Vault stays locked until you confirm it's you (with a passkey or your passcode), then stays open for {minutes, number} minutes in this browser. Its files never show in Recent, Starred or search.", { minutes: s.openMinutes })}
          action={t("files.vault.make", "Make my Vault")}
          onAction={make}
        />
      </div>
    );
  if (!s.open)
    return (
      <div className="page">
        <PageHead title={t("files.vault", "Vault")} sub={t("files.vault.sub", "A folder that opens only after you confirm it's you with OwnWing ID.")} />
        <VaultCard
          title={t("files.vault.locked", "The Vault is locked")}
          text={t("files.vault.locked.text", "Confirm it's you with OwnWing ID to open it for {minutes, number} minutes.", { minutes: s.openMinutes })}
          action={t("files.vault.open", "Open with OwnWing ID")}
          onAction={() => openVault()}
        />
      </div>
    );
  const until = s.until ? new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(s.until) : "";
  return (
    <>
      <div className="vault-bar" role="status">
        <Lock size={16} />
        <span>{t("files.vault.open_until", "Open until {time}. It locks by itself.", { time: until })}</span>
        <button className="btn pill small" onClick={() => void lock()}>
          {t("files.vault.lock", "Lock now")}
        </button>
      </div>
      <FolderPage id={s.node.id} />
    </>
  );
}

function VaultCard({ title, text, action, onAction }: { title: string; text: string; action: string; onAction: () => void }) {
  return (
    <div className="vault-card panel">
      <span className="vault-art" aria-hidden>
        <Lock size={30} weight="fill" />
      </span>
      <strong>{title}</strong>
      <p>{text}</p>
      <button className="btn pill primary" onClick={onAction}>
        {action}
      </button>
      <p className="vault-note">{t("files.vault.not_encryption", "A lock, not encryption: the files are stored as plain files on your server, like the rest of your drive.")}</p>
    </div>
  );
}
