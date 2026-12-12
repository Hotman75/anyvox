import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import { Select } from "../../components/ui/Select";
import { setTheme, setUiLanguage } from "../../ipc/settings";
import type { Settings, Theme } from "../../ipc/types";
import { resources, systemLanguage } from "../../i18n";
import { languageName } from "../../lib/languages";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { useReportError } from "./useReportError";

const SYSTEM = "system";

/** Start-up mode, interface language and theme. */
export function GeneralSection({ settings }: { settings: Settings }) {
  const { t, i18n } = useTranslation();
  const { error, clear, run } = useReportError();

  // Lower-case in the sentence ("Like Windows (français)"), as Intl names it.
  const system = new Intl.DisplayNames([i18n.language], { type: "language" }).of(systemLanguage());
  const uiOptions = [
    { value: SYSTEM, label: t("settings.general.uiSystem", { language: system }) },
    ...Object.keys(resources).map((code) => ({ value: code, label: languageName(code, code) })),
  ];

  return (
    <section aria-labelledby="general-title">
      <h1 id="general-title">{t("settings.nav.general")}</h1>
      <div className="group first">
        <Row id="g-mode" title={t("settings.general.mode")} hint={t("settings.general.modeHint")}>
          <Segmented
            role="radiogroup"
            labelledBy="g-mode"
            value="call"
            onChange={() => {}}
            options={[
              { value: "call", label: t("modes.call"), icon: "phone" },
              { value: "listen", label: t("modes.listen"), icon: "head", soon: true },
              { value: "record", label: t("modes.record"), icon: "mic", soon: true },
            ]}
          />
        </Row>
        <Row id="g-ui" title={t("settings.general.uiLanguage")}>
          <Select
            labelledBy="g-ui"
            className="ligne-sel"
            value={settings.uiLanguage ?? SYSTEM}
            options={uiOptions}
            onChange={(v) => run(setUiLanguage(v === SYSTEM ? null : v))}
          />
        </Row>
        <Row id="g-theme" title={t("settings.general.theme")}>
          <Segmented<Theme>
            role="radiogroup"
            labelledBy="g-theme"
            value={settings.theme}
            onChange={(v) => run(setTheme(v))}
            options={[
              { value: "system", label: t("settings.general.themeSystem") },
              { value: "light", label: t("settings.general.themeLight") },
              { value: "dark", label: t("settings.general.themeDark") },
            ]}
          />
        </Row>
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
