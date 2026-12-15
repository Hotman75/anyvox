import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Segmented } from "../../components/ui/Segmented";
import type { VoiceInfo } from "../../ipc/voices";
import { favoriteEntries } from "../../lib/favoriteVoices";
import { languageName } from "../../lib/languages";
import { voicesFor } from "../../lib/voiceLanguage";
import {
  ANY_GENDER,
  chosenFirst,
  gendersOf,
  MAX_SHOWN,
  namedGender,
  searchVoices,
  type VoiceEntry,
  voiceEntries,
} from "../../lib/voices";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { PreviewPhase } from "./useVoicePreview";
import { VoiceLine } from "./VoiceLine";

interface VoiceMenuProps {
  id: string;
  label: string;
  /** `null` while loading. */
  voices: VoiceInfo[] | null;
  /** Language the voice will speak; `null` before it is chosen. */
  language: string | null;
  selected: string | null;
  favorites: FavoriteVoices;
  /** The search field takes the focus: the user asked for the list. */
  takeFocus: boolean;
  phaseOf: (voice: string) => PreviewPhase | null;
  onPreview: (voice: string) => void;
  /** The voice under way has no line any more. */
  onHidden: () => void;
  onChoose: (voice: string) => void;
}

/**
 * Searchable list of the voices made for a language (of every voice when
 * there is none), with a filter by gender. Until something is searched,
 * the favorites come first, then every voice (favorites included), the
 * chosen one at their head. The up and down arrows move
 * between the search field and the lines.
 */
export function VoiceMenu({
  id,
  label,
  voices,
  language,
  selected,
  favorites,
  takeFocus,
  phaseOf,
  onPreview,
  onHidden,
  onChoose,
}: VoiceMenuProps) {
  const { t, i18n } = useTranslation();
  const [query, setQuery] = useState("");
  const [askedGender, setGender] = useState(ANY_GENDER);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const starred = useRef(false);

  useEffect(() => {
    if (takeFocus) input.current?.focus();
  }, [takeFocus]);
  // The section scrolls to show the whole list, once it has its height.
  // Braces matter: recent WebViews answer a promise, which React would take
  // for a cleanup function and fail on when the list closes.
  useEffect(() => {
    root.current?.scrollIntoView?.({ block: "nearest" });
  }, [voices]);

  const offered = useMemo(
    () => voicesFor(voices ?? [], language, selected),
    [voices, language, selected],
  );
  const entries = useMemo(
    () => voiceEntries(offered.voices, i18n.language),
    [offered, i18n.language],
  );
  const genders = useMemo(() => gendersOf(entries), [entries]);
  // The voices of another language may lack it.
  const gender = genders.includes(askedGender) ? askedGender : ANY_GENDER;
  const searching = query.trim() !== "";
  const matches = useMemo(() => {
    const found = searchVoices(entries, query, gender);
    return searching ? found : chosenFirst(found, selected);
  }, [entries, query, searching, gender, selected]);
  const favoriteLines = useMemo(
    () => (searching ? [] : favoriteEntries(matches, favorites.favorites)),
    [searching, matches, favorites.favorites],
  );

  // The line of the pressed star may have gone with it.
  useEffect(() => {
    if (starred.current && !root.current?.contains(document.activeElement)) {
      input.current?.focus({ preventScroll: true });
    }
    starred.current = false;
  }, [favorites.favorites]);

  const shown = matches.slice(0, MAX_SHOWN);
  const underWay = voices?.find(({ name }) => phaseOf(name) !== null);
  const hidden = underWay !== undefined && ![...favoriteLines, ...shown].some(({ voice }) => voice === underWay);
  useEffect(() => {
    if (hidden) onHidden();
  }, [hidden, onHidden]);

  const genderText = (value: string) => {
    const named = namedGender(value);
    return named ? t(`voices.gender.${named}`) : value;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    // The gender filter already moved on its own arrows.
    if (e.defaultPrevented || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;
    e.preventDefault();
    const lines = [...(list.current?.querySelectorAll<HTMLElement>(".voix-choix") ?? [])];
    const line = document.activeElement?.closest("li") ?? null;
    const at = line ? lines.findIndex((button) => line.contains(button)) : -1;
    if (e.key === "ArrowDown") lines[at + 1]?.focus();
    else (lines[at - 1] ?? input.current)?.focus();
  };

  const status = (text: string) => (
    <p className="empty" role="status">
      {text}
    </p>
  );

  const line = (entry: VoiceEntry) => {
    const { name } = entry.voice;
    return (
      <VoiceLine
        key={name}
        entry={entry}
        genderText={entry.gender ? genderText(entry.gender) : null}
        selected={name === selected}
        favorite={favorites.favorites.includes(name)}
        phase={phaseOf(name)}
        onPreview={() => onPreview(name)}
        onToggleFavorite={() => {
          starred.current = favorites.toggle(name);
        }}
        onChoose={() => onChoose(name)}
      />
    );
  };

  return (
    <div
      className="menu voix-menu"
      id={id}
      role="dialog"
      aria-label={label}
      ref={root}
      onKeyDown={onKeyDown}
    >
      <label className="search">
        <Icon name="search" />
        <input
          ref={input}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label={t("voices.search")}
          placeholder={t("voices.search")}
        />
      </label>
      {genders.length > 1 && (
        <Segmented
          role="radiogroup"
          className="genres"
          label={t("voices.genderFilter")}
          value={gender}
          onChange={setGender}
          options={[
            { value: ANY_GENDER, label: t("voices.anyGender") },
            ...genders.map((value) => ({ value, label: genderText(value) })),
          ]}
        />
      )}
      {offered.otherLanguages &&
        language !== null &&
        status(t("voices.otherLanguages", { language: languageName(language, i18n.language) }))}
      {voices === null && status(t("voices.loading"))}
      {voices !== null && matches.length === 0 && status(t("voices.noMatch"))}
      {matches.length > 0 && (
        <div className="list" ref={list}>
          {favoriteLines.length > 0 && (
            <>
              <h4 id={`${id}-favorites`}>{t("voices.favorites")}</h4>
              <ul aria-labelledby={`${id}-favorites`}>{favoriteLines.map(line)}</ul>
              <h4 id={`${id}-all`}>{t("voices.all")}</h4>
            </>
          )}
          <ul aria-labelledby={favoriteLines.length > 0 ? `${id}-all` : undefined}>
            {shown.map(line)}
          </ul>
        </div>
      )}
      {matches.length > MAX_SHOWN &&
        status(t("voices.refine", { shown: MAX_SHOWN, total: matches.length }))}
    </div>
  );
}
