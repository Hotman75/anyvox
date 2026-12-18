import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { megabytes } from "../settings/voicePerPerson";

interface VoicePerPersonCardProps {
  /** Size of the files still to download; `null`: none. */
  bytes: number | null;
  /** How many people can have their own voice. */
  people: number;
  /** Already turned on. */
  active: boolean;
}

/** "One voice per person": what it brings, then its cost and size. */
export function VoicePerPersonCard({ bytes, people, active }: VoicePerPersonCardProps) {
  const { t } = useTranslation();
  return (
    <div className={active ? "carte-voix active" : "carte-voix"}>
      <span className="ico">
        <Icon name="people" />
      </span>
      <span className="tx">
        <b>{t("voicePerPerson.title")}</b>
        <span>{t("voicePerPerson.short")}</span>
        <small>
          {[
            t("voicePerPerson.limits", { people }),
            bytes !== null && t("voicePerPerson.size", { size: megabytes(bytes) }),
            active && t("voicePerPerson.active"),
          ]
            .filter(Boolean)
            .join(" · ")}
        </small>
      </span>
    </div>
  );
}
