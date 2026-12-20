import release from "../../release.json";
import type { Lang } from "../i18n/routes";
import { texts } from "../i18n/texts";

/** Served by the web server, which sends it to the installer of release.json. */
export const DOWNLOAD_URL = "/download";

export const REPOSITORY = "https://github.com/Hotman75/anyvox";

export function versionLabel(lang: Lang): string {
  const { trial, stable } = texts(lang).download;
  return (release.channel === "trial" ? trial : stable).replace("{version}", release.version);
}

export function downloadDetails(lang: Lang): string {
  const size = new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }).format(release.size / 1e6);
  return texts(lang).download.details.replace("{size}", size);
}
