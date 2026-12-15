import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { shortcutLabel } from "../../lib/shortcutKeys";
import { Row } from "./Row";
import { useShortcutCapture } from "./useShortcutCapture";
import "./shortcut-row.css";

/**
 * Global shortcut that starts or stops the translation: pressed on the
 * keyboard, or removed. What goes wrong is said under the line.
 */
export function ShortcutRow({ shortcut }: { shortcut: string | null }) {
  const { t } = useTranslation();
  const capture = useShortcutCapture();
  const label =
    shortcut &&
    shortcutLabel(shortcut, {
      shift: t("settings.general.keyShift"),
      windows: t("settings.general.keyWindows"),
      numpad: (digit) => t("settings.general.keyNumpad", { digit }),
    });
  const reason = (code: string) => t(`errors.${code}`, { defaultValue: t("errors.unknown") });
  const problem = label && !capture.capturing && !capture.error ? capture.problem : null;

  return (
    <>
      <Row
        id="g-shortcut"
        title={t("settings.general.shortcut")}
        hint={t(
          capture.capturing ? "settings.general.shortcutCancel" : "settings.general.shortcutHint",
        )}
        hintId="g-shortcut-hint"
      >
        <span className="raccourci">
          {label && !capture.capturing && (
            <button
              type="button"
              className="effacer"
              aria-label={t("settings.general.shortcutClear")}
              title={t("settings.general.shortcutClear")}
              onClick={capture.clear}
            >
              <Icon name="x" />
            </button>
          )}
          <button
            type="button"
            id="g-shortcut-keys"
            className={capture.capturing ? "touches saisie" : "touches"}
            aria-labelledby="g-shortcut g-shortcut-keys"
            aria-describedby="g-shortcut-hint"
            onClick={capture.start}
            onBlur={capture.cancel}
            onKeyDown={capture.onKeyDown}
            // Space would press the button again when it is released.
            onKeyUp={(e) => capture.capturing && e.preventDefault()}
          >
            {capture.capturing
              ? t("settings.general.shortcutPress")
              : (label ?? t("settings.general.shortcutNone"))}
          </button>
        </span>
      </Row>
      {capture.refusal && (
        <Note tone="warn" role="alert" className="note-raccourci">
          <p>{t(`settings.general.shortcutRefused.${capture.refusal}`)}</p>
        </Note>
      )}
      {capture.error && (
        <Note tone="err" role="alert" className="note-raccourci" onDismiss={capture.dismissError}>
          <p>{reason(capture.error)}</p>
          {label && !capture.problem && (
            <p>{t("settings.general.shortcutKept", { shortcut: label })}</p>
          )}
        </Note>
      )}
      {problem && (
        <Note tone="warn" role="status" className="note-raccourci">
          <p>{t("settings.general.shortcutInactive", { shortcut: label })}</p>
          <p>{reason(problem)}</p>
        </Note>
      )}
    </>
  );
}
