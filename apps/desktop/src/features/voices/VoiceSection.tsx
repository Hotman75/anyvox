import { useRef } from "react";
import { Trans, useTranslation } from "react-i18next";
import { setPersonVoice, setSecondVoice, setVoice } from "../../ipc/settings";
import type { Snapshot, Voice } from "../../ipc/types";
import { Note } from "../../components/ui/Note";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { PeopleVoices } from "./PeopleVoices";
import { PreviewErrorNote } from "./PreviewErrorNote";
import { useFavoriteVoices } from "./useFavoriteVoices";
import { useVoiceList } from "./useVoiceList";
import { useVoicePreview } from "./useVoicePreview";
import { VoiceDirectionGroup } from "./VoiceDirectionGroup";
import { VoiceListNote } from "./VoiceListNote";
import type { VoiceSlot } from "./voiceSlot";
import "./voices.css";

interface VoiceSectionProps {
  snapshot: Snapshot;
  /** Opens the section about keys. */
  onOpenKey: () => void;
  /** Opens "try my voice". */
  onOpenTryVoice: () => void;
}

/**
 * Voice that says the translation, for each direction, and for the other
 * people when they are told apart.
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

  // Two people said by one voice from the list: hard to follow.
  const sameVoice =
    settings.voiceInbound.kind === "prebuilt" &&
    settings.voiceSecond.kind === "prebuilt" &&
    settings.voiceInbound.name === settings.voiceSecond.name;

  // Latest choice of each group.
  const choices = useRef<Partial<Record<VoiceSlot, number>>>({});

  const choose = (slot: VoiceSlot, saved: Voice, save: () => Promise<void>) => {
    const mine = (choices.current[slot] ?? 0) + 1;
    choices.current[slot] = mine;
    return run(
      save().catch((e: unknown) => {
        // Not chosen after all: its button is not on screen. A later choice
        // has its own.
        if (choices.current[slot] === mine) {
          preview.stopOthers(slot, saved.kind === "prebuilt" ? saved.name : null);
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
        slot="outbound"
        voice={settings.voiceOutbound}
        language={languages?.theirs ?? null}
        hasKey={hasKey}
        list={list}
        preview={preview}
        favorites={favorites}
        onChange={(voice) =>
          choose("outbound", settings.voiceOutbound, () => setVoice("outbound", voice))
        }
      />
      {settings.voicePerPerson && (
        <PeopleVoices
          voices={snapshot.peopleVoices}
          choices={settings.peopleVoices}
          language={languages?.mine ?? null}
          hasKey={hasKey}
          list={list}
          preview={preview}
          favorites={favorites}
          onChange={(person, voice) =>
            choose(`person${person}`, snapshot.peopleVoices[person], () =>
              setPersonVoice(person, voice),
            )
          }
        />
      )}
      <VoiceDirectionGroup
        slot="inbound"
        voice={settings.voiceInbound}
        language={languages?.mine ?? null}
        hasKey={hasKey}
        list={list}
        preview={preview}
        favorites={favorites}
        onChange={(voice) =>
          choose("inbound", settings.voiceInbound, () => setVoice("inbound", voice))
        }
      />
      {settings.voicePerPerson && <p className="pied">{t("voices.people.fallback")}</p>}
      {settings.separateVoices && (
        <VoiceDirectionGroup
          slot="second"
          voice={settings.voiceSecond}
          language={languages?.mine ?? null}
          hasKey={hasKey}
          list={list}
          preview={preview}
          favorites={favorites}
          onChange={(voice) =>
            choose("second", settings.voiceSecond, () => setSecondVoice(voice))
          }
        />
      )}
      {settings.separateVoices && sameVoice && (
        <Note>
          <p>{t("voices.second.same")}</p>
        </Note>
      )}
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
