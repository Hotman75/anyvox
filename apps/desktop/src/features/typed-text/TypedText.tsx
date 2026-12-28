import { useEffect, useId, useRef, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import type { ErrorCode, KeySlot, LanguagePair } from "../../ipc/types";
import { languageBadge } from "../../lib/languages";
import { CopyButton } from "./CopyButton";
import type { TypedTranslator } from "./translator";
import { typedTranslator } from "./typedTranslator";
import "./typed-text.css";

/** Longest text the engine takes, in characters. */
const MAX_CHARS = 500;

interface TypedTextProps {
  languages: LanguagePair | null;
  activeKey: KeySlot;
  translator?: TypedTranslator;
  /** Ready to type at once, and each time its window comes back. */
  autoFocus?: boolean;
  /** Error to say when the translation itself has none. */
  notice?: ErrorCode | null;
}

/**
 * A word or a sentence typed by the user, translated into the other person's
 * language while they type. Works without any voice translation running.
 */
export function TypedText({
  languages,
  activeKey,
  translator = typedTranslator,
  autoFocus = false,
  notice = null,
}: TypedTextProps) {
  const { t } = useTranslation();
  const { text, translation, pending, error, asked } = useSyncExternalStore(
    translator.subscribe,
    translator.current,
  );
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const pair = languages ? `${languages.mine}>${languages.theirs}` : "";
  useEffect(() => translator.setLanguages(pair), [translator, pair]);
  useEffect(() => translator.setKey(activeKey), [translator, activeKey]);
  const ready = languages !== null;
  useEffect(() => {
    if (!autoFocus || !ready) return;
    const focus = () => field.current?.focus();
    focus();
    window.addEventListener("focus", focus);
    return () => window.removeEventListener("focus", focus);
  }, [autoFocus, ready]);

  return (
    <section className="saisie">
      <label htmlFor={id}>{t("typed.label")}</label>
      <div className="saisie-carte">
        <div className="saisie-ligne">
          {languages && <span className="code">{languageBadge(languages.mine)}</span>}
          <textarea
            ref={field}
            id={id}
            rows={1}
            dir="auto"
            lang={languages?.mine}
            maxLength={MAX_CHARS}
            value={text}
            disabled={!languages}
            placeholder={t(languages ? "typed.placeholder" : "typed.noLanguages")}
            onChange={(e) => translator.type(e.target.value)}
            onKeyDown={(e) => {
              // Enter also ends the composition of a Japanese or Chinese word.
              if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing) return;
              e.preventDefault();
              if (!e.repeat) translator.submit();
            }}
          />
        </div>
        <div className="saisie-ligne traduite">
          {languages && <span className="code">{languageBadge(languages.theirs)}</span>}
          <output
            htmlFor={id}
            dir="auto"
            lang={languages?.theirs}
            className={pending ? "attente" : undefined}
            // Read aloud when asked for, not at each pause: that would cover
            // the call.
            aria-live={asked ? "polite" : "off"}
            aria-busy={pending}
          >
            {translation || (pending && !error ? "…" : "")}
          </output>
          {translation && !pending && <CopyButton text={translation} />}
        </div>
      </div>
      <p className="saisie-erreur" role="status">
        {(error ?? notice) &&
          t(`errors.${error ?? notice}`, { defaultValue: t("errors.unknown") })}
      </p>
    </section>
  );
}
