import { useCallback, useEffect, useState } from "react";
import { errorCode } from "../../ipc/errors";
import type { ErrorCode, KeySlot } from "../../ipc/types";
import { type VoiceInfo, voiceList } from "../../ipc/voices";

export interface VoiceListState {
  /** `null` until loaded. */
  voices: VoiceInfo[] | null;
  error: ErrorCode | null;
  retry: () => void;
}

/**
 * The voices `activeKey` gives access to, asked for when the section opens
 * and again when the key changes (the shell keeps them in memory). Nothing
 * is asked for without a key.
 */
export function useVoiceList(hasKey: boolean, activeKey: KeySlot): VoiceListState {
  const [voices, setVoices] = useState<VoiceInfo[] | null>(null);
  const [error, setError] = useState<ErrorCode | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    setVoices(null);
    setError(null);
    if (!hasKey) return;
    let current = true;
    voiceList().then(
      (list) => {
        if (current) setVoices(list);
      },
      (e: unknown) => {
        if (current) setError(errorCode(e));
      },
    );
    return () => {
      current = false;
    };
  }, [hasKey, activeKey, attempt]);

  const retry = useCallback(() => setAttempt((n) => n + 1), []);
  return { voices, error, retry };
}
