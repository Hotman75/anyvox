import { useTranslation } from "react-i18next";
import { ProgressLine } from "../../components/ui/ProgressLine";
import type { UpdateStatus } from "../../ipc/types";

/**
 * An accepted update under way: the share downloaded (a moving bar when
 * unknown), then that Anyvox is about to close.
 */
export function UpdateProgress({ status }: { status: UpdateStatus }) {
  const { t } = useTranslation();
  const installing = status.stage === "installing";
  const label = t(installing ? "updates.installing" : "updates.downloading", {
    version: status.version,
  });
  return <ProgressLine label={label} percent={installing ? null : status.progress} />;
}
