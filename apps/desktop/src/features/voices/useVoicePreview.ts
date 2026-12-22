import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { Direction, ErrorCode } from "../../ipc/types";
import { playVoicePreview, stopVoicePreview } from "../../ipc/voices";

/** Sentence asked of the service, then heard. */
export type PreviewPhase = "preparing" | "playing";

interface Preview {
  /** Whose voice is listened to: each says its own language. */
  direction: Direction;
  voice: string;
  phase: PreviewPhase;
}

export interface VoicePreview {
  /** Where the preview of a direction's voice stands; `null` when not under way. */
  phaseOf: (direction: Direction, voice: string) => PreviewPhase | null;
  /** Plays a direction's voice, or stops it when it is the one under way. */
  toggle: (direction: Direction, voice: string) => void;
  /**
   * Stops the preview under way for `direction`, unless it is of the voice
   * `kept`.
   */
  stopOthers: (direction: Direction, kept: string | null) => void;
  error: ErrorCode | null;
  clearError: () => void;
}

/**
 * The voice being listened to, one at a time for both directions; stops
 * with the section.
 */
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
    (direction: Direction, kept: string | null) => {
      const { current } = latest;
      if (current?.direction === direction && current.voice !== kept) stop();
    },
    [stop],
  );

  const phaseOf = useCallback(
    (direction: Direction, voice: string) =>
      preview?.direction === direction && preview.voice === voice ? preview.phase : null,
    [preview],
  );

  const toggle = useCallback((direction: Direction, voice: string) => {
    setError(null);
    const { current } = latest;
    if (current?.direction === direction && current.voice === voice) {
      stop();
      return;
    }
    turn.current += 1;
    const mine = turn.current;
    show({ direction, voice, phase: "preparing" });
    const started = () => {
      if (turn.current === mine) show({ direction, voice, phase: "playing" });
    };
    const over = (code: ErrorCode | null) => {
      if (turn.current !== mine) return;
      // The news of the start may still be on its way.
      turn.current += 1;
      show(null);
      setError(code);
    };
    playVoicePreview(voice, started, direction).then(
      () => over(null),
      (e: unknown) => over(errorCode(e)),
    );
  }, [show, stop]);

  useEffect(() => stop, [stop]);

  return { phaseOf, toggle, stopOthers, error, clearError: () => setError(null) };
}
