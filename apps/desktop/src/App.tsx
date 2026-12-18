import { useEffect } from "react";
import { BubbleWindow } from "./features/bubble/BubbleWindow";
import { applyUiLanguage } from "./i18n";
import { useEngine } from "./state/engine";
import { MainWindow } from "./MainWindow";
import { useTheme } from "./theme/useTheme";

/** The window to draw, chosen by the URL the shell opened (`?view=`). */
type View = "main" | "bubble";

function currentView(): View {
  const asked = new URLSearchParams(window.location.search).get("view");
  return asked === "bubble" ? asked : "main";
}

export function App() {
  const connect = useEngine((s) => s.connect);
  const theme = useEngine((s) => s.snapshot?.settings.theme ?? "system");
  const uiLanguage = useEngine((s) => s.snapshot?.settings.uiLanguage ?? null);
  const view = currentView();

  useEffect(() => connect(), [connect]);
  useTheme(theme);
  useEffect(() => applyUiLanguage(uiLanguage), [uiLanguage]);

  if (view === "bubble") return <BubbleWindow />;
  return <MainWindow />;
}
