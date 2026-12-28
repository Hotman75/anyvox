import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { errorCode } from "../../ipc/errors";
import type { Snapshot } from "../../ipc/types";
import { useEngine } from "../../state/engine";
import { toggleTypedWindow } from "../../ipc/window";
import { useText } from "../../state/text";
import { WindowButtons } from "../title-bar/WindowButtons";
import { TypedText } from "../typed-text/TypedText";
import { useTypedOpen } from "../typed-text/useTypedOpen";
import { FloatButton } from "./FloatButton";
import { bandActive, chooseReceivedAs, toggleSubtitles } from "./receive";
import { TextLineItem } from "./TextLineItem";
import { useStickToEnd } from "./useStickToEnd";
import { VoiceButton } from "./VoiceButton";
import "./text-panel.css";

/**
 * The conversation as text, beside the modes: both directions, the latest
 * line standing out. The others' lines are left out while the user chose
 * their voice alone. Nothing here is ever saved.
 */
export function TextPanel({ snapshot }: { snapshot: Snapshot }) {
  const { t } = useTranslation();
  const lines = useText((s) => s.lines);
  const connect = useText((s) => s.connect);
  const setError = useEngine((s) => s.setError);
  const typedOpen = useTypedOpen();
  const list = useRef<HTMLOListElement>(null);
  const { settings } = snapshot;
  const voiceOnly = settings.receivedAs === "voice";
  const shown = voiceOnly ? lines.filter((l) => l.direction === "outbound") : lines;

  useEffect(() => connect(), [connect]);
  useStickToEnd(list, shown);

  return (
    <aside className="volet-texte" aria-labelledby="text-title">
      <header className="tb" data-tauri-drag-region>
        <h2 id="text-title" data-tauri-drag-region>
          {t("text.title")}
        </h2>
        <span className="tb-sp" data-tauri-drag-region />
        <VoiceButton snapshot={snapshot} />
        <FloatButton
          label={t("text.floatSubtitles")}
          floating={bandActive(settings)}
          toggle={() => toggleSubtitles(settings)}
        />
        <WindowButtons />
      </header>
      {voiceOnly && (
        <Note>
          <p>{t("text.voiceOnly")}</p>
          <button
            type="button"
            className="lien"
            onClick={() =>
              chooseReceivedAs("voiceAndText", settings).catch((e) => setError(errorCode(e)))
            }
          >
            {t("text.showOthers")}
          </button>
        </Note>
      )}
      {shown.length === 0 && (
        <p className="vide">
          {t(snapshot.translationEnabled ? "text.waiting" : "text.empty")}
        </p>
      )}
      <ol
        ref={list}
        className="phrases"
        // Scrolls with the keyboard. Not a live region: reading every word
        // aloud would cover the call.
        tabIndex={shown.length > 0 ? 0 : undefined}
        aria-label={t("text.lines")}
        hidden={shown.length === 0}
      >
        {shown.map((line, i) => (
          <TextLineItem key={line.id} line={line} latest={i === shown.length - 1} />
        ))}
      </ol>
      <TypedText
        languages={settings.languages}
        activeKey={settings.activeKey}
        action={
          <FloatButton
            label={t("text.floatTyped")}
            floating={typedOpen}
            toggle={toggleTypedWindow}
          />
        }
      />
    </aside>
  );
}
