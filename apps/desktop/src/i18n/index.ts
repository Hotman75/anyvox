import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

export const resources = { en: { translation: en }, fr: { translation: fr } } as const;

/** Primary subtag of the WebView's language (follows Windows), if translated. */
export function systemLanguage(): string {
  const primary = navigator.language.split("-")[0]?.toLowerCase() ?? "en";
  return primary in resources ? primary : "en";
}

void i18n.use(initReactI18next).init({
  resources,
  lng: systemLanguage(),
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

/** Follows the interface language chosen in the settings (`null` = Windows). */
export function applyUiLanguage(language: string | null): void {
  const primary = language?.split("-")[0]?.toLowerCase();
  const next = primary && primary in resources ? primary : systemLanguage();
  if (i18n.language !== next) void i18n.changeLanguage(next);
  document.documentElement.lang = next;
}

export default i18n;
