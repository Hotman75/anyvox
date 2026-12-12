import { useEffect } from "react";
import { CallWindow } from "./features/call/CallWindow";
import { SettingsWindow } from "./features/settings/SettingsWindow";
import { applyUiLanguage } from "./i18n";
import { useEngine } from "./state/engine";
import { useTheme } from "./theme/useTheme";

/** The window to draw, chosen by the URL the shell opened (`?view=`). */
function currentView(): { view: "main" | "settings"; section: string | null } {
  const params = new URLSearchParams(window.location.search);
  return {
    view: params.get("view") === "settings" ? "settings" : "main",
    section: params.get("section"),
  };
}

export function App() {
  const connect = useEngine((s) => s.connect);
  const theme = useEngine((s) => s.snapshot?.settings.theme ?? "system");
  const uiLanguage = useEngine((s) => s.snapshot?.settings.uiLanguage ?? null);
  const { view, section } = currentView();

  useEffect(() => connect(), [connect]);
  useTheme(theme);
  useEffect(() => applyUiLanguage(uiLanguage), [uiLanguage]);

  return view === "settings" ? <SettingsWindow initial={section} /> : <CallWindow />;
}
