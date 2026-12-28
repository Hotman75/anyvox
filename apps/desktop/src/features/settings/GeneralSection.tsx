import { useTranslation } from "react-i18next";
import { Segmented } from "../../components/ui/Segmented";
import { Select } from "../../components/ui/Select";
import {
  setBubbleStyle,
  setCloseAction,
  setOnboardingDone,
  setStartMode,
  setTheme,
  setUiLanguage,
} from "../../ipc/settings";
import type { BubbleStyle, CloseAction, Settings, StartMode, Theme } from "../../ipc/types";
import { resources, systemLanguage } from "../../i18n";
import { languageName } from "../../lib/languages";
import { useSettingsPage } from "../../state/settingsPage";
import type { UpdateBlock } from "../../lib/updateStatus";
import { UpdateRows } from "../updates/UpdateRows";
import { Row } from "./Row";
import { SectionError } from "./SectionError";
import { ShortcutRow } from "./ShortcutRow";
import { useReportError } from "./useReportError";

const SYSTEM = "system";

interface GeneralSectionProps {
  settings: Settings;
  /**
   * A translation or "try my voice" is running: the first use is not shown
   * again under it.
   */
  replayBlocked?: boolean;
  /** What keeps Anyvox from closing to update itself now. */
  updateBlock?: UpdateBlock | null;
}

/**
 * Start-up mode, interface language, theme, what closing the window does,
 * look of the floating bubble, global shortcut, updates and first use shown again.
 */
export function GeneralSection({
  settings,
  replayBlocked = false,
  updateBlock = null,
}: GeneralSectionProps) {
  const { t, i18n } = useTranslation();
  const { error, clear, run } = useReportError();

  // Lower-case in the sentence ("Like Windows (français)"), as Intl names it.
  const system = new Intl.DisplayNames([i18n.language], { type: "language" }).of(systemLanguage());
  const uiOptions = [
    { value: SYSTEM, label: t("settings.general.uiSystem", { language: system }) },
    ...Object.keys(resources).map((code) => ({ value: code, label: languageName(code, code) })),
  ];

  const close = useSettingsPage((s) => s.close);

  // The walkthrough shows again in the place of the settings.
  const replay = () => run(Promise.resolve(setOnboardingDone(false)).then(close));

  return (
    <section aria-labelledby="general-title">
      <h1 id="general-title">{t("settings.nav.general")}</h1>
      <div className="group first">
        <Row id="g-mode" title={t("settings.general.mode")} hint={t("settings.general.modeHint")}>
          <Segmented<StartMode>
            role="radiogroup"
            labelledBy="g-mode"
            value={settings.startMode}
            onChange={(v) => run(setStartMode(v))}
            options={[
              { value: "call", label: t("modes.call"), icon: "phone" },
              { value: "listen", label: t("modes.listen"), icon: "head" },
              { value: "speak", label: t("modes.speak"), icon: "mic" },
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
        <Row id="g-close" title={t("settings.general.closeAction")}>
          <Segmented<CloseAction>
            role="radiogroup"
            labelledBy="g-close"
            className="fermeture"
            value={settings.closeAction}
            onChange={(v) => run(setCloseAction(v))}
            options={[
              { value: "tray", label: t("settings.general.closeTray") },
              { value: "quit", label: t("settings.general.closeQuit") },
            ]}
          />
        </Row>
        <Row
          id="g-bubble"
          title={t("settings.general.bubble")}
          hint={t("settings.general.bubbleHint")}
        >
          <Segmented<BubbleStyle>
            role="radiogroup"
            labelledBy="g-bubble"
            className="deux"
            value={settings.bubbleStyle}
            onChange={(v) => run(setBubbleStyle(v))}
            options={[
              { value: "full", label: t("settings.general.bubbleFull") },
              { value: "compact", label: t("settings.general.bubbleCompact") },
            ]}
          />
        </Row>
        <ShortcutRow
          shortcut={settings.toggleShortcut}
          others={{ pause: settings.pauseShortcut, typed: settings.typedShortcut }}
        />
        <ShortcutRow
          shortcut={settings.pauseShortcut}
          role="pause"
          others={{ toggle: settings.toggleShortcut, typed: settings.typedShortcut }}
        />
        <ShortcutRow
          shortcut={settings.typedShortcut}
          role="typed"
          others={{ toggle: settings.toggleShortcut, pause: settings.pauseShortcut }}
        />
        <UpdateRows enabled={settings.checkUpdates} block={updateBlock} run={run} />
        <Row
          id="g-replay"
          title={t("settings.general.replay")}
          hint={t(replayBlocked ? "settings.general.replayBusy" : "settings.general.replayHint")}
          hintId="g-replay-hint"
        >
          <button
            type="button"
            className="btn sec"
            aria-describedby="g-replay-hint"
            disabled={replayBlocked}
            onClick={replay}
          >
            {t("settings.general.replayAction")}
          </button>
        </Row>
      </div>
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
