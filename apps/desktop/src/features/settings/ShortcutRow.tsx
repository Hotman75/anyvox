import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Note } from "../../components/ui/Note";
import { shortcutLabel } from "../../lib/shortcutKeys";
import { Row } from "./Row";
import { type OtherShortcuts, SHORTCUT_ROLES, type ShortcutRole } from "./shortcutRoles";
import { useShortcutCapture } from "./useShortcutCapture";
import "./shortcut-row.css";

interface ShortcutRowProps {
  shortcut: string | null;
  /** What the shortcut does: start or stop (default), pause, or typed translation. */
  role?: ShortcutRole;
  /** The other global shortcuts, whose keys this one cannot take. */
  others?: OtherShortcuts;
}

/**
 * A global shortcut (see `role`): pressed on
 * the keyboard, or removed. What goes wrong is said under the line.
 */
export function ShortcutRow({ shortcut, role = "toggle", others }: ShortcutRowProps) {
  const { t } = useTranslation();
  const capture = useShortcutCapture(role, others);
  const { id, title } = SHORTCUT_ROLES[role];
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
              "usedBy" in capture.refusal
                ? SHORTCUT_ROLES[capture.refusal.usedBy].used
                : `settings.general.shortcutRefused.${capture.refusal.reason}`,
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
