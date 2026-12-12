import { useEffect } from "react";
import { BubbleWindow } from "./features/bubble/BubbleWindow";
import { CallWindow } from "./features/call/CallWindow";
import { SettingsWindow } from "./features/settings/SettingsWindow";
import { applyUiLanguage } from "./i18n";
import { useEngine } from "./state/engine";
import { useTheme } from "./theme/useTheme";

/** The window to draw, chosen by the URL the shell opened (`?view=`). */
type View = "main" | "settings" | "bubble";

function currentView(): { view: View; section: string | null } {
  const params = new URLSearchParams(window.location.search);
  const asked = params.get("view");
  return {
    view: asked === "settings" || asked === "bubble" ? asked : "main",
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

  if (view === "settings") return <SettingsWindow initial={section} />;
  if (view === "bubble") return <BubbleWindow />;
  return <CallWindow />;
}
