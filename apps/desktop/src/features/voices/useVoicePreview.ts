import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode } from "../../ipc/types";
import { playVoicePreview, stopVoicePreview } from "../../ipc/voices";
import { directionOf, type VoiceSlot } from "./voiceSlot";

/** Sentence asked of the service, then heard. */
export type PreviewPhase = "preparing" | "playing";

interface Preview {
  slot: VoiceSlot;
  voice: string;
  phase: PreviewPhase;
}

export interface VoicePreview {
  /** Where the preview of a voice stands; `null` when not under way. */
  phaseOf: (slot: VoiceSlot, voice: string) => PreviewPhase | null;
  /** Plays a voice, or stops it when it is the one under way. */
  toggle: (slot: VoiceSlot, voice: string) => void;
  /** Stops the preview of `slot`, unless it is of the voice `kept`. */
  stopOthers: (slot: VoiceSlot, kept: string | null) => void;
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
    (slot: VoiceSlot, kept: string | null) => {
      const { current } = latest;
      if (current?.slot === slot && current.voice !== kept) stop();
    },
    [stop],
  );

  const phaseOf = (slot: VoiceSlot, voice: string) =>
    preview?.slot === slot && preview.voice === voice ? preview.phase : null;

  const toggle = (slot: VoiceSlot, voice: string) => {
    setError(null);
    const { current } = latest;
    if (current?.slot === slot && current.voice === voice) {
      stop();
      return;
    }
    turn.current += 1;
    const mine = turn.current;
    show({ slot, voice, phase: "preparing" });
    const started = () => {
      if (turn.current === mine) show({ slot, voice, phase: "playing" });
    };
    const over = (code: ErrorCode | null) => {
      if (turn.current !== mine) return;
      // The news of the start may still be on its way.
      turn.current += 1;
      show(null);
      setError(code);
    };
    playVoicePreview(directionOf(slot), voice, started).then(
      () => over(null),
      (e: unknown) => over(errorCode(e)),
    );
  };

  useEffect(() => stop, [stop]);

  return { phaseOf, toggle, stopOthers, error, clearError: () => setError(null) };
}
