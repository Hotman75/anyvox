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
 * Voice the other person hears, the user's own or one of the list, and the
 * voice the user hears, the speaker's own (by default) or one of the list in
 * the user's language. Both share the list and the favorites.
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

  const saved: Record<Direction, Voice> = {
    outbound: settings.voiceOutbound,
    inbound: settings.voiceInbound,
  };
  // Latest choice of each direction.
  const latestChoice = useRef<Record<Direction, number>>({ outbound: 0, inbound: 0 });

  const choose = (direction: Direction, voice: Voice) => {
    const before = saved[direction];
    const mine = ++latestChoice.current[direction];
    return run(
      setVoice(voice, direction).catch((e: unknown) => {
        // Not chosen after all: its button is not on screen. A later choice
        // has its own.
        if (latestChoice.current[direction] === mine) {
          preview.stopOthers(direction, before.kind === "prebuilt" ? before.name : null);
        }
        throw e;
      }),
    );
  };
  const tools = { hasKey, list, preview, favorites };

  return (
    <section aria-labelledby="voice-title">
      <h1 id="voice-title">{t("settings.nav.voice")}</h1>
      <p className="intro">{t("voices.intro")}</p>
      <SectionError code={error} onDismiss={clear} />
      <PreviewErrorNote code={preview.error} onDismiss={preview.clearError} />
      <VoiceListNote hasKey={hasKey} list={list} onOpenKey={onOpenKey} />
      <VoiceGroup
        {...tools}
        direction="outbound"
        voice={saved.outbound}
        language={languages?.theirs ?? null}
        onChange={(voice) => choose("outbound", voice)}
      />
      <VoiceGroup
        {...tools}
        direction="inbound"
        voice={saved.inbound}
        language={languages?.mine ?? null}
        onChange={(voice) => choose("inbound", voice)}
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
