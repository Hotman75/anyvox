import { Icon } from "../../components/ui/Icon";
import { flagUrl, languageRegion } from "../../lib/flags";
import { useLanguageCatalog } from "../../state/languageCatalog";
import "./flag.css";

interface LanguageFlagProps {
  /** BCP-47 code of the language. */
  code: string;
  /** Country already worked out (a `LanguageOption`'s `region`); found from `code` if absent. */
  region?: string | null;
}

/**
 * Flag of the country that stands for a language, or a globe when there is
 * none. Decorative: the language's name next to it is what is read.
 */
export function LanguageFlag({ code, region }: LanguageFlagProps) {
  const catalog = useLanguageCatalog();
  const country = region === undefined ? languageRegion(code, catalog) : region;
  const url = country ? flagUrl(country) : null;
  if (!url) return <Icon name="globe" className="flag flag-none" />;
  return <img className="flag" src={url} alt="" aria-hidden="true" draggable={false} />;
}
