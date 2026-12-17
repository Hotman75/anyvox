import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Switch } from "../../components/ui/Switch";
import type { Separation } from "../../ipc/types";
import { Row } from "./Row";
import { SeparationDownload } from "./SeparationDownload";
import { useSeparationSetup } from "./useSeparationSetup";

interface SeparateVoicesRowProps {
  separation: Separation;
  checked: boolean;
  onChange: (on: boolean) => void;
}

/**
 * Two people speaking at once, each translated. Shown where the computer has
 * what it needs or can download it, or while the choice is on, so it can be
 * turned off. What it costs is told before it is turned on.
 */
export function SeparateVoicesRow({ separation, checked, onChange }: SeparateVoicesRowProps) {
  const { t } = useTranslation();
  const setup = useSeparationSetup();
  const { available, fallback } = separation;
  // Files there but unusable (changed, cut) can be downloaded again.
  const bytes = available && fallback !== "unavailable" ? null : (setup?.downloadBytes ?? null);
  if (!available && !checked && bytes === null) return null;
  return (
    <>
      <h2>{t("separation.heading")}</h2>
      <div className="group">
        <Row id="a-sep" title={t("separation.title")} hint={t("separation.hint")}>
          {(available || checked) && (
            <Switch labelledBy="a-sep" checked={checked} onChange={onChange} />
          )}
        </Row>
        {setup && bytes !== null && <SeparationDownload setup={setup} bytes={bytes} />}
      </div>
      {!available && checked && (
        <Note tone="warn" role="status">
          <p>{t("separation.missing")}</p>
        </Note>
      )}
      {(available || bytes !== null) && <p className="pied">{t("separation.price")}</p>}
    </>
  );
}
