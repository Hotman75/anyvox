import { useTranslation } from "react-i18next";
import type { Snapshot } from "../../ipc/types";
import { SectionError } from "../settings/SectionError";
import { useReportError } from "../settings/useReportError";
import { TryVoicePanel } from "./TryVoicePanel";

/**
 * "Try my voice": the user says a sentence and hears it translated in the
 * headphones once it is over. The engine switches to its own mode for it;
 * leaving the section (see `useSettingsSection`) or closing the window
 * switches back to the call mode, switched off.
 */
export function TryVoiceSection({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const { error, clear, run } = useReportError();

  return (
    <section aria-labelledby="try-title">
      <h1 id="try-title">{t("settings.nav.tryVoice")}</h1>
      <p className="intro">{t("tryVoice.intro")}</p>
      <TryVoicePanel snapshot={snapshot} run={run} />
      <SectionError code={error} onDismiss={clear} />
    </section>
  );
}
