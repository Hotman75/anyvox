import { type ReactNode, type Ref, useCallback, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { setLanguages } from "../../ipc/settings";
import type { Settings } from "../../ipc/types";
import { languageOptions, supportedCode } from "../../lib/languages";
import type { LanguageCatalog } from "../../lib/languageCatalog";
import { useLanguageCatalog } from "../../state/languageCatalog";
import { useFavoriteLanguages } from "../languages/useFavoriteLanguages";
import { SameLanguageNote } from "../same-language/SameLanguageNote";
import { LanguageField } from "./LanguageField";
import { MISSING_ID, StepFooter } from "./StepFooter";
import { suggestMyLanguage, suggestTheirLanguage, systemLanguages } from "./suggestLanguages";
import type { Attempt } from "./useStepAction";

const SUGGESTED_ID = "onb-mine-suggested";

interface LanguagesStepProps {
  settings: Settings;
  headingRef: Ref<HTMLHeadingElement>;
  attempt: Attempt;
  /** Error of the last command, shown above the buttons. */
  alert: ReactNode;
  onLater?: () => void;
  onBack: () => void;
  onNext: () => void;
}

interface Choice {
  mine: string | null;
  theirs: string | null;
  /** "My language" is still the one suggested from Windows. */
  suggested: boolean;
}

/** Saved languages if any; otherwise suggested ones (never twice the same). */
function proposal(settings: Settings, catalog: LanguageCatalog): Choice {
  const saved = settings.languages;
  if (saved) {
    return {
      mine: supportedCode(saved.mine, catalog) ?? saved.mine,
      theirs: supportedCode(saved.theirs, catalog) ?? saved.theirs,
      suggested: false,
    };
  }
  const mine = suggestMyLanguage(systemLanguages(), catalog);
  return {
    mine,
    theirs: suggestTheirLanguage(settings.recentLanguages, mine, catalog),
    suggested: mine !== null,
  };
}

/**
 * Step 1: my language (suggested from Windows) and the other person's. The
 * pair is saved on "Continue" (or "Later"), as "try my voice" needs it next.
 */
export function LanguagesStep({
  settings,
  headingRef,
  attempt,
  alert,
  onLater,
  onBack,
  onNext,
}: LanguagesStepProps) {
  const { t, i18n } = useTranslation();
  const catalog = useLanguageCatalog();
  const options = useMemo(() => languageOptions(i18n.language, catalog), [i18n.language, catalog]);
  // Until the user picks a language, the proposal follows the catalog: the
  // shell may adopt a newer one after the step is shown.
  const proposed = useMemo(() => proposal(settings, catalog), [settings, catalog]);
  const [chosen, setChosen] = useState<Choice | null>(null);
  const choice = chosen ?? proposed;
  // A refused star is told like the step's other commands.
  const reportFavorite = useCallback((e: unknown) => attempt(Promise.reject(e)), [attempt]);
  const { favorites, toggle: toggleFavorite } = useFavoriteLanguages(
    settings.favoriteLanguages,
    reportFavorite,
  );
  const { mine, theirs } = choice;

  let missing: string | null = null;
  if (!mine && !theirs) missing = t("onboarding.languages.missingBoth");
  else if (!mine) missing = t("onboarding.languages.missingMine");
  else if (!theirs) missing = t("onboarding.languages.missingTheirs");

  /** Saves a complete pair if it changed, then goes on. */
  const leave = (then: () => void) => {
    const saved = settings.languages;
    if (!mine || !theirs || (saved?.mine === mine && saved.theirs === theirs)) then();
    else attempt(setLanguages({ mine, theirs }), then);
  };

  return (
    <section className="onb-page" aria-labelledby="onb-languages-title">
      <div className="onb-defile">
        <h2 id="onb-languages-title" ref={headingRef} tabIndex={-1}>
          {t("onboarding.languages.title")}
        </h2>
        <p className="onb-intro">{t("onboarding.languages.intro")}</p>
        <LanguageField
          idPrefix="onb-mine"
          label={t("languages.mine")}
          code={mine}
          options={options}
          recent={settings.recentLanguages}
          favorites={favorites}
          onToggleFavorite={toggleFavorite}
          describedBy={choice.suggested ? SUGGESTED_ID : undefined}
          onChoose={(code) => setChosen({ ...choice, mine: code, suggested: false })}
        >
          {choice.suggested && (
            <span className="onb-hint" id={SUGGESTED_ID}>
              <Icon name="check" />
              {t("onboarding.languages.suggested")}
            </span>
          )}
        </LanguageField>
        <LanguageField
          idPrefix="onb-theirs"
          label={t("languages.theirs")}
          code={theirs}
          options={options}
          recent={settings.recentLanguages}
          favorites={favorites}
          onToggleFavorite={toggleFavorite}
          onChoose={(code) => setChosen({ ...choice, theirs: code })}
        />
        {mine !== null && mine === theirs && <SameLanguageNote />}
      </div>
      <StepFooter
        onBack={onBack}
        onLater={onLater && (() => leave(onLater))}
        missing={missing}
        alert={alert}
      >
        <button
          type="button"
          className="btn"
          disabled={missing !== null}
          aria-describedby={missing ? MISSING_ID : undefined}
          onClick={() => leave(onNext)}
        >
          {t("onboarding.actions.next")}
        </button>
      </StepFooter>
    </section>
  );
}
