import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// Channel name set in apps/desktop/src-tauri/src/language_catalog/mod.rs.
const CATALOG_CHANNEL = "languages:catalog";

/** Where the shell's catalog comes from. */
export type CatalogOrigin = "embedded" | "cache" | "download";

/** The shell's language catalog (see `LanguageCatalogDto`). */
export interface LanguageCatalogDto {
  retrieved: string;
  origin: CatalogOrigin;
  languages: string[];
  aliases: Record<string, string>;
  regions: Record<string, string>;
}

/** The catalog in use; `null` if the shell has none. Never waits for the download. */
export const getLanguageCatalog = () => invoke<LanguageCatalogDto | null>("language_catalog");

/** Called when the shell adopts a newer catalog downloaded at start-up. */
export const onLanguageCatalog = (
  handler: (catalog: LanguageCatalogDto) => void,
): Promise<UnlistenFn> => listen<LanguageCatalogDto>(CATALOG_CHANNEL, (e) => handler(e.payload));
