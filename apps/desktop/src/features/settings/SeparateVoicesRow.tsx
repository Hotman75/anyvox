import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Switch } from "../../components/ui/Switch";
import type { Separation } from "../../ipc/types";
import { Row } from "./Row";

interface SeparateVoicesRowProps {
  separation: Separation;
  checked: boolean;
  onChange: (on: boolean) => void;
}

/**
 * Two people speaking at once, each translated. Shown where the computer
 * has what it needs, or while the choice is on, so it can be turned off.
 * What it costs is told before it is turned on.
 */
export function SeparateVoicesRow({ separation, checked, onChange }: SeparateVoicesRowProps) {
  const { t } = useTranslation();
  if (!separation.available && !checked) return null;
  return (
    <>
      <h2>{t("separation.heading")}</h2>
      <div className="group">
        <Row id="a-sep" title={t("separation.title")} hint={t("separation.hint")}>
          <Switch labelledBy="a-sep" checked={checked} onChange={onChange} />
        </Row>
      </div>
      {separation.available ? (
        <p className="pied">{t("separation.price")}</p>
      ) : (
        <Note tone="warn" role="status">
          <p>{t("separation.missing")}</p>
        </Note>
      )}
    </>
  );
}
