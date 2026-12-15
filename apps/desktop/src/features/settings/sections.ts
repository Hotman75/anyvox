import type { IconName } from "../../components/ui/icons";
import type { SettingsSection } from "../../ipc/window";

export interface SectionInfo {
  id: SettingsSection;
  icon: IconName;
}

/**
 * Sections shown in this version; a request for another one falls back to
 * "general".
 */
export const VISIBLE_SECTIONS: SectionInfo[] = [
  { id: "general", icon: "sliders" },
  { id: "tryVoice", icon: "wave" },
  { id: "audio", icon: "head" },
  { id: "voice", icon: "speaker" },
  { id: "key", icon: "key" },
  { id: "usage", icon: "chart" },
];

/** The visible section named `value`, or "general". */
export function visibleSection(value: string | null | undefined): SettingsSection {
  return VISIBLE_SECTIONS.find((s) => s.id === value)?.id ?? "general";
}
