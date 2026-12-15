import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { VoiceInfo } from "../../ipc/voices";
import { favoriteEntries } from "../../lib/favoriteVoices";
import { gridTarget } from "../../lib/gridKeys";
import { languageName } from "../../lib/languages";
import { accentsOf, ANY_ACCENT, withAccent } from "../../lib/voiceAccents";
import { voicesFor } from "../../lib/voiceLanguage";
import {
  ANY_GENDER,
  chosenFirst,
  gendersOf,
  MAX_SHOWN,
  searchVoices,
  voiceEntries,
} from "../../lib/voices";
import type { FavoriteVoices } from "./useFavoriteVoices";
import type { PreviewPhase } from "./useVoicePreview";
import { VoiceFilters } from "./VoiceFilters";
import { VoiceGrid } from "./VoiceGrid";
import { CHOOSE } from "./VoiceLine";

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
 * there is none), with filters by gender and by accent. Until something is
 * searched, the favorites come first, then every voice (favorites
 * included), the chosen one at their head. The up and down arrows move
 * between the search field and the lines, left and right between the
 * buttons of a line.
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
  const [askedAccent, setAccent] = useState(ANY_ACCENT);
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
  const accents = useMemo(
    () => accentsOf(entries, language, i18n.language),
    [entries, language, i18n.language],
  );
  // Those of a language just left are gone; one alone has no filter.
  const accent =
    accents.length > 1 && accents.some(({ code }) => code === askedAccent)
      ? askedAccent
      : ANY_ACCENT;
  const searching = query.trim() !== "";
  const matches = useMemo(() => {
    const found = withAccent(searchVoices(entries, query, gender), accent);
    return searching ? found : chosenFirst(found, selected);
  }, [entries, query, searching, gender, accent, selected]);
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

  const onKeyDown = (e: KeyboardEvent) => {
    // The filters already moved on their own arrows.
    if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
    const target = gridTarget(list.current, document.activeElement, e.key, CHOOSE);
    if (target === undefined) return;
    e.preventDefault();
    (target ?? input.current)?.focus();
  };

  const status = (text: string) => (
    <p className="empty" role="status">
      {text}
    </p>
  );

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
      <VoiceFilters
        genders={genders}
        gender={gender}
        onGender={setGender}
        accents={accents}
        accent={accent}
        onAccent={setAccent}
      />
      {offered.otherLanguages &&
        language !== null &&
        status(t("voices.otherLanguages", { language: languageName(language, i18n.language) }))}
      {voices === null && status(t("voices.loading"))}
      {voices !== null && matches.length === 0 && status(t("voices.noMatch"))}
      {matches.length > 0 && (
        <VoiceGrid
          ref={list}
          id={id}
          label={label}
          favoriteLines={favoriteLines}
          lines={shown}
          selected={selected}
          isFavorite={(name) => favorites.favorites.includes(name)}
          phaseOf={phaseOf}
          onPreview={onPreview}
          onToggleFavorite={(name) => {
            starred.current = favorites.toggle(name);
          }}
          onChoose={onChoose}
        />
      )}
      {matches.length > MAX_SHOWN &&
        status(t("voices.refine", { shown: MAX_SHOWN, total: matches.length }))}
    </div>
  );
}
