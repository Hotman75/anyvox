import { useEffect } from "react";
import { create } from "zustand";
import { getLanguageCatalog, onLanguageCatalog } from "../ipc/languages";
import { asCatalog, EMBEDDED_CATALOG, type LanguageCatalog } from "../lib/languageCatalog";

interface LanguageCatalogStore {
  catalog: LanguageCatalog;
}

/** The catalog in use: the shipped copy until the shell answers. */
export const useLanguageCatalogStore = create<LanguageCatalogStore>(() => ({
  catalog: EMBEDDED_CATALOG,
}));

let loading: Promise<void> | null = null;

const adopt = (value: unknown) => {
  const catalog = asCatalog(value);
  if (catalog) useLanguageCatalogStore.setState({ catalog });
};

/**
 * Asks the shell for its catalog and follows its updates, once per window.
 * Failures keep the shipped copy: the interface never waits on this.
 */
export function loadLanguageCatalog(): Promise<void> {
  loading ??= (async () => {
    try {
      await onLanguageCatalog(adopt);
    } catch {
      // No shell (tests, plain browser): no updates.
    }
    try {
      adopt(await getLanguageCatalog());
    } catch {
      // Keep the shipped copy.
    }
  })();
  return loading;
}

/** The catalog in use now (outside React). */
export const currentCatalog = (): LanguageCatalog => useLanguageCatalogStore.getState().catalog;

/** The catalog in use, re-rendering when the shell adopts a newer one. */
export function useLanguageCatalog(): LanguageCatalog {
  useEffect(() => {
    void loadLanguageCatalog();
  }, []);
  return useLanguageCatalogStore((s) => s.catalog);
}

/** Back to the shipped copy, and loads again on next use. For tests. */
export function resetLanguageCatalog(): void {
  loading = null;
  useLanguageCatalogStore.setState({ catalog: EMBEDDED_CATALOG });
}
