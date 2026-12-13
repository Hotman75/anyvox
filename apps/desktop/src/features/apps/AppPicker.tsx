import { useTranslation } from "react-i18next";
import { Dialog } from "../../components/ui/Dialog";
import { Icon } from "../../components/ui/Icon";
import type { App } from "../../ipc/types";
import "./apps.css";

interface AppPickerProps {
  /** Title of the window ("Which app to translate?"). */
  title: string;
  /** Applications playing sound, those playing now first (engine order). */
  apps: App[];
  /** Saved choice; `null` translates none. */
  value: string | null;
  /** Said when no application plays sound. */
  emptyText: string;
  onChoose: (id: string | null) => void;
  onClose: () => void;
}

/** Icon of an application: a web browser or anything else playing sound. */
function AppIcon({ app }: { app: App | undefined }) {
  return (
    <span className={app?.isBrowser ? "ico web" : "ico"} aria-hidden="true">
      <Icon name={app?.isBrowser ? "globe" : "speaker"} />
    </span>
  );
}

/**
 * Which application to translate, in a window over the page. The list
 * follows the engine: it is read again whenever an application starts or
 * stops playing sound. No application name is known in advance; the chosen
 * one stays listed while it is silent. Choosing closes the window.
 */
export function AppPicker({ title, apps, value, emptyText, onChoose, onClose }: AppPickerProps) {
  const { t } = useTranslation();
  const silent = value !== null && !apps.some((a) => a.id === value);
  const choose = (id: string | null) => {
    if (id !== value) onChoose(id);
    onClose();
  };
  return (
    <Dialog title={title} onClose={onClose}>
      <div className="apppick" role="radiogroup" aria-label={title}>
        <button
          type="button"
          role="radio"
          className="app"
          aria-checked={value === null}
          onClick={() => choose(null)}
        >
          <span className="ico none" aria-hidden="true">
            <Icon name="x" />
          </span>
          <span className="tx">
            <b>{t("apps.noneName")}</b>
          </span>
          <i className="radio" />
        </button>
        {apps.map((app) => (
          <button
            key={app.id}
            type="button"
            role="radio"
            className="app"
            aria-checked={app.id === value}
            onClick={() => choose(app.id)}
          >
            <AppIcon app={app} />
            <span className="tx">
              <b>{app.displayName}</b>
            </span>
            <i className="radio" />
          </button>
        ))}
        {silent && (
          <button
            type="button"
            role="radio"
            className="app"
            aria-checked
            onClick={() => choose(value)}
          >
            <AppIcon app={undefined} />
            <span className="tx">
              <b>{t("apps.chosen")}</b>
              <small>{t("apps.muted")}</small>
            </span>
            <i className="radio" />
          </button>
        )}
      </div>
      {apps.length === 0 && <p className="apppick-empty">{emptyText}</p>}
    </Dialog>
  );
}
