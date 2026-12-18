import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import type { Snapshot } from "../../ipc/types";
import type { SettingsPage as Page, SettingsSection } from "../../ipc/window";
import { currentError } from "../../lib/currentError";
import { useMediaQuery } from "../../lib/useMediaQuery";
import { useEngine } from "../../state/engine";
import { useSettingsPage } from "../../state/settingsPage";
import { TitleBar } from "../title-bar/TitleBar";
import { usePageHeight } from "../main-height/usePageHeight";
import { LiveBand } from "./LiveBand";
import { SectionError } from "./SectionError";
import { SettingsContent } from "./SettingsContent";
import { SettingsMenu } from "./SettingsMenu";
import { SettingsNav } from "./SettingsNav";
import "./settings.css";

/** Room for the sections beside the one shown (same width in settings.css). */
const WIDE = "(min-width: 680px)";

/**
 * Settings, over the main window: the list of the sections, then the one
 * chosen; side by side in a wide window. The arrow and Escape go one step
 * back, the last one to the main window.
 */
export function SettingsPage({ page, snapshot }: { page: Page; snapshot: Snapshot }) {
  // Engine errors (a lost device, a refused write…) show here too.
  const lastError = useEngine(currentError);
  const setError = useEngine((s) => s.setError);
  const { open, close } = useSettingsPage.getState();
  const wide = useMediaQuery(WIDE);
  const section: SettingsSection | null = page === "menu" ? (wide ? "general" : null) : page;
  const content = useRef<HTMLElement>(null);
  usePageHeight();
  const left = useRef<SettingsSection | null>(null);

  const back = useCallback(() => {
    if (section === null || wide) close();
    else open("menu");
  }, [section, wide, open, close]);

  // A list, a dialog or a shortcut being typed has already used its Escape.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      back();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [back]);

  // Each section opens at its top: the scroll of the one left behind does
  // not carry over (before paint, so it never shows mid-way).
  useLayoutEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [section]);

  // The line just pressed is gone: the keyboard goes on from the section.
  useEffect(() => {
    if (section === null) return;
    left.current = section;
    if (document.activeElement === document.body) content.current?.focus({ preventScroll: true });
  }, [section]);

  return (
    <div className="win reg">
      <TitleBar variant="settings" onBack={back} />
      {snapshot.translationEnabled && <LiveBand />}
      <div className="cadre">
        {wide && section && <SettingsNav current={section} onSelect={open} />}
        <main className="contenu" ref={content} tabIndex={-1}>
          <div key={section ?? "menu"} className={section ? "reg-page" : "reg-page liste"}>
            <SectionError code={lastError} onDismiss={() => setError(null)} />
            {section ? (
              <SettingsContent section={section} snapshot={snapshot} onOpen={open} />
            ) : (
              <SettingsMenu from={left.current} onSelect={open} />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
