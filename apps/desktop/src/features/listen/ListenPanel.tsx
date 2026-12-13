import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Note } from "../../components/ui/Note";
import { Panel } from "../../components/ui/Panel";
import { selectCallApp, selectHeadphones } from "../../ipc/devices";
import { selectListenApp, setOriginalVolume } from "../../ipc/listen";
import type { ErrorCode, Snapshot } from "../../ipc/types";
import { AppLine } from "../apps/AppLine";
import { AppPicker } from "../apps/AppPicker";
import { appLineState } from "../apps/appState";
import { DeviceLine } from "../devices/DeviceLine";
import { inUseNames } from "../devices/deviceOptions";
import { BrowserWarning } from "./BrowserWarning";
import { OriginalVolume } from "./OriginalVolume";
import "./listen.css";

interface ListenPanelProps {
  snapshot: Snapshot;
  /** Translation on (`translationEnabled`): the application is locked until it stops. */
  live: boolean;
  lastError: ErrorCode | null;
  onError: (e: unknown) => void;
}

/**
 * What the user hears translated: the application (the call app in a call,
 * any app in "listen"), the headphones and how low the original goes.
 */
export function ListenPanel({ snapshot, live, lastError, onError }: ListenPanelProps) {
  const { t } = useTranslation();
  const [picking, setPicking] = useState(false);
  const { settings, devices } = snapshot;
  const call = snapshot.mode === "call";
  const value = call ? settings.callApp : settings.listenApp;
  const select = call ? selectCallApp : selectListenApp;
  const label = t(call ? "apps.call" : "apps.listened");
  const app = devices.apps.find((a) => a.id === value);
  const state = appLineState(value, devices.apps, lastError === "app_not_found");
  const supported = devices.appCaptureSupported;
  const headphones = inUseNames(settings.headphones, devices.inUse.listenOutput);

  return (
    <Panel title={t(call ? "panels.theirs" : "panels.listen")} icon="head">
      {supported ? (
        <AppLine
          label={label}
          state={state}
          app={app}
          locked={live}
          onChange={() => setPicking(true)}
        />
      ) : (
        <Note tone="err">
          <p>{t(call ? "start.notes.listenUnsupported" : "listen.unsupported")}</p>
        </Note>
      )}
      {!live && app?.isBrowser && <BrowserWarning />}
      <DeviceLine
        kind="output"
        label={t("devices.headphones")}
        devices={devices.render}
        value={settings.headphones}
        inUseName={headphones.inUseName}
        usedName={headphones.usedName}
        onChange={(id) => selectHeadphones(id).catch(onError)}
      />
      <OriginalVolume
        percent={settings.originalVolume}
        onChange={(percent) => setOriginalVolume(percent).catch(onError)}
      />
      {picking && (
        <AppPicker
          title={t("apps.pick")}
          apps={devices.apps}
          value={value}
          emptyText={t(call ? "audio.callAppEmpty" : "listen.empty")}
          onChoose={(id) => select(id).catch(onError)}
          onClose={() => setPicking(false)}
        />
      )}
    </Panel>
  );
}
