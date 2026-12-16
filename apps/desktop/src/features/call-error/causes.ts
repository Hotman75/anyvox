import type { IconName } from "../../components/ui/icons";
import type { SettingsSection } from "../../ipc/window";
import type { ImpossibleCause } from "../../lib/connection";

/** What the button of a "Translation impossible" card does. */
export type CauseAction =
  | { kind: "settings"; section: SettingsSection }
  | { kind: "languages" }
  /** Switches translation off and on again, to connect at once. */
  | { kind: "retry" };

export interface CauseInfo {
  icon: IconName;
  /** `null`: nothing to do in Anyvox (the hint says what to expect). */
  action: CauseAction | null;
}

/** Texts are `causes.<cause>.{cause,hint,action}` (no `action` text without an action). */
export const CAUSES: Record<ImpossibleCause, CauseInfo> = {
  noKey: { icon: "key", action: { kind: "settings", section: "key" } },
  key: { icon: "key", action: { kind: "settings", section: "key" } },
  // Put right in Google AI Studio, not in Anyvox: then only a new try is left.
  verification: { icon: "key", action: { kind: "retry" } },
  billing: { icon: "chart", action: { kind: "retry" } },
  quota: { icon: "chart", action: { kind: "settings", section: "usage" } },
  budget: { icon: "chart", action: { kind: "settings", section: "usage" } },
  settings: { icon: "globe", action: { kind: "languages" } },
  internet: { icon: "refresh", action: { kind: "retry" } },
  service: { icon: "refresh", action: { kind: "retry" } },
  region: { icon: "globe", action: null },
  model: { icon: "refresh", action: { kind: "retry" } },
  language: { icon: "globe", action: { kind: "languages" } },
};
