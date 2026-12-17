import { type FocusEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { useDismiss } from "../../components/ui/useDismiss";
import { errorCode } from "../../ipc/errors";
import { setLanguages } from "../../ipc/settings";
import type { LanguagePair } from "../../ipc/types";
import { languageNameInSentence, languageOptions, supportedCode } from "../../lib/languages";
import { useEngine } from "../../state/engine";
import { useLanguageCatalog } from "../../state/languageCatalog";
import { LanguageButton } from "./LanguageButton";
import { LanguageChangeConfirm } from "./LanguageChangeConfirm";
import { LanguageMenu } from "./LanguageMenu";
import { LANGUAGE_ROLES, type LanguageRoles } from "./languageRoles";
import { useFavoriteLanguages } from "./useFavoriteLanguages";
import "./languages.css";

type Side = "mine" | "theirs";

interface LanguagePickerProps {
  pair: LanguagePair | null;
  recent: string[];
  /**
   * Saved favorite languages, listed first in the menus. Required: a star
   * toggled over a missing list would replace the saved one.
   */
  favorites: string[];
  /** Incremented to open the other person's language menu from outside. */
  openTheirs?: number;
  /**
   * Translating: a new pair is shown at once but sent only once confirmed
   * (the session restarts with it).
   */
  confirmChanges?: boolean;
  /** Labels and order of the languages: a pair, or one mode's direction. */
  roles?: LanguageRoles;
}

/** A change shown and waiting for the user's confirmation. */
interface Pending {
  next: LanguagePair;
  before: Partial<LanguagePair> | null;
  /** The language that changes, named in the question. */
  code: string;
  /** Where the focus goes back on cancel. */
  side: Side | "swap";
}

/**
 * "My language ⇄ the other person's language". While translating, a change
 * asks first (`confirmChanges`): the engine switches through a new session.
 * `roles` tells which one is heard and which one is produced instead.
 */
export function LanguagePicker({
  pair,
  recent,
  favorites: savedFavorites,
  openTheirs = 0,
  confirmChanges = false,
  roles = "pair",
}: LanguagePickerProps) {
  const { t, i18n } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const reportFavorite = useCallback((e: unknown) => setError(errorCode(e)), [setError]);
  const { favorites, toggle: toggleFavorite } = useFavoriteLanguages(savedFavorites, reportFavorite);
  const [open, setOpen] = useState<Side | null>(null);
  // What the user chose and the engine has not shown back yet: the first
  // language of a new pair, or a pair on its way. Shown over `pair`, so a
  // choice never flicks back to "Choose" or to the old language.
  const [chosen, setChosen] = useState<Partial<LanguagePair> | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const buttons = useRef<Record<Side, HTMLButtonElement | null>>({ mine: null, theirs: null });
  const swapButton = useRef<HTMLButtonElement>(null);
  const catalog = useLanguageCatalog();
  const options = useMemo(() => languageOptions(i18n.language, catalog), [i18n.language, catalog]);
  const current: Partial<LanguagePair> = chosen ?? pair ?? {};

  useEffect(() => {
    if (openTheirs > 0) setOpen("theirs");
  }, [openTheirs]);

  // The engine's pair changed: it now tells what to show.
  useEffect(() => {
    setChosen((c) => (c && c.mine !== undefined && c.theirs !== undefined ? null : c));
  }, [pair?.mine, pair?.theirs]);

  const closeMenu = (side: Side) => {
    setOpen(null);
    buttons.current[side]?.focus();
  };

  // A press elsewhere closes the menu; Escape too, focus back on its button.
  useDismiss(
    open !== null,
    (target) => root.current?.contains(target) ?? false,
    (reason) => {
      if (reason === "escape" && open) closeMenu(open);
      else setOpen(null);
    },
  );

  const send = (next: LanguagePair, before: Partial<LanguagePair> | null) => {
    setChosen(next);
    setLanguages(next).catch((e: unknown) => {
      setChosen(before);
      setError(errorCode(e));
    });
  };

  // A whole pair: sent at once, or shown and asked about while translating.
  const apply = (next: LanguagePair, code: string, side: Side | "swap") => {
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

  const choose = (side: Side, code: string) => {
    closeMenu(side);
    const next = { ...current, [side]: code };
    if (next.mine && next.theirs) apply({ mine: next.mine, theirs: next.theirs }, code, side);
    else setChosen(next);
  };

  const swap = () => {
    if (current.mine && current.theirs)
      apply({ mine: current.theirs, theirs: current.mine }, current.mine, "swap");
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
  };

  const cancel = () => {
    if (!pending) return;
    setPending(null);
    setChosen(pending.before);
    (pending.side === "swap" ? swapButton.current : buttons.current[pending.side])?.focus();
  };

  // The menu closes when the focus leaves the picker (Tab, a click elsewhere).
  const onBlur = (e: FocusEvent) => {
    if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(null);
  };

  const { order, labels } = LANGUAGE_ROLES[roles];
  const field = (side: Side) => (
    <LanguageButton
      key={side}
      idPrefix={`lang-${side}`}
      label={t(labels[side])}
      code={current[side] ?? null}
      options={options}
      open={open === side}
      buttonRef={(el) => {
        buttons.current[side] = el;
      }}
      onClick={() => setOpen(open === side ? null : side)}
    />
  );

  const canonical = (code: string | undefined) =>
    code === undefined ? undefined : (supportedCode(code, catalog) ?? code);
  const mine = canonical(current.mine);
  const theirs = canonical(current.theirs);
  const same = mine !== undefined && mine === theirs;
  const canSwap = mine !== undefined && theirs !== undefined && !same;

  return (
    <>
      <div className="langs" ref={root} onBlur={onBlur}>
        {field(order[0])}
        <button
          ref={swapButton}
          type="button"
          className={roles === "pair" ? "swap" : "swap sens"}
          aria-label={t("languages.swap")}
          title={t("languages.swap")}
          disabled={!canSwap}
          onClick={swap}
        >
          {/* One way: an arrow tells it, the swap shows under the pointer. */}
          {roles !== "pair" && <Icon name="arrow" className="sens-fl" />}
          <Icon name="swap" className="sens-inv" />
        </button>
        {field(order[1])}
        {open && (
          <LanguageMenu
            id={`lang-${open}-list`}
            label={t(labels[open])}
            options={options}
            recent={recent}
            favorites={favorites}
            onToggleFavorite={toggleFavorite}
            selected={canonical(current[open]) ?? null}
            onChoose={(code) => choose(open, code)}
            onClose={() => closeMenu(open)}
          />
        )}
      </div>
      {pending && (
        <LanguageChangeConfirm
          language={languageNameInSentence(pending.code, i18n.language)}
          onConfirm={confirm}
          onCancel={cancel}
        />
      )}
    </>
  );
}
