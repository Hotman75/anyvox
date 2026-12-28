import { useEffect, useId, useState, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import type { LanguagePair } from "../../ipc/types";
import { languageBadge } from "../../lib/languages";
import { CopyButton } from "./CopyButton";
import { TypedTranslator } from "./translator";
import "./typed-text.css";

/** Longest text the engine takes, in characters. */
const MAX_CHARS = 500;

/**
 * A word or a sentence typed by the user, translated into the other person's
 * language while they type. Works without any voice translation running.
 */
export function TypedText({ languages }: { languages: LanguagePair | null }) {
  const { t } = useTranslation();
  const [translator] = useState(() => new TypedTranslator());
  const { text, translation, pending, error } = useSyncExternalStore(
    translator.subscribe,
    translator.current,
  );
  const id = useId();
  const pair = languages ? `${languages.mine}>${languages.theirs}` : "";
  useEffect(() => translator.setLanguages(pair), [translator, pair]);

  return (
    <section className="saisie">
      <label htmlFor={id}>{t("typed.label")}</label>
      <div className="saisie-carte">
        <div className="saisie-ligne">
          {languages && <span className="code">{languageBadge(languages.mine)}</span>}
          <textarea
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
              translator.submit();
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
            aria-busy={pending}
          >
            {translation || (pending && !error ? "…" : "")}
          </output>
          {translation && !pending && <CopyButton text={translation} />}
        </div>
      </div>
      {error && (
        <p className="saisie-erreur" role="status">
          {t(`errors.${error}`)}
        </p>
      )}
    </section>
  );
}
