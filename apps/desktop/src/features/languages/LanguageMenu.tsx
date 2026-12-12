import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { fold, type LanguageOption, searchLanguages, supportedCode } from "../../lib/languages";
import { LanguageFlag } from "./LanguageFlag";

/** Most recent languages listed first. */
const MAX_RECENT = 5;

interface LanguageMenuProps {
  id: string;
  label: string;
  options: LanguageOption[];
  recent: string[];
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

/** Searchable list of languages, with recent ones first. */
export function LanguageMenu({
  id,
  label,
  options,
  recent,
  selected,
  onChoose,
  onClose,
}: LanguageMenuProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => input.current?.focus(), []);

  const recentOptions = useMemo(
    () =>
      recent
        .map((code) => supportedCode(code) ?? code)
        .filter((code, i, all) => all.indexOf(code) === i)
        .map((code) => options.find((o) => o.code === code))
        .filter((o): o is LanguageOption => o !== undefined)
        .slice(0, MAX_RECENT),
    [recent, options],
  );
  const matches = useMemo(() => searchLanguages(options, query), [options, query]);
  const searching = query.trim() !== "";
  const flat = searching ? matches : [...recentOptions, ...options];
  // A language listed twice (recent and all) is selected once only.
  const selectedIndex = flat.findIndex((o) => o.code === selected);

  useEffect(() => setActive(0), [query]);
  useEffect(() => {
    list.current?.querySelector(".opt.active")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowDown") setActive((a) => Math.min(flat.length - 1, a + 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
    else if (e.key === "Enter") {
      const option = flat[active];
      if (option) onChoose(option.code);
    } else return;
    e.preventDefault();
  };

  const row = (o: LanguageOption, index: number) => (
    <div
      key={`${index}-${o.code}`}
      id={`${id}-${index}`}
      role="option"
      aria-selected={index === selectedIndex}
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
            {recentOptions.length > 0 && (
              <div role="group" aria-labelledby={`${id}-recent`}>
                <h4 id={`${id}-recent`} role="presentation">
                  {t("languages.recent")}
                </h4>
                {recentOptions.map(row)}
              </div>
            )}
            <div role="group" aria-labelledby={`${id}-all`}>
              <h4 id={`${id}-all`} role="presentation">
                {t("languages.all")}
              </h4>
              {options.map((o, i) => row(o, recentOptions.length + i))}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
