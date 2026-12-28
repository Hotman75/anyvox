import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { TextLine } from "../../ipc/types";

/** One line: who speaks, the translation and, for the user, their own words. */
export function TextLineItem({ line, latest }: { line: TextLine; latest: boolean }) {
  const { t } = useTranslation();
  const mine = line.direction === "outbound";
  return (
    <li className={["phrase", mine ? "moi" : "", latest ? "derniere" : ""].filter(Boolean).join(" ")}>
      <span className="qui" role="img" aria-label={t(mine ? "text.me" : "text.them")}>
        <Icon name={mine ? "mic" : "head"} />
      </span>
      <div>
        {line.translated.trim() && <p>{line.translated.trim()}</p>}
        {mine && line.spoken.trim() && <p className="dit">{line.spoken.trim()}</p>}
      </div>
    </li>
  );
}
