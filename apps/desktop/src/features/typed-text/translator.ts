import { errorCode } from "../../ipc/errors";
import { translateTypedText } from "../../ipc/text";
import type { ErrorCode, TypedTranslation } from "../../ipc/types";
import { Pace } from "./pace";

/** A pause this long in the typing translates the text. */
export const PAUSE_MS = 300;
/** Wait after a used up quota, when the service gives no delay. */
export const QUOTA_WAIT_MS = 30_000;
/** Translations kept in memory, for a text typed again. */
const KEPT = 50;

/** What the field shows. */
export interface TypedState {
  text: string;
  translation: string;
  /** The translation is not (yet) the one of the text. */
  pending: boolean;
  error: ErrorCode | null;
}

const EMPTY: TypedState = { text: "", translation: "", pending: false, error: null };

/**
 * Translates a text while it is typed: after a pause or at once with Enter,
 * one request at a time, never the same text twice. An answer the typing
 * overtook is not shown. Everything stays in memory.
 */
export class TypedTranslator {
  private state = EMPTY;
  private readonly listeners = new Set<() => void>();
  private readonly known = new Map<string, string>();
  private readonly pace = new Pace();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private busy = false;
  private urgent = false;
  private blockedUntil = 0;
  private languages = "";

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
      // Nobody reads it any more: nothing else is sent.
      if (this.listeners.size === 0) clearTimeout(this.timer);
    };
  };

  readonly current = () => this.state;

  /** The user typed. */
  type(text: string): void {
    const same = text.trim() === this.state.text.trim();
    this.set({ text });
    if (!same) this.changed(PAUSE_MS);
  }

  /** The user asked for it now. */
  submit(): void {
    if (!this.state.pending && !this.state.error) return;
    this.urgent = true;
    this.set({ pending: true });
    this.schedule(0);
  }

  /** The languages of the conversation: others make every answer obsolete. */
  setLanguages(languages: string): void {
    if (languages === this.languages) return;
    this.languages = languages;
    this.known.clear();
    this.set({ translation: "" });
    this.changed(PAUSE_MS);
  }

  private changed(delay: number): void {
    const text = this.state.text.trim();
    const known = this.known.get(text);
    this.urgent = false;
    clearTimeout(this.timer);
    if (!text || !this.languages) {
      this.set({ translation: "", pending: false, error: null });
    } else if (known !== undefined) {
      this.set({ translation: known, pending: false, error: null });
    } else {
      this.set({ pending: true });
      this.schedule(delay);
    }
  }

  private schedule(delay: number): void {
    clearTimeout(this.timer);
    // The answer on its way calls back here; nobody reads a closed field.
    if (this.busy || this.listeners.size === 0) return;
    const blocked = this.blockedUntil - Date.now();
    const paced = this.urgent ? 0 : this.pace.wait();
    this.timer = setTimeout(() => void this.send(), Math.max(delay, blocked, paced));
  }

  private async send(): Promise<void> {
    const { languages } = this;
    const text = this.state.text.trim();
    this.busy = true;
    this.urgent = false;
    this.pace.spend();
    const answer = await translateTypedText(text).catch(
      (error): TypedTranslation => ({
        status: "refused",
        code: errorCode(error),
        retryAfterMs: null,
      }),
    );
    this.busy = false;
    const sameLanguages = languages === this.languages;
    if (answer.status === "translated" && sameLanguages) this.keep(text, answer.text);
    const retry = answer.status === "refused" ? retryDelay(answer) : null;
    if (retry !== null) this.blockedUntil = Date.now() + retry;

    if (!this.state.pending) return;
    if (!sameLanguages || text !== this.state.text.trim()) {
      if (retry !== null && answer.status === "refused") this.set({ error: answer.code });
      this.schedule(this.urgent ? 0 : PAUSE_MS);
    } else if (answer.status === "translated") {
      this.set({ translation: answer.text, pending: false, error: null });
    } else {
      this.set({ error: answer.code, translation: "", pending: retry !== null });
      if (retry !== null) this.schedule(retry);
    }
  }

  private keep(text: string, translation: string): void {
    this.known.set(text, translation);
    const oldest = this.known.keys().next();
    if (this.known.size > KEPT && !oldest.done) this.known.delete(oldest.value);
  }

  private set(change: Partial<TypedState>): void {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }
}

/** How long to wait before trying again on its own, or null: not at all. */
function retryDelay(answer: Extract<TypedTranslation, { status: "refused" }>): number | null {
  if (answer.retryAfterMs !== null) return answer.retryAfterMs;
  return answer.code === "quota_exceeded" ? QUOTA_WAIT_MS : null;
}
