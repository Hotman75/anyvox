import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import type { Voice } from "../../ipc/types";
import { PersonVoiceRow, type VoiceTools } from "./PersonVoiceRow";

interface PeopleVoicesProps extends VoiceTools {
  /** Voices in use, one per person. */
  voices: Voice[];
  /** The user's choices; `null`: the suggested voice. */
  choices: (Voice | null)[];
  /** `null`: back to the suggested voice. */
  onChange: (person: number, voice: Voice | null) => void;
}

/** A voice for each of the people heard, in the order they first speak. */
export function PeopleVoices({ voices, choices, onChange, ...tools }: PeopleVoicesProps) {
  const { t } = useTranslation();
  const names = voices.flatMap((v) => (v.kind === "prebuilt" ? [v.name] : []));
  const shared = new Set(names).size < names.length;
  return (
    <>
      <h2>{t("voices.people.heading")}</h2>
      <p className="intro">{t("voices.people.intro")}</p>
      <div className="group">
        {voices.map((voice, person) => (
          <PersonVoiceRow
            key={person}
            {...tools}
            person={person}
            voice={voice}
            own={choices[person] != null}
            onChoose={(name) => onChange(person, { kind: "prebuilt", name })}
            onSuggested={() => onChange(person, null)}
          />
        ))}
      </div>
      {shared && (
        <Note>
          <p>{t("voices.people.same")}</p>
        </Note>
      )}
    </>
  );
}
