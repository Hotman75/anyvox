import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import type { OutputView } from "../devices/outputView";
import "./output-line.css";

interface OutputLineProps {
  output: OutputView;
  /** Opens Settings > Audio, where the output is chosen. */
  onOpen: () => void;
}

/** "Output: <device>": where the translation really goes; a press changes it. */
export function OutputLine({ output, onOpen }: OutputLineProps) {
  const { t } = useTranslation();

  const where = () => {
    switch (output.kind) {
      case "file":
        return t("speak.output.file");
      case "windowsDefault":
        return t("devices.windowsDefaultNamed", { name: output.name });
      case "device":
        return output.name;
      case "cable":
        return t("output.cable", { name: output.name });
      case "instead":
        return t(output.of === "cable" ? "output.insteadOfCable" : "output.insteadOfDevice", {
          name: output.name,
        });
      case "missing":
        return t("devices.outputMissing");
      case "none":
        return t("output.none");
      case "defaultIsCable":
        return t("output.defaultIsCable");
    }
  };
  const wrong =
    output.kind === "instead" ||
    output.kind === "missing" ||
    output.kind === "defaultIsCable" ||
    output.kind === "none";

  return (
    <button
      type="button"
      className={wrong ? "sortie alerte" : "sortie"}
      title={t("output.change")}
      onClick={onOpen}
    >
      <Icon name={wrong ? "warn" : "speaker"} />
      <span>{t("output.line", { where: where() })}</span>
      <Icon name="gear" />
    </button>
  );
}
