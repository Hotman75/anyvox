import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import type { ApiKeys, KeySlot } from "../../ipc/types";
import { Row } from "./Row";

interface ActiveKeyRowProps {
  keys: ApiKeys;
  /** Translation or "Try my voice" running: the key cannot change now. */
  busy: boolean;
  onSelect: (slot: KeySlot) => void;
}

/**
 * "Key in use": free or paid. A slot with no key cannot be chosen; the
 * choice applies from the next connection.
 */
export function ActiveKeyRow({ keys, busy, onSelect }: ActiveKeyRowProps) {
  const { t } = useTranslation();
  return (
    <div className="group first">
      <Row
        id="key-in-use"
        title={t("apiKey.inUse")}
        hint={t(busy ? "apiKey.inUseBusy" : "apiKey.inUseHint")}
        hintId="key-in-use-hint"
      >
        <Segmented<KeySlot>
          role="radiogroup"
          labelledBy="key-in-use"
          describedBy="key-in-use-hint"
          className="deux"
          value={keys.active}
          disabled={busy}
          onChange={onSelect}
          options={[
            { value: "free", label: t("apiKey.slots.free"), disabled: !keys.free },
            { value: "paid", label: t("apiKey.slots.paid"), disabled: !keys.paid },
          ]}
        />
      </Row>
    </div>
  );
}
