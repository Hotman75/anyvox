import { useTranslation } from "react-i18next";
import appIcon from "../../assets/app-icon.svg";
import wordmarkDark from "../../assets/wordmark-dark.svg";
import wordmarkLight from "../../assets/wordmark-light.svg";
import { Icon } from "../../components/ui/Icon";
import { showBubbleWindow } from "../../ipc/window";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { TextPanelButton } from "../text-panel/TextPanelButton";
import { WindowButtons } from "./WindowButtons";
import "./title-bar.css";

interface TitleBarProps {
  /**
   * `main`: name, gear, floating mode, text panel, minimise and close (the
   * last two move to the panel's own bar while it shows). `settings`: back
   * arrow, title, minimise and close. `simple` (first use): name, minimise and close.
   */
  variant: "main" | "settings" | "simple";
  /** Icon and name shown (hidden on the welcome screen, whose logo is centred). */
  brand?: boolean;
  /** One step back (`settings`). */
  onBack?: () => void;
}

/** Title bar drawn by the interface (the windows have no system frame). */
export function TitleBar({ variant, brand = true, onBack }: TitleBarProps) {
  const { t } = useTranslation();
  const openSettings = useSettingsPage((s) => s.open);
  const panelOpen = useEngine((s) => s.snapshot?.settings.textPanelOpen ?? false);
  if (variant === "settings") {
    return (
      <header className="tb tb-reg" data-tauri-drag-region>
        <button
          type="button"
          className="retour"
          aria-label={t("titleBar.back")}
          title={t("titleBar.back")}
          onClick={onBack}
        >
          <Icon name="back" />
        </button>
        <span className="tb-sp" data-tauri-drag-region />
        <span className="tb-titre" data-tauri-drag-region>
          {t("settings.title")}
        </span>
        <WindowButtons />
      </header>
    );
  }
  return (
    <header className="tb" data-tauri-drag-region>
      {brand && <img className="tb-ic" src={appIcon} alt="" data-tauri-drag-region />}
      {brand && (
        <>
          <img className="tb-nom only-dark" src={wordmarkDark} alt="Anyvox" data-tauri-drag-region />
          <img className="tb-nom only-light" src={wordmarkLight} alt="Anyvox" data-tauri-drag-region />
        </>
      )}
      <span className="tb-sp" data-tauri-drag-region />
      {variant === "main" && (
        <button
          type="button"
          className="gear"
          aria-label={t("titleBar.settings")}
          title={t("titleBar.settings")}
          onClick={() => openSettings("menu")}
        >
          <Icon name="gear" />
        </button>
      )}
      {variant === "main" && (
        <button
          type="button"
          className="flottant"
          aria-label={t("titleBar.floating")}
          title={t("titleBar.floating")}
          onClick={() => void showBubbleWindow().catch(() => {})}
        >
          <Icon name="float" />
        </button>
      )}
      {variant === "main" && <TextPanelButton />}
      {!(variant === "main" && panelOpen) && <WindowButtons />}
    </header>
  );
}
