import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { setTypedPinned } from "../../ipc/text";
import type { ErrorCode } from "../../ipc/types";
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
  /** Why the last button did nothing. */
  const [refused, setRefused] = useState<ErrorCode | null>(null);
  const pinned = settings?.typedPinned ?? true;

  useEffect(() => {
    document.documentElement.classList.add(PAGE_CLASS);
    return () => document.documentElement.classList.remove(PAGE_CLASS);
  }, []);

  const run = (change: Promise<void>) => {
    setRefused(null);
    change.catch((e) => setRefused(errorCode(e)));
  };

  // On the whole page: nothing has the focus while the field is disabled.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      // Escape also cancels the composition of a Japanese or Chinese word.
      if (e.key !== "Escape" || e.isComposing) return;
      e.preventDefault();
      closeTypedWindow().catch((error) => setRefused(errorCode(error)));
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="flottante-page">
      <main className="flottante" aria-label={t("typed.windowLabel")} data-tauri-drag-region>
        {settings && (
          <TypedText
            languages={settings.languages}
            activeKey={settings.activeKey}
            autoFocus
            notice={refused}
          />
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
