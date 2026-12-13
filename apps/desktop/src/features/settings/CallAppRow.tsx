import { useTranslation } from "react-i18next";
import { Select } from "../../components/ui/Select";
import type { App } from "../../ipc/types";
import { Row } from "./Row";

const NONE = "none";

interface CallAppRowProps {
  /** Applications playing sound, those playing now first (engine order). */
  apps: App[];
  /** Whether Windows can capture a single application's sound. */
  supported: boolean;
  /** Saved choice; `null` captures none. */
  value: string | null;
  onChange: (id: string | null) => void;
}

/**
 * The call application whose sound Anyvox translates. The list follows the
 * engine: it is read again whenever an application starts or stops playing
 * sound (`devicesChanged`). No application name is known in advance.
 */
export function CallAppRow({ apps, supported, value, onChange }: CallAppRowProps) {
  const { t } = useTranslation();

  if (!supported) {
    return (
      <Row id="a-app" title={t("audio.callApp")} hint={t("audio.callAppHint")}>
        <span className="etat" role="status">
          <i className="pt err" />
          {t("audio.callAppUnsupported")}
        </span>
      </Row>
    );
  }

  const options = [
    { value: NONE, label: t("audio.callAppNone") },
    ...apps.map((a) => ({ value: a.id, label: a.displayName })),
  ];
  return (
    <Row
      id="a-app"
      title={t("audio.callApp")}
      hint={t(apps.length === 0 ? "audio.callAppEmpty" : "audio.callAppHint")}
    >
      <Select
        labelledBy="a-app"
        icon="phone"
        className="ligne-sel"
        value={value ?? NONE}
        options={options}
        fallbackLabel={t("audio.callAppSilent")}
        onChange={(v) => onChange(v === NONE ? null : v)}
      />
    </Row>
  );
}
