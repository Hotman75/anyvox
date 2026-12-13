import { useTranslation } from "react-i18next";
import type { ListenView } from "../../lib/listenView";
import { LiveChips } from "../live-status/LiveChips";
import { LiveTimer } from "../live-status/LiveTimer";
import { PowerButton } from "../power/PowerButton";

interface ListenStartRowProps {
  view: ListenView;
  elapsedMs: number;
  onToggle: () => void;
}

/** Hint under "Start listening" when it cannot start yet. */
const WAITING: Partial<Record<ListenView["kind"], string>> = {
  needsLanguages: "listen.chooseLanguages",
  needsApp: "listen.chooseApp",
};

/** The start / stop button of the "listen" mode, with the time while on. */
export function ListenStartRow({ view, elapsedMs, onToggle }: ListenStartRowProps) {
  const { t } = useTranslation();
  const labels = { start: t("listen.start"), stop: t("listen.stop") };
  const on = view.kind === "live" || (view.kind === "impossible" && view.on);

  if (on) {
    return (
      <div className="startrow">
        <PowerButton compact on onToggle={onToggle} labels={labels} />
        <span className="tx">
          <LiveTimer elapsedMs={elapsedMs} />
          <small>{t("call.pressToStop")}</small>
        </span>
        {view.kind === "live" && <LiveChips connection={view.connection} />}
      </div>
    );
  }

  const ready = view.kind === "off";
  const waiting = WAITING[view.kind];
  return (
    <div className="startrow">
      <PowerButton compact on={false} onToggle={onToggle} disabled={!ready} labels={labels} />
      <span className="tx">
        <b>{labels.start}</b>
        <small>{t(waiting ?? "listen.startHint")}</small>
      </span>
    </div>
  );
}
