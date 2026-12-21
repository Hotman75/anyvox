import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { shortcutLabel } from "../../lib/shortcutKeys";
import { Row } from "./Row";
import { SHORTCUT_ROLES, type ShortcutRole } from "./shortcutRoles";
import { useShortcutCapture } from "./useShortcutCapture";
import "./shortcut-row.css";

interface ShortcutRowProps {
  shortcut: string | null;
  /** What the shortcut does: start or stop (default), or pause and resume. */
  role?: ShortcutRole;
  /** The other global shortcut, whose keys this one cannot take. */
  other?: string | null;
}

/**
 * A global shortcut (start or stop the translation, or pause it): pressed on
 * the keyboard, or removed. What goes wrong is said under the line.
 */
export function ShortcutRow({ shortcut, role = "toggle", other = null }: ShortcutRowProps) {
  const { t } = useTranslation();
  const capture = useShortcutCapture(role, other);
  const { id, title, usedByOther } = SHORTCUT_ROLES[role];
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
        id={id}
        title={t(title)}
        hint={t(
          capture.capturing ? "settings.general.shortcutCancel" : "settings.general.shortcutHint",
        )}
        hintId={`${id}-hint`}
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
            id={`${id}-keys`}
            className={capture.capturing ? "touches saisie" : "touches"}
            aria-labelledby={`${id} ${id}-keys`}
            aria-describedby={`${id}-hint`}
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
          <p>
            {t(
              capture.refusal === "usedByOther"
                ? usedByOther
                : `settings.general.shortcutRefused.${capture.refusal}`,
            )}
          </p>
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
