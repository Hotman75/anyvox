import type { IconName } from "../../components/ui/icons";
import type { SettingsSection } from "../../ipc/window";
import type { ImpossibleCause } from "../../lib/callView";

/** What the button of a "Translation impossible" card does. */
export type CauseAction =
  | { kind: "settings"; section: SettingsSection }
  | { kind: "languages" };

export interface CauseInfo {
  icon: IconName;
  action: CauseAction;
}

/** Texts are `causes.<cause>.{cause,hint,action}`. */
export const CAUSES: Record<ImpossibleCause, CauseInfo> = {
  noKey: { icon: "key", action: { kind: "settings", section: "key" } },
  key: { icon: "key", action: { kind: "settings", section: "key" } },
  quota: { icon: "chart", action: { kind: "settings", section: "usage" } },
  budget: { icon: "chart", action: { kind: "settings", section: "usage" } },
  settings: { icon: "globe", action: { kind: "languages" } },
};
