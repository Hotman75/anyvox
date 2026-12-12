// The catalog of languages the service translates: codes, aliases and the
// country shown by default for each. The shell serves the latest one it has
// (download, cache or shipped file); the copy imported here is the last
// resort, when the shell gives none.
import data from "../../../../data/languages.json";

export interface LanguageCatalog {
  /** Day the list was read from its source, `YYYY-MM-DD`. */
  retrieved: string;
  /** BCP-47 codes, in the data file's order. */
  languages: readonly string[];
  /** Alias → listed language (`nb` → `no`). */
  aliases: Readonly<Record<string, string>>;
  /** Language → ISO 3166-1 alpha-2 country shown by default. */
  regions: Readonly<Record<string, string>>;
}

/** The data file shipped with the interface. */
export const EMBEDDED_CATALOG: LanguageCatalog = {
  retrieved: data.retrieved,
  languages: data.languages,
  aliases: data.aliases,
  regions: data.regions,
};

const isStringRecord = (value: unknown): value is Record<string, string> =>
  typeof value === "object" &&
  value !== null &&
  !Array.isArray(value) &&
  Object.values(value).every((v) => typeof v === "string");

/**
 * `value` as a catalog if it has the expected shape and lists at least one
 * language; `null` otherwise. The shell already checked the content.
 */
export function asCatalog(value: unknown): LanguageCatalog | null {
  if (typeof value !== "object" || value === null) return null;
  const v = value as Record<string, unknown>;
  if (
    typeof v.retrieved !== "string" ||
    !Array.isArray(v.languages) ||
    v.languages.length === 0 ||
    !v.languages.every((code) => typeof code === "string") ||
    !isStringRecord(v.aliases) ||
    !isStringRecord(v.regions)
  ) {
    return null;
  }
  return {
    retrieved: v.retrieved,
    languages: v.languages as string[],
    aliases: v.aliases,
    regions: v.regions,
  };
}
