import { type FocusEvent, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { errorCode } from "../../ipc/errors";
import { setLanguages } from "../../ipc/settings";
import type { LanguagePair } from "../../ipc/types";
import { languageOptions, supportedCode } from "../../lib/languages";
import { useEngine } from "../../state/engine";
import { useLanguageCatalog } from "../../state/languageCatalog";
import { LanguageButton } from "./LanguageButton";
import { LanguageMenu } from "./LanguageMenu";
import "./languages.css";

type Side = "mine" | "theirs";

interface LanguagePickerProps {
  pair: LanguagePair | null;
  recent: string[];
  /** Incremented to open the other person's language menu from outside. */
  openTheirs?: number;
}

/**
 * "My language ⇄ the other person's language". A change while translating
 * goes to the engine as is: it switches through a new session, without a gap.
 */
export function LanguagePicker({ pair, recent, openTheirs = 0 }: LanguagePickerProps) {
  const { t, i18n } = useTranslation();
  const setError = useEngine((s) => s.setError);
  const [open, setOpen] = useState<Side | null>(null);
  // What the user chose and the engine has not shown back yet: the first
  // language of a new pair, or a pair on its way. Shown over `pair`, so a
  // choice never flicks back to "Choose" or to the old language.
  const [chosen, setChosen] = useState<Partial<LanguagePair> | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const buttons = useRef<Record<Side, HTMLButtonElement | null>>({ mine: null, theirs: null });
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

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(null);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);

  const closeMenu = (side: Side) => {
    setOpen(null);
    buttons.current[side]?.focus();
  };

  const send = (next: LanguagePair, before: Partial<LanguagePair> | null) => {
    setChosen(next);
    setLanguages(next).catch((e: unknown) => {
      setChosen(before);
      setError(errorCode(e));
    });
  };

  const choose = (side: Side, code: string) => {
    closeMenu(side);
    const next = { ...current, [side]: code };
    if (next.mine && next.theirs) send({ mine: next.mine, theirs: next.theirs }, chosen);
    else setChosen(next);
  };

  const swap = () => {
    if (current.mine && current.theirs)
      send({ mine: current.theirs, theirs: current.mine }, chosen);
  };

  // The menu closes when the focus leaves the picker (Tab, a click elsewhere).
  const onBlur = (e: FocusEvent) => {
    if (!root.current?.contains(e.relatedTarget as Node | null)) setOpen(null);
  };

  const field = (side: Side, labelKey: string) => (
    <LanguageButton
      idPrefix={`lang-${side}`}
      label={t(labelKey)}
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
    <div className="langs" ref={root} onBlur={onBlur}>
      {field("mine", "languages.mine")}
      <button
        type="button"
        className="swap"
        aria-label={t("languages.swap")}
        title={t("languages.swap")}
        disabled={!canSwap}
        onClick={swap}
      >
        <Icon name="swap" />
      </button>
      {field("theirs", "languages.theirs")}
      {open && (
        <LanguageMenu
          id={`lang-${open}-list`}
          label={t(open === "mine" ? "languages.mine" : "languages.theirs")}
          options={options}
          recent={recent}
          selected={canonical(current[open]) ?? null}
          onChoose={(code) => choose(open, code)}
          onClose={() => closeMenu(open)}
        />
      )}
    </div>
  );
}
