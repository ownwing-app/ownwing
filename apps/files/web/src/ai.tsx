// P4: what the AI pages, the search, the details pane and Settings share: the words for document
// types and the guard's flags, the status (polled while the pass runs), opening a file by its id.
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { ai, api, type AiStatus, type Details, type DocType, type Sensitive } from "./api";
import * as act from "./actions";
import { t } from "./i18n";

export const docTypeLabel = (d: DocType): string =>
  ({
    invoice: t("files.ai.type.invoice", "Invoices"),
    receipt: t("files.ai.type.receipt", "Receipts"),
    contract: t("files.ai.type.contract", "Contracts"),
    id: t("files.ai.type.id", "IDs"),
    payslip: t("files.ai.type.payslip", "Payslips"),
    tax: t("files.ai.type.tax", "Taxes"),
    statement: t("files.ai.type.statement", "Statements"),
    letter: t("files.ai.type.letter", "Letters"),
    manual: t("files.ai.type.manual", "Manuals"),
    screenshot: t("files.ai.type.screenshot", "Screenshots"),
    photo: t("files.ai.type.photo", "Photos"),
  })[d] ?? d;

/** One document's type, in the singular ("Invoice"). */
export const docTypeOne = (d: DocType): string =>
  ({
    invoice: t("files.ai.one.invoice", "Invoice"),
    receipt: t("files.ai.one.receipt", "Receipt"),
    contract: t("files.ai.one.contract", "Contract"),
    id: t("files.ai.one.id", "Identity document"),
    payslip: t("files.ai.one.payslip", "Payslip"),
    tax: t("files.ai.one.tax", "Tax document"),
    statement: t("files.ai.one.statement", "Statement"),
    letter: t("files.ai.one.letter", "Letter"),
    manual: t("files.ai.one.manual", "Manual"),
    screenshot: t("files.ai.one.screenshot", "Screenshot"),
    photo: t("files.ai.one.photo", "Photo"),
  })[d] ?? d;

export const sensitiveLabel = (s: Sensitive): string =>
  ({
    id: t("files.ai.sensitive.id", "An identity document"),
    iban: t("files.ai.sensitive.iban", "A bank account number"),
    card: t("files.ai.sensitive.card", "A card number"),
  })[s] ?? s;

/** The status of Search & AI; asked again every 3 seconds while the pass runs. `again` asks now. */
export function useAiStatus(): [AiStatus | null, (s?: AiStatus) => void] {
  const [s, setS] = useState<AiStatus | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    ai.status().then(
      (r) => live && setS(r),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [tick]);
  useEffect(() => {
    if (!s || !(s.running || (s.on && s.indexed < s.total))) return;
    const h = setTimeout(() => setTick((n) => n + 1), 3000);
    return () => clearTimeout(h);
  }, [s]);
  return [s, (next?: AiStatus) => (next ? setS(next) : setTick((n) => n + 1))];
}

/** Opens a file (or a folder) known only by its id: the viewer, or the folder's page. */
export function openById(id: number) {
  api.get<Details>(`/api/nodes/${id}`).then(
    (d) => act.open(d.node, [d.node]),
    (e) => toast.error((e as Error).message),
  );
}

/** The small badge on a search hit found by its meaning (not its words). */
export function MeaningBadge() {
  return (
    <span className="ai-badge" title={t("files.ai.by_meaning_title", "Found by what it's about, not by its words")}>
      {t("files.ai.by_meaning", "By meaning")}
    </span>
  );
}
