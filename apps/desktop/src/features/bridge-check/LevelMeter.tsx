import { useEffect, useRef } from "react";
import { onLevels } from "../../ipc/events";
import { setLevelsSubscribed } from "../../ipc/window";

/** Outbound input level, drawn outside React rendering (no re-render per frame). */
export function LevelMeter({ label }: { label: string }) {
  const bar = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    void onLevels((levels) => {
      if (bar.current) bar.current.style.width = `${Math.min(1, levels.outbound.inputPeak) * 100}%`;
    }).then((stop) => {
      if (stopped) stop();
      else unlisten = stop;
    });
    void setLevelsSubscribed(true);
    return () => {
      stopped = true;
      unlisten?.();
      void setLevelsSubscribed(false);
    };
  }, []);

  return (
    <div>
      <p className="mb-1 text-sm text-slate-400">{label}</p>
      <div className="h-3 w-full overflow-hidden rounded bg-slate-800" role="meter" aria-label={label}>
        <div ref={bar} className="h-full w-0 bg-sky-400" />
      </div>
    </div>
  );
}
