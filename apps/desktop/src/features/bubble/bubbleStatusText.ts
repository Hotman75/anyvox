import type { TFunction } from "i18next";
import { languageNameInSentence } from "../../lib/languages";
import { isDeviceError } from "../../lib/deviceErrors";
import type { BubbleNotice } from "./bubbleNotice";
import type { BlockedReason, BubbleView } from "./bubbleView";

/** Short state of a bubble that cannot start from here. */
const BLOCKED_TEXT: Record<BlockedReason | "impossible", string> = {
  languages: "call.notReady",
  app: "bubble.needsApp",
  unsupported: "call.unavailable",
  recording: "recording.title",
  impossible: "call.unavailable",
};

export interface BubbleStatusText {
  /** The state in a few words. */
  text: string;
  /** The cause and what to do, when there is more to say. */
  detail?: string;
}

/** Words of `notice`: those of the main window's message, under a short name. */
function noticeText(notice: BubbleNotice, t: TFunction): BubbleStatusText {
  switch (notice.kind) {
    case "error": {
      const detail = t(`errors.${notice.code}`, { defaultValue: t("errors.unknown") });
      if (isDeviceError(notice.code)) return { text: t("bubble.notice.device"), detail };
      if (notice.code === "app_not_found") return { text: t("bubble.notice.appSilent"), detail };
      return { text: t("bubble.notice.problem"), detail };
    }
    case "note":
      return {
        text: t(notice.note === "listenWaitsForApp" ? "bubble.needsApp" : "bubble.notice.mineOnly"),
        detail: t(`start.notes.${notice.note}`),
      };
    case "oneVoice":
      return {
        text: t("bubble.notice.oneVoice"),
        detail: t(`voicePerPerson.fallback.${notice.reason}`),
      };
  }
}

/** Words of the state, shared by both looks of the bubble. */
export function bubbleStatusText(
  view: BubbleView,
  idleStopped: boolean,
  t: TFunction,
  locale: string,
): BubbleStatusText {
  switch (view.kind) {
    case "live":
      return { text: t("call.live") };
    case "connecting":
      return { text: t("call.reconnecting") };
    case "weak":
      return {
        text: t(`call.weak.${view.cause}.short`),
        detail: t(`call.weak.${view.cause}.detail`),
      };
    case "untranslated":
      return {
        text: t("untranslated.short"),
        detail: t(`untranslated.${view.way.direction}`, {
          language: languageNameInSentence(view.way.language, locale),
        }),
      };
    case "notice":
      return noticeText(view.notice, t);
    case "blocked": {
      const text = t(BLOCKED_TEXT[view.reason]);
      switch (view.reason) {
        case "impossible":
          return {
            text,
            detail: t("bubble.impossibleDetail", {
              cause: t(`causes.${view.cause}.cause`),
              hint: t(`causes.${view.cause}.hint`),
            }),
          };
        case "unsupported":
          return { text, detail: t("start.unsupported") };
        case "recording":
          return { text, detail: t("bubble.recordingWaits") };
        default:
          return { text };
      }
    }
    case "off":
      return idleStopped
        ? { text: t("bubble.idleStopped"), detail: t("bubble.idleStoppedDetail") }
        : { text: t("call.ready") };
  }
}
