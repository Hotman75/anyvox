import { type KeyboardEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { fold, type LanguageOption, searchLanguages } from "../../lib/languages";
import { LanguageFlag } from "./LanguageFlag";
import { isFavorite, menuGroups } from "./menuGroups";
import "../../components/ui/star.css";
import "./menu.css";

const NO_FAVORITES: string[] = [];

/** Key that stars or unstars the active language from the search field. */
export const FAVORITE_KEY = "*";

interface LanguageMenuProps {
  id: string;
  label: string;
  options: LanguageOption[];
  recent: string[];
  /** Saved favorite languages, listed first. */
  favorites?: string[];
  /** Stars or unstars a language; no star without it. */
  onToggleFavorite?: (code: string) => void;
  selected: string | null;
  onChoose: (code: string) => void;
  onClose: () => void;
}

/** Name with the searched part in bold. */
function Highlighted({ name, query }: { name: string; query: string }) {
  const q = fold(query.trim());
  const at = q ? fold(name).indexOf(q) : -1;
  // Folding keeps the length of names written in precomposed characters;
  // otherwise the name is shown without highlight.
  if (at < 0 || fold(name).length !== name.length) return <>{name}</>;
  return (
    <>
      {name.slice(0, at)}
      <mark>{name.slice(at, at + q.length)}</mark>
      {name.slice(at + q.length)}
    </>
  );
}

/**
 * Searchable list of languages: favorites first, then recent ones, then all.
 * Each line has a star for the mouse (a button of its own, that neither
 * chooses nor closes); from the search field, `*` stars the active line, as
 * the hint under the list says once the arrows are used. Screen readers hear "<name>, favorite" on
 * a favorite line; the star itself is hidden from them.
 */
export function LanguageMenu({
  id,
  label,
  options,
  recent,
  favorites = NO_FAVORITES,
  onToggleFavorite,
  selected,
  onChoose,
  onClose,
}: LanguageMenuProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  // The arrows were used: the keyboard hint is worth showing.
  const [keyboard, setKeyboard] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => input.current?.focus(), []);

  const groups = useMemo(
    () => menuGroups(options, favorites, recent),
    [options, favorites, recent],
  );
  const matches = useMemo(() => searchLanguages(options, query), [options, query]);
  const searching = query.trim() !== "";
  const flat = searching ? matches : [...groups.favorites, ...groups.recent, ...options];
  // A language listed twice (favorite or recent, and all) is selected once only.
  const selectedIndex = flat.findIndex((o) => o.code === selected);
  // Opens on the chosen language; a search starts from its first match.
  const start = searching ? 0 : Math.max(0, selectedIndex);
  const [active, setActive] = useState(start);
  // Lines listed above "all": favorites and recent ones.
  const head = searching ? 0 : groups.favorites.length + groups.recent.length;
  const shown = useRef({ active, head, code: flat[active]?.code });

  // Only when the query changes: starring or the engine's news keep the line.
  useEffect(() => setActive(start), [query]);
  // Starring moves the lines: the active one stays on the same language, in
  // the "all" group if it was there.
  useLayoutEffect(() => {
    const before = shown.current;
    if (before.code === undefined || flat[active]?.code === before.code) return;
    const inAll = searching ? -1 : options.findIndex((o) => o.code === before.code);
    const index =
      before.active >= before.head && inAll >= 0
        ? head + inAll
        : flat.findIndex((o) => o.code === before.code);
    setActive(Math.max(0, index));
  }, [groups]);
  useLayoutEffect(() => {
    shown.current = { active, head, code: flat[active]?.code };
  });
  useEffect(() => {
    list.current?.querySelector(".opt.active")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") setKeyboard(true);
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowDown") setActive((a) => Math.min(flat.length - 1, a + 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
    else if (e.key === "Enter") {
      const option = flat[active];
      if (option) onChoose(option.code);
    } else if (e.key === FAVORITE_KEY && onToggleFavorite) {
      const option = flat[active];
      if (option) onToggleFavorite(option.code);
    } else return;
    e.preventDefault();
  };

  const star = (o: LanguageOption) => {
    if (!onToggleFavorite) return null;
    const on = isFavorite(favorites, o.code);
    return (
      <button
        type="button"
        className={on ? "star on" : "star"}
        // For the mouse only: the arrows and Enter stay on the search field,
        // `*` stars from there, and the line's name tells a favorite.
        tabIndex={-1}
        aria-hidden="true"
        title={t(on ? "languages.favoriteRemove" : "languages.favoriteAdd")}
        onMouseDown={(e) => e.preventDefault()}
        onClick={(e) => {
          e.stopPropagation();
          onToggleFavorite(o.code);
        }}
      >
        <Icon name="star" />
      </button>
    );
  };

  const row = (o: LanguageOption, index: number) => (
    <div
      key={`${index}-${o.code}`}
      id={`${id}-${index}`}
      role="option"
      aria-selected={index === selectedIndex}
      aria-label={
        isFavorite(favorites, o.code) ? t("languages.favorite", { name: o.name }) : undefined
      }
      className={index === active ? "opt active" : "opt"}
      onMouseEnter={() => setActive(index)}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => onChoose(o.code)}
    >
      <LanguageFlag code={o.code} region={o.region} />
      <b className="code">{o.badge}</b>
      <span>
        <Highlighted name={o.name} query={query} />
      </span>
      {o.code === selected && <Icon name="check" />}
      {star(o)}
    </div>
  );

  return (
    <div className="menu" onKeyDown={onKeyDown}>
      <label className="search">
        <Icon name="search" />
        <input
          ref={input}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label={t("languages.search")}
          placeholder={t("languages.search")}
          role="combobox"
          aria-expanded="true"
          aria-controls={id}
          aria-activedescendant={flat[active] ? `${id}-${active}` : undefined}
          aria-keyshortcuts={onToggleFavorite ? FAVORITE_KEY : undefined}
          aria-describedby={onToggleFavorite ? `${id}-hint` : undefined}
        />
      </label>
      <div className="list" role="listbox" id={id} aria-label={label} ref={list}>
        {searching ? (
          matches.length ? (
            matches.map(row)
          ) : (
            <p className="empty">{t("languages.noMatch")}</p>
          )
        ) : (
          <>
            {groups.favorites.length > 0 && (
              <div role="group" aria-labelledby={`${id}-favorites`}>
                <h4 id={`${id}-favorites`} role="presentation">
                  {t("languages.favorites")}
                </h4>
                {groups.favorites.map(row)}
              </div>
            )}
            {groups.recent.length > 0 && (
              <div role="group" aria-labelledby={`${id}-recent`}>
                <h4 id={`${id}-recent`} role="presentation">
                  {t("languages.recent")}
                </h4>
                {groups.recent.map((o, i) => row(o, groups.favorites.length + i))}
              </div>
            )}
            <div role="group" aria-labelledby={`${id}-all`}>
              <h4 id={`${id}-all`} role="presentation">
                {t("languages.all")}
              </h4>
              {options.map((o, i) => row(o, groups.favorites.length + groups.recent.length + i))}
            </div>
          </>
        )}
      </div>
      {onToggleFavorite && (
        <p className={keyboard ? "menu-hint" : "sr-only-text"} id={`${id}-hint`}>
          {t("languages.favoriteHint", { key: FAVORITE_KEY })}
        </p>
      )}
    </div>
  );
}
