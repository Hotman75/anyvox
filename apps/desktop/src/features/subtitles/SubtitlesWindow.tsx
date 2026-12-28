import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { setSubtitlesPinned, setSubtitlesShown } from "../../ipc/text";
import { useEngine } from "../../state/engine";
import { useText } from "../../state/text";
import { bandLines } from "./recentLines";
import { useRecentLines } from "./useRecentLines";
import "./subtitles.css";

/** Class on <html> that makes the page see-through around the band. */
const PAGE_CLASS = "view-subtitles";

/**
 * Subtitle band: the translation in large type, in its own window above the
 * others, moved by dragging it anywhere. The text goes away after a silence;
 * the band stays where the user put it.
 */
export function SubtitlesWindow() {
  const { t } = useTranslation();
  const settings = useEngine((s) => s.snapshot?.settings);
  const setError = useEngine((s) => s.setError);
  const connect = useText((s) => s.connect);
  const all = useText((s) => s.lines);
  const lines = bandLines(all, settings?.subtitlesOwnWords ?? false);
  const recent = useRecentLines(lines);
  const pinned = settings?.subtitlesPinned ?? true;

  useEffect(() => connect(), [connect]);
  useEffect(() => {
    document.documentElement.classList.add(PAGE_CLASS);
    return () => document.documentElement.classList.remove(PAGE_CLASS);
  }, []);

  const run = (change: Promise<void>) => void change.catch((e) => setError(errorCode(e)));

  return (
    <div className="bandeau-page">
      <section className="bandeau" aria-label={t("subtitles.label")} data-tauri-drag-region>
        {/* Not a live region: reading every word aloud would cover the call. */}
        <div className="bandeau-texte" data-tauri-drag-region>
          {lines.length === 0 && (
            <p className="attente" data-tauri-drag-region>
              {t("subtitles.waiting")}
            </p>
          )}
          {recent.map((line, i) => (
            <p
              key={line.id}
              className={i === recent.length - 1 ? "en-cours" : undefined}
              data-tauri-drag-region
            >
              {line.direction === "outbound" && (
                <span className="moi" role="img" aria-label={t("text.me")}>
                  <Icon name="mic" />
                </span>
              )}
              {line.translated.trim()}
            </p>
          ))}
        </div>
        <div className="bandeau-actions">
          <button
            type="button"
            aria-label={t("subtitles.pin")}
            aria-pressed={pinned}
            title={t(pinned ? "subtitles.unpinHint" : "subtitles.pinHint")}
            onClick={() => run(setSubtitlesPinned(!pinned))}
          >
            <Icon name="pin" />
          </button>
          <button
            type="button"
            aria-label={t("subtitles.close")}
            title={t("subtitles.close")}
            onClick={() => run(setSubtitlesShown(false))}
          >
            <Icon name="x" />
          </button>
        </div>
      </section>
    </div>
  );
}
