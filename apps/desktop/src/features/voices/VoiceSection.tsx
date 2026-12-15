import { Trans, useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { setVoice } from "../../ipc/settings";
import type { Snapshot } from "../../ipc/types";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { useVoiceList } from "./useVoiceList";
import { useVoicePreview } from "./useVoicePreview";
import { VoiceDirectionGroup } from "./VoiceDirectionGroup";
import { VoiceListNote } from "./VoiceListNote";
import "./voices.css";

interface VoiceSectionProps {
  snapshot: Snapshot;
  /** Opens the section about keys. */
  onOpenKey: () => void;
  /** Opens "try my voice". */
  onOpenTryVoice: () => void;
}

/** Voice that says the translation, for each direction. */
export function VoiceSection({ snapshot, onOpenKey, onOpenTryVoice }: VoiceSectionProps) {
  const { t } = useTranslation();
  const { settings, apiKeys, apiKeyPresent: hasKey } = snapshot;
  const { languages } = settings;
  const list = useVoiceList(hasKey, apiKeys.active);
  const preview = useVoicePreview();
  const { error, clear, run } = useReportError();

  return (
    <section aria-labelledby="voice-title">
      <h1 id="voice-title">{t("settings.nav.voice")}</h1>
      <p className="intro">{t("voices.intro")}</p>
      <SectionError code={error} onDismiss={clear} />
      {preview.error === "voice_unknown" ? (
        <Note tone="err" role="alert" onDismiss={preview.clearError}>
          <p>{t("voices.noPreview")}</p>
        </Note>
      ) : (
        <SectionError code={preview.error} onDismiss={preview.clearError} />
      )}
      <VoiceListNote hasKey={hasKey} list={list} onOpenKey={onOpenKey} />
      <VoiceDirectionGroup
        direction="outbound"
        voice={settings.voiceOutbound}
        hasKey={hasKey}
        list={list}
        preview={preview}
        onChange={(voice) => run(setVoice("outbound", voice))}
      />
      <VoiceDirectionGroup
        direction="inbound"
        voice={settings.voiceInbound}
        hasKey={hasKey}
        list={list}
        preview={preview}
        onChange={(voice) => run(setVoice("inbound", voice))}
      />
      {languages !== null && languages.mine === languages.theirs && <SameLanguageNote />}
      {hasKey && (
        <p className="pied">
          {t(apiKeys.active === "paid" ? "voices.costPaid" : "voices.costFree")}
        </p>
      )}
      <p className="pied">
        <Trans
          i18nKey="voices.tryIt"
          components={{ go: <button type="button" className="lien" onClick={onOpenTryVoice} /> }}
        />
      </p>
    </section>
  );
}
