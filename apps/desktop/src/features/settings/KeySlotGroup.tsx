import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { ApiKeys, KeySlot } from "../../ipc/types";
import { PaidKeyHowTo } from "./PaidKeyHowTo";
import { Row } from "./Row";

interface KeySlotGroupProps {
  slot: KeySlot;
  keys: ApiKeys;
  /** The key in use cannot change now: its Replace and Delete are off. */
  busy: boolean;
  /** Opens the assistant for this slot (add or replace). */
  onEdit: () => void;
  onDelete: () => void;
  /** Opens Google's key page (the paid guide links to it). */
  onOpenKeyPage: () => void;
}

/**
 * One key slot (free or paid): whether a key is stored, never the key, with
 * Add, or Replace and Delete (asked twice).
 */
export function KeySlotGroup({
  slot,
  keys,
  busy,
  onEdit,
  onDelete,
  onOpenKeyPage,
}: KeySlotGroupProps) {
  const { t } = useTranslation();
  const [confirmDelete, setConfirmDelete] = useState(false);
  const stored = keys[slot];
  const other = keys[slot === "free" ? "paid" : "free"];
  const deleteHint = !other
    ? "apiKey.deleteHint"
    : keys.active === slot
      ? "apiKey.deleteHintFallback"
      : "apiKey.deleteHintUnused";
  const titleId = `key-${slot}-title`;
  const locked = busy && keys.active === slot;

  return (
    <>
      <h2 id={titleId}>{t(`apiKey.groups.${slot}`)}</h2>
      <div className="group" role="group" aria-labelledby={titleId}>
        <Row
          icon={
            <span className="ico">
              <Icon name={stored ? "shield" : "key"} />
            </span>
          }
          title={t(stored ? "apiKey.stored" : "apiKey.missing")}
          hint={t(stored ? "apiKey.storedHint" : "apiKey.missingHint")}
        />
        {stored ? (
          <>
            <Row
              title={t("apiKey.replace")}
              hint={t(locked ? "apiKey.inUseBusy" : "apiKey.replaceHint")}
            >
              <button type="button" className="btn sec" disabled={locked} onClick={onEdit}>
                {t("apiKey.replaceAction")}
              </button>
            </Row>
            <Row title={t("apiKey.delete")} hint={t(locked ? "apiKey.inUseBusy" : deleteHint)}>
              <button
                type="button"
                className="btn danger"
                disabled={locked}
                onClick={() => {
                  if (!confirmDelete) {
                    setConfirmDelete(true);
                    return;
                  }
                  setConfirmDelete(false);
                  onDelete();
                }}
                onBlur={() => setConfirmDelete(false)}
              >
                <Icon name="trash" />
                {t(confirmDelete ? "apiKey.deleteConfirm" : "apiKey.deleteAction")}
              </button>
            </Row>
          </>
        ) : (
          <Row title={t("apiKey.add")} hint={t("apiKey.addHint")}>
            <button type="button" className="btn sec" onClick={onEdit}>
              {t("apiKey.addAction")}
            </button>
          </Row>
        )}
      </div>
      {slot === "paid" && (
        <p className="pied">
          <PaidKeyHowTo onOpenKeyPage={onOpenKeyPage} />
        </p>
      )}
    </>
  );
}
