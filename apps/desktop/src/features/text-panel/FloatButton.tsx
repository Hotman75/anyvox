import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import "./panel-button.css";

interface FloatButtonProps {
  /** What floats, for a screen reader and on hover. */
  label: string;
  floating: boolean;
  toggle: () => Promise<void>;
}

/** Puts a part of the text panel in its own floating window, or closes it. */
export function FloatButton({ label, floating, toggle }: FloatButtonProps) {
  const setError = useEngine((s) => s.setError);
  return (
    <button
      type="button"
      className="bouton-volet"
      aria-label={label}
      aria-pressed={floating}
      title={label}
      onClick={() => toggle().catch((e: unknown) => setError(errorCode(e)))}
    >
      <Icon name="float" />
    </button>
  );
}
