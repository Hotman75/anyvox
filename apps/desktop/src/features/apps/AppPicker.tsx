import { type KeyboardEvent, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";
import type { App } from "../../ipc/types";
import { moveTarget } from "../../lib/arrowKeys";
import { launchChoices } from "../../lib/launchApp";
import { AppIcon } from "./AppIcon";
import { BrowserWarning } from "./BrowserWarning";
import "./apps.css";

interface AppPickerProps {
  /** Title of the window ("Which app to translate?"). */
  title: string;
  /** Applications playing sound, those playing now first (engine order). */
  apps: App[];
  /** Last application chosen: offered and ticked, even while silent. */
  value: string | null;
  /** Said when no application plays sound. */
  emptyText: string;
  /** Starts with the application ticked. */
  onLaunch: (id: string) => void;
  /** Starts without any application (a call translating my voice alone). */
  onLaunchWithout?: () => void;
  onCancel: () => void;
}

/**
 * Which application to translate, asked when Start is pressed. The list
 * follows the engine: it is read again whenever an application starts or
 * stops playing sound; no application name is known in advance. The last
 * one chosen is offered and ticked, even while it plays no sound (the call
 * app before the other person speaks). "Start" waits for a choice; a
 * browser is warned about (its sound goes down as a whole). With
 * `onLaunchWithout`, a start without any application is offered too.
 */
export function AppPicker({
  title,
  apps,
  value,
  emptyText,
  onLaunch,
  onLaunchWithout,
  onCancel,
}: AppPickerProps) {
  const { t } = useTranslation();
  // Until the user ticks one, the last choice is ticked.
  const [picked, setPicked] = useState<string | null>(null);
  const choices = launchChoices(apps, value);
  const wanted = picked ?? value;
  const chosen = choices.find((a) => a.id === wanted) ?? null;

  // Radio group: a single stop in the tab order, the arrows tick.
  const group = useRef<HTMLDivElement>(null);
  const tabStop = chosen?.id ?? choices[0]?.id;
  const onKeyDown = (e: KeyboardEvent) => {
    const at = choices.findIndex((a) => a.id === tabStop);
    const next = moveTarget(e.key, at, choices.length);
    const app = next === null ? undefined : choices[next];
    if (next === null || !app) return;
    e.preventDefault();
    setPicked(app.id);
    group.current?.querySelectorAll<HTMLButtonElement>("[role=radio]")[next]?.focus();
  };

  return (
    <Dialog title={title} onClose={onCancel}>
      {choices.length > 0 ? (
        <div
          className="apppick"
          role="radiogroup"
          aria-label={title}
          ref={group}
          onKeyDown={onKeyDown}
        >
          {choices.map((app) => (
            <button
              key={app.id}
              type="button"
              role="radio"
              className="app"
              aria-checked={app.id === chosen?.id}
              tabIndex={app.id === tabStop ? 0 : -1}
              onClick={() => setPicked(app.id)}
            >
              <AppIcon app={app} />
              <span className="tx">
                <b>{app.displayName}</b>
                {app.silent && <small>{t("apps.muted")}</small>}
              </span>
              <i className="radio" />
            </button>
          ))}
        </div>
      ) : (
        <p className="apppick-empty">{emptyText}</p>
      )}
      {chosen?.isBrowser && <BrowserWarning />}
      <div className="apppick-actions">
        <button type="button" className="btn sec" onClick={onCancel}>
          {t("common.cancel")}
        </button>
        {onLaunchWithout && (
          <button type="button" className="btn sec" onClick={onLaunchWithout}>
            {t("apps.launchWithout")}
          </button>
        )}
        <button
          type="button"
          className="btn"
          disabled={!chosen}
          onClick={() => chosen && onLaunch(chosen.id)}
        >
          {t("apps.launch")}
        </button>
      </div>
    </Dialog>
  );
}
