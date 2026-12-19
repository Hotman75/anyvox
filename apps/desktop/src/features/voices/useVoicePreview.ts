import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode } from "../../ipc/types";
import { playVoicePreview, stopVoicePreview } from "../../ipc/voices";

/** Sentence asked of the service, then heard. */
export type PreviewPhase = "preparing" | "playing";

interface Preview {
  voice: string;
  phase: PreviewPhase;
}

export interface VoicePreview {
  /** Where the preview of a voice stands; `null` when not under way. */
  phaseOf: (voice: string) => PreviewPhase | null;
  /** Plays a voice, or stops it when it is the one under way. */
  toggle: (voice: string) => void;
  /** Stops the preview under way, unless it is of the voice `kept`. */
  stopOthers: (kept: string | null) => void;
  error: ErrorCode | null;
  clearError: () => void;
}

/** The voice being listened to, one at a time; stops with the section. */
export function useVoicePreview(): VoicePreview {
  const [preview, setPreview] = useState<Preview | null>(null);
  const [error, setError] = useState<ErrorCode | null>(null);
  // Turn of the latest press: news of an earlier preview is ignored.
  const turn = useRef(0);
  // Same as the state, known at once.
  const latest = useRef<Preview | null>(null);

  const show = useCallback((next: Preview | null) => {
    latest.current = next;
    setPreview(next);
  }, []);

  const stop = useCallback(() => {
    if (latest.current === null) return;
    turn.current += 1;
    show(null);
    // A preview that cannot be stopped ends by itself.
    stopVoicePreview().catch(() => {});
  }, [show]);

  const stopOthers = useCallback(
    (kept: string | null) => {
      const { current } = latest;
      if (current !== null && current.voice !== kept) stop();
    },
    [stop],
  );

  const phaseOf = (voice: string) =>
    preview?.voice === voice ? preview.phase : null;

  const toggle = (voice: string) => {
    setError(null);
    const { current } = latest;
    if (current?.voice === voice) {
      stop();
      return;
    }
    turn.current += 1;
    const mine = turn.current;
    show({ voice, phase: "preparing" });
    const started = () => {
      if (turn.current === mine) show({ voice, phase: "playing" });
    };
    const over = (code: ErrorCode | null) => {
      if (turn.current !== mine) return;
      // The news of the start may still be on its way.
      turn.current += 1;
      show(null);
      setError(code);
    };
    playVoicePreview(voice, started).then(
      () => over(null),
      (e: unknown) => over(errorCode(e)),
    );
  };

  useEffect(() => stop, [stop]);

  return { phaseOf, toggle, stopOthers, error, clearError: () => setError(null) };
}
