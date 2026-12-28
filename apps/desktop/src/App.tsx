import { useEffect } from "react";
import { BubbleWindow } from "./features/bubble/BubbleWindow";
import { SubtitlesWindow } from "./features/subtitles/SubtitlesWindow";
import { TypedWindow } from "./features/typed-text/TypedWindow";
import { applyUiLanguage } from "./i18n";
import { useEngine } from "./state/engine";
import { MainWindow } from "./MainWindow";
import { useTheme } from "./theme/useTheme";

/** The window to draw, chosen by the URL the shell opened (`?view=`). */
type View = "main" | "bubble" | "subtitles" | "typed";

function currentView(): View {
  const asked = new URLSearchParams(window.location.search).get("view");
  return asked === "bubble" || asked === "subtitles" || asked === "typed" ? asked : "main";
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
  if (view === "subtitles") return <SubtitlesWindow />;
  if (view === "typed") return <TypedWindow />;
  return <MainWindow />;
}
