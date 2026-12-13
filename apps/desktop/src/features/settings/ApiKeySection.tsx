import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { clearApiKey, openApiKeyPage, selectApiKey } from "../../ipc/apiKey";
import type { ApiKeys, KeySlot } from "../../ipc/types";
import { ActiveKeyRow } from "./ActiveKeyRow";
import { ApiKeyAssistant } from "./ApiKeyAssistant";
import { KeySlotGroup } from "./KeySlotGroup";
import { KeyTiersNote } from "./KeyTiersNote";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

const SLOTS: KeySlot[] = ["free", "paid"];

interface ApiKeySectionProps {
  /** Which keys are stored (never the keys) and which one is used. */
  keys: ApiKeys;
  /**
   * Translation (not blocked) or "Try my voice" running: the key in use
   * cannot change, nor be replaced or deleted.
   */
  busy: boolean;
}

/**
 * Gemini keys, free and paid: only their presence is known here. A key is
 * typed, sent to Rust and forgotten; it is never read back.
 */
export function ApiKeySection({ keys, busy }: ApiKeySectionProps) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();
  // The slot whose key is being added or replaced.
  const [editing, setEditing] = useState<KeySlot | null>(null);
  // Set once a key is sent: the assistant stays (with "Key accepted") even
  // after the key shows as present, until "Done" or "Cancel".
  const [sent, setSent] = useState(false);
  const none = !keys.free && !keys.paid;
  const assistant = none || editing !== null || sent;
  const close = () => {
    setEditing(null);
    setSent(false);
  };

  return (
    <section aria-labelledby="key-title">
      <h1 id="key-title">{t("settings.nav.key")}</h1>
      {assistant ? (
        <>
          {editing && <h2>{t(`apiKey.groups.${editing}`)}</h2>}
          <ApiKeyAssistant
            key={editing ?? "first"}
            hadKey={editing ? keys[editing] : false}
            slot={editing ?? "free"}
            chooseSlot={editing === null}
            onStart={() => setSent(true)}
            onFail={() => setSent(false)}
            onDone={close}
            onCancel={editing ? close : undefined}
          />
        </>
      ) : (
        <>
          <ActiveKeyRow keys={keys} busy={busy} onSelect={(slot) => run(selectApiKey(slot))} />
          {SLOTS.map((slot) => (
            <KeySlotGroup
              key={slot}
              slot={slot}
              keys={keys}
              busy={busy}
              onEdit={() => setEditing(slot)}
              onDelete={() => run(clearApiKey(slot))}
              onOpenKeyPage={() => run(openApiKeyPage())}
            />
          ))}
        </>
      )}
      <SectionError code={error} onDismiss={clear} />
      <KeyTiersNote />
      <Note>
        <p>{t("apiKey.privacy")}</p>
      </Note>
    </section>
  );
}
