import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { Direction, ErrorCode } from "../../ipc/types";
import { playVoicePreview, stopVoicePreview } from "../../ipc/voices";

interface Playing {
  direction: Direction;
  voice: string;
}

export interface VoicePreview {
  isPlaying: (direction: Direction, voice: string) => boolean;
  /** Plays a voice, or stops it when it is the one playing. */
  toggle: (direction: Direction, voice: string) => void;
  error: ErrorCode | null;
  clearError: () => void;
}

/** The voice being listened to, one at a time; stops with the section. */
export function useVoicePreview(): VoicePreview {
  const [playing, setPlaying] = useState<Playing | null>(null);
  const [error, setError] = useState<ErrorCode | null>(null);
  // Turn of the latest press: the end of an earlier preview is ignored.
  const turn = useRef(0);
  const active = useRef(false);

  const stop = useCallback(() => {
    turn.current += 1;
    setPlaying(null);
    if (!active.current) return;
    active.current = false;
    // A preview that cannot be stopped ends by itself.
    stopVoicePreview().catch(() => {});
  }, []);

  const isPlaying = (direction: Direction, voice: string) =>
    playing?.direction === direction && playing.voice === voice;

  const toggle = (direction: Direction, voice: string) => {
    setError(null);
    if (isPlaying(direction, voice)) {
      stop();
      return;
    }
    turn.current += 1;
    const mine = turn.current;
    active.current = true;
    setPlaying({ direction, voice });
    const over = (code: ErrorCode | null) => {
      if (turn.current !== mine) return;
      active.current = false;
      setPlaying(null);
      setError(code);
    };
    playVoicePreview(direction, voice).then(
      () => over(null),
      (e: unknown) => over(errorCode(e)),
    );
  };

  useEffect(() => stop, [stop]);

  return { isPlaying, toggle, error, clearError: () => setError(null) };
}
