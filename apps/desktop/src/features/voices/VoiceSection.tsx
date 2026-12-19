import { useRef } from "react";
import { Trans, useTranslation } from "react-i18next";
import { setVoice } from "../../ipc/settings";
import type { Snapshot, Voice } from "../../ipc/types";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { PreviewErrorNote } from "./PreviewErrorNote";
import { useFavoriteVoices } from "./useFavoriteVoices";
import { useVoiceList } from "./useVoiceList";
import { useVoicePreview } from "./useVoicePreview";
import { VoiceGroup } from "./VoiceGroup";
import { VoiceListNote } from "./VoiceListNote";
import "./voices.css";

interface VoiceSectionProps {
  snapshot: Snapshot;
  /** Opens the section about keys. */
  onOpenKey: () => void;
  /** Opens "try my voice". */
  onOpenTryVoice: () => void;
}

/**
 * Voice the other person hears, the user's own or one of the list. What the
 * user hears always keeps the voice of the person speaking.
 */
export function VoiceSection({ snapshot, onOpenKey, onOpenTryVoice }: VoiceSectionProps) {
  const { t } = useTranslation();
  const { settings, apiKeys, apiKeyPresent: hasKey } = snapshot;
  const { languages } = settings;
  const list = useVoiceList(hasKey, apiKeys.active);
  const preview = useVoicePreview();
  const { error, clear, run } = useReportError();
  const starred = useFavoriteVoices(settings.favoriteVoices, (e) => run(Promise.reject(e)));
  const favorites = {
    ...starred,
    toggle: (name: string) => {
      // What an earlier star was refused for no longer holds.
      clear();
      return starred.toggle(name);
    },
  };

  const saved = settings.voiceOutbound;
  const latestChoice = useRef(0);

  const choose = (voice: Voice) => {
    const mine = ++latestChoice.current;
    return run(
      setVoice(voice).catch((e: unknown) => {
        // Not chosen after all: its button is not on screen. A later choice
        // has its own.
        if (latestChoice.current === mine) {
          preview.stopOthers(saved.kind === "prebuilt" ? saved.name : null);
        }
        throw e;
      }),
    );
  };

  return (
    <section aria-labelledby="voice-title">
      <h1 id="voice-title">{t("settings.nav.voice")}</h1>
      <p className="intro">{t("voices.intro")}</p>
      <SectionError code={error} onDismiss={clear} />
      <PreviewErrorNote code={preview.error} onDismiss={preview.clearError} />
      <VoiceListNote hasKey={hasKey} list={list} onOpenKey={onOpenKey} />
      <VoiceGroup
        voice={saved}
        language={languages?.theirs ?? null}
        hasKey={hasKey}
        list={list}
        preview={preview}
        favorites={favorites}
        onChange={choose}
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
