import { create } from "zustand";
import { onEngineEvent, onText } from "../ipc/events";
import { textLines } from "../ipc/text";
import type { TextLine } from "../ipc/types";

/** Lines kept on screen (as many as Rust keeps). */
const MAX_LINES = 200;

const size = (line: TextLine) => line.translated.length + line.spoken.length;

/** Adds `line`, or grows the one of the same id: a line never shrinks. */
export function mergeLine(lines: readonly TextLine[], line: TextLine): TextLine[] {
  const at = lines.findIndex((l) => l.id === line.id);
  if (at >= 0) {
    const known = lines[at];
    if (known && size(known) > size(line)) return [...lines];
    return lines.map((l) => (l.id === line.id ? line : l));
  }
  return [...lines, line].sort((a, b) => a.id - b.id).slice(-MAX_LINES);
}

export interface TextStore {
  lines: TextLine[];
  /** Listens to the text, then reads the lines so far. Returns the cleanup. */
  connect: () => () => void;
}

/** Text of the conversation, held only while the panel or the band shows. */
export const useText = create<TextStore>((set) => ({
  lines: [],
  connect: () => {
    let stopped = false;
    // Raised when translation starts again: lines read before are over.
    let run = 0;
    const stops: (() => void)[] = [];
    set({ lines: [] });

    const add = (line: TextLine) => set((s) => ({ lines: mergeLine(s.lines, line) }));
    const read = async () => {
      const asked = run;
      const lines = (await textLines()) ?? [];
      if (!stopped && asked === run) lines.forEach(add);
    };
    // Listen first, so nothing said after the reading is missed.
    void Promise.all([
      onText(add),
      onEngineEvent((event) => {
        if (event.type !== "translationEnabledChanged" || !event.data) return;
        run += 1;
        set({ lines: [] });
      }),
    ])
      .then((listening) => {
        if (stopped) listening.forEach((stop) => stop?.());
        else stops.push(...listening);
      })
      .then(read)
      .catch(() => {});
    return () => {
      stopped = true;
      stops.forEach((stop) => stop?.());
      set({ lines: [] });
    };
  },
}));
