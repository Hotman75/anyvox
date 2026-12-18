import type { IconName } from "../../components/ui/icons";
import type { SettingsPage, SettingsSection } from "../../ipc/window";

export interface SectionInfo {
  id: SettingsSection;
  icon: IconName;
}

/**
 * Sections shown in this version; a request for another one falls back to
 * their list.
 */
export const VISIBLE_SECTIONS: SectionInfo[] = [
  { id: "general", icon: "sliders" },
  { id: "tryVoice", icon: "wave" },
  { id: "audio", icon: "head" },
  { id: "voice", icon: "speaker" },
  { id: "key", icon: "key" },
  { id: "usage", icon: "chart" },
];

/** The page named `value`, or the list of the sections. */
export function settingsPage(value: string): SettingsPage {
  return VISIBLE_SECTIONS.find((s) => s.id === value)?.id ?? "menu";
}
