import { useCallback, useEffect, useRef, useState } from "react";
import { errorCode } from "../../ipc/errors";
import { setLanguages } from "../../ipc/settings";
import type { LanguagePair } from "../../ipc/types";
import { useEngine } from "../../state/engine";

export type Side = "mine" | "theirs";

/** A change shown and waiting for the user's confirmation. */
export interface PendingChange {
  next: LanguagePair;
  before: Partial<LanguagePair> | null;
  /** The language that changes, named in the question. */
  code: string;
  /** Where the focus goes back once answered. */
  side: Side;
}

export interface BubbleLanguages {
  /** Side whose menu is open. */
  open: Side | null;
  /** What to show: the user's choice not shown back by the engine yet, or the pair. */
  current: Partial<LanguagePair>;
  pending: PendingChange | null;
  /** Ref setter of each side's button (the focus goes back there). */
  buttonRef: (side: Side) => (el: HTMLButtonElement | null) => void;
  /** Whether `node` is a side's button (a click there is not "outside"). */
  isButton: (node: Node | null) => boolean;
  toggle: (side: Side) => void;
  /** Closes the menu; `refocus` puts the focus back on its button. */
  close: (refocus: boolean) => void;
  choose: (code: string) => void;
  confirm: () => void;
  cancel: () => void;
}

/**
 * Language choice of the bubble, as the main window's picker does it: a
 * choice shows at once; while translating (`confirmChanges`) it is sent
 * only once confirmed, as the session restarts with it.
 */
export function useBubbleLanguages(
  pair: LanguagePair | null,
  confirmChanges: boolean,
): BubbleLanguages {
  const setError = useEngine((s) => s.setError);
  const [open, setOpen] = useState<Side | null>(null);
  const [chosen, setChosen] = useState<Partial<LanguagePair> | null>(null);
  const [pending, setPending] = useState<PendingChange | null>(null);
  const buttons = useRef<Record<Side, HTMLButtonElement | null>>({
    mine: null,
    theirs: null,
  });
  const current: Partial<LanguagePair> = chosen ?? pair ?? {};

  // The engine's pair changed: it now tells what to show.
  useEffect(() => {
    setChosen((c) => (c && c.mine !== undefined && c.theirs !== undefined ? null : c));
  }, [pair?.mine, pair?.theirs]);

  const focus = (side: Side) => buttons.current[side]?.focus();

  const isButton = useCallback(
    (node: Node | null) =>
      node !== null &&
      (["mine", "theirs"] as const).some((side) => buttons.current[side]?.contains(node)),
    [],
  );

  const close = useCallback(
    (refocus: boolean) => {
      if (refocus && open) buttons.current[open]?.focus();
      setOpen(null);
    },
    [open],
  );

  const send = (next: LanguagePair, before: Partial<LanguagePair> | null) => {
    setChosen(next);
    setLanguages(next).catch((e: unknown) => {
      setChosen(before);
      setError(errorCode(e));
    });
  };

  const apply = (next: LanguagePair, code: string, side: Side) => {
    if (pair && next.mine === pair.mine && next.theirs === pair.theirs) {
      setChosen(null);
      setPending(null);
      return;
    }
    if (!confirmChanges) {
      send(next, chosen);
      return;
    }
    setPending({ next, before: pending ? pending.before : chosen, code, side });
    setChosen(next);
  };

  const choose = (code: string) => {
    if (!open) return;
    const side = open;
    setOpen(null);
    focus(side);
    const next = { ...current, [side]: code };
    if (next.mine && next.theirs) apply({ mine: next.mine, theirs: next.theirs }, code, side);
    else setChosen(next);
  };

  // Stopped meanwhile: no session to restart, the change goes as is (only
  // when translation stops, hence the single dependency).
  useEffect(() => {
    if (confirmChanges || !pending) return;
    setPending(null);
    send(pending.next, pending.before);
  }, [confirmChanges]);

  const confirm = () => {
    if (!pending) return;
    setPending(null);
    send(pending.next, pending.before);
    focus(pending.side);
  };

  const cancel = () => {
    if (!pending) return;
    setPending(null);
    setChosen(pending.before);
    focus(pending.side);
  };

  return {
    open,
    current,
    pending,
    buttonRef: (side) => (el) => {
      buttons.current[side] = el;
    },
    isButton,
    toggle: (side) => setOpen((o) => (o === side ? null : side)),
    close,
    choose,
    confirm,
    cancel,
  };
}
