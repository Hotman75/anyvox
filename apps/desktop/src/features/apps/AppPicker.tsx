import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";
import { Icon } from "../../components/ui/Icon";
import type { App } from "../../ipc/types";
import { launchChoices } from "../../lib/launchApp";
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

/** Icon of an application: a web browser or anything else playing sound. */
function AppIcon({ app }: { app: App }) {
  return (
    <span className={app.isBrowser ? "ico web" : "ico"} aria-hidden="true">
      <Icon name={app.isBrowser ? "globe" : "speaker"} />
    </span>
  );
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

  return (
    <Dialog title={title} onClose={onCancel}>
      {choices.length > 0 ? (
        <div className="apppick" role="radiogroup" aria-label={title}>
          {choices.map((app) => (
            <button
              key={app.id}
              type="button"
              role="radio"
              className="app"
              aria-checked={app.id === chosen?.id}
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
