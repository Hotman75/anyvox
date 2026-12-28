import { type KeyboardEvent, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { setTypedPinned } from "../../ipc/text";
import { closeTypedWindow } from "../../ipc/window";
import { useEngine } from "../../state/engine";
import { TypedText } from "./TypedText";
import "./typed-window.css";

/** Class on <html> that makes the page see-through around the card. */
const PAGE_CLASS = "view-typed";

/**
 * Typed translation in its own window, opened by its shortcut or from the
 * bubble: ready to type at once, closed with Escape, moved by dragging it.
 */
export function TypedWindow() {
  const { t } = useTranslation();
  const settings = useEngine((s) => s.snapshot?.settings);
  const setError = useEngine((s) => s.setError);
  const pinned = settings?.typedPinned ?? true;

  useEffect(() => {
    document.documentElement.classList.add(PAGE_CLASS);
    return () => document.documentElement.classList.remove(PAGE_CLASS);
  }, []);

  const run = (change: Promise<void>) => void change.catch((e) => setError(errorCode(e)));
  const onKeyDown = (e: KeyboardEvent) => {
    // Escape also cancels the composition of a Japanese or Chinese word.
    if (e.key !== "Escape" || e.nativeEvent.isComposing) return;
    e.preventDefault();
    run(closeTypedWindow());
  };

  return (
    <div className="flottante-page" onKeyDown={onKeyDown}>
      <main className="flottante" aria-label={t("typed.windowLabel")} data-tauri-drag-region>
        {settings && (
          <TypedText languages={settings.languages} activeKey={settings.activeKey} autoFocus />
        )}
        <div className="flottante-actions">
          <button
            type="button"
            aria-label={t("subtitles.pin")}
            aria-pressed={pinned}
            title={t(pinned ? "subtitles.unpinHint" : "subtitles.pinHint")}
            onClick={() => run(setTypedPinned(!pinned))}
          >
            <Icon name="pin" />
          </button>
          <button
            type="button"
            aria-label={t("typed.close")}
            title={t("typed.closeHint")}
            onClick={() => run(closeTypedWindow())}
          >
            <Icon name="x" />
          </button>
        </div>
      </main>
    </div>
  );
}
