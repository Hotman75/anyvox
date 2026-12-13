import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { App } from "../../ipc/types";

interface ListenAppPickerProps {
  /** Applications playing sound, those playing now first (engine order). */
  apps: App[];
  /** Saved choice; `null` listens to none. */
  value: string | null;
  onChange: (id: string) => void;
}

/** One application of the list: a web browser or anything else playing sound. */
function AppIcon({ app }: { app: App | undefined }) {
  return (
    <span className={app?.isBrowser ? "ico web" : "ico"}>
      <Icon name={app?.isBrowser ? "globe" : "speaker"} />
    </span>
  );
}

/**
 * Which application to translate. The list follows the engine: it is read
 * again whenever an application starts or stops playing sound. No
 * application name is known in advance; the chosen one stays listed while
 * it is silent.
 */
export function ListenAppPicker({ apps, value, onChange }: ListenAppPickerProps) {
  const { t } = useTranslation();
  const silent = value !== null && !apps.some((a) => a.id === value);
  return (
    <>
      <div className="sec-t" id="listen-apps">
        {t("listen.appsTitle")}
      </div>
      {apps.length === 0 && !silent ? (
        <p className="listen-empty">{t("listen.empty")}</p>
      ) : (
        <div className="group listen-apps" role="radiogroup" aria-labelledby="listen-apps">
          {apps.map((app) => (
            <button
              key={app.id}
              type="button"
              role="radio"
              className="app"
              aria-checked={app.id === value}
              onClick={() => onChange(app.id)}
            >
              <AppIcon app={app} />
              <span className="tx">
                <b>{app.displayName}</b>
              </span>
              <i className="radio" />
            </button>
          ))}
          {silent && (
            <button type="button" role="radio" className="app" aria-checked>
              <AppIcon app={undefined} />
              <span className="tx">
                <b>{t("listen.chosenApp")}</b>
                <small>{t("listen.silent")}</small>
              </span>
              <i className="radio" />
            </button>
          )}
        </div>
      )}
    </>
  );
}

interface ListenedAppProps {
  app: App | undefined;
}

/** While listening: the application being translated, not changeable. */
export function ListenedApp({ app }: ListenedAppProps) {
  const { t } = useTranslation();
  return (
    <>
      <div className="sec-t">{t("listen.liveAppTitle")}</div>
      <div className="group listen-apps">
        <div className="app fixe">
          <AppIcon app={app} />
          <span className="tx">
            <b>{app?.displayName ?? t("listen.chosenApp")}</b>
            <small>{t("listen.translating")}</small>
          </span>
        </div>
      </div>
    </>
  );
}
