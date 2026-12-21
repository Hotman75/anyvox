import release from "../../release.json";
import { path, type Lang } from "../i18n/routes";
import { texts } from "../i18n/texts";
import { DOWNLOAD_URL, REPOSITORY } from "./release";

/** schema.org description of the app, for the search engines, on the home page of `lang`. */
export function softwareApplication(lang: Lang, site: URL) {
  const absolute = (address: string) => new URL(address, site).href;
  return {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "Anyvox",
    description: texts(lang).home.description,
    url: absolute(path("home", lang)),
    inLanguage: lang,
    operatingSystem: "Windows 11",
    applicationCategory: "MultimediaApplication",
    softwareVersion: release.version,
    downloadUrl: absolute(DOWNLOAD_URL),
    license: `${REPOSITORY}/blob/main/LICENSE`,
    isAccessibleForFree: true,
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    subjectOf: {
      "@type": "SoftwareSourceCode",
      codeRepository: REPOSITORY,
      license: "https://opensource.org/license/mit",
    },
  };
}

/** JSON safe to put inside a <script> element: no `<` can close it. */
export function scriptJson(data: unknown): string {
  return JSON.stringify(data).replace(/</g, "\\u003c");
}
