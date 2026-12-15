import { useRef } from "react";
import { Trans, useTranslation } from "react-i18next";
import { setVoice } from "../../ipc/settings";
import type { Direction, Snapshot, Voice } from "../../ipc/types";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { PreviewErrorNote } from "./PreviewErrorNote";
import { useFavoriteVoices } from "./useFavoriteVoices";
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
  const starred = useFavoriteVoices(settings.favoriteVoices, (e) => run(Promise.reject(e)));
  const favorites = {
    ...starred,
    toggle: (name: string) => {
      // What an earlier star was refused for no longer holds.
      clear();
      return starred.toggle(name);
    },
  };

  // Latest choice of each direction.
  const choices = useRef({ outbound: 0, inbound: 0 });

  const choose = (direction: Direction, saved: Voice, voice: Voice) => {
    choices.current[direction] += 1;
    const mine = choices.current[direction];
    return run(
      setVoice(direction, voice).catch((e: unknown) => {
        // Not chosen after all: its button is not on screen. A later choice
        // has its own.
        if (choices.current[direction] === mine) {
          preview.stopOthers(direction, saved.kind === "prebuilt" ? saved.name : null);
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
      <VoiceDirectionGroup
        direction="outbound"
        voice={settings.voiceOutbound}
        language={languages?.theirs ?? null}
        hasKey={hasKey}
        list={list}
        preview={preview}
        favorites={favorites}
        onChange={(voice) => choose("outbound", settings.voiceOutbound, voice)}
      />
      <VoiceDirectionGroup
        direction="inbound"
        voice={settings.voiceInbound}
        language={languages?.mine ?? null}
        hasKey={hasKey}
        list={list}
        preview={preview}
        favorites={favorites}
        onChange={(voice) => choose("inbound", settings.voiceInbound, voice)}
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
