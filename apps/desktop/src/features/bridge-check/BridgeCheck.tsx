import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { applyUiLanguage } from "../../i18n";
import { clearApiKey, setApiKey } from "../../ipc/apiKey";
import { toggleTranslation } from "../../ipc/engine";
import { errorCode } from "../../ipc/errors";
import { useEngine } from "../../state/engine";
import { LevelMeter } from "./LevelMeter";

/** J1-17 page: proves commands, events, snapshot and levels cross the bridge. */
export function BridgeCheck() {
  const { t } = useTranslation();
  const { snapshot, eventsReceived, lastError, setError, connect } = useEngine();
  const [key, setKey] = useState("");

  useEffect(() => connect(), [connect]);
  useEffect(() => applyUiLanguage(snapshot?.settings.uiLanguage ?? null), [snapshot?.settings.uiLanguage]);

  if (!snapshot) return <p className="p-4">{t("bridge.loading")}</p>;

  const run = (action: Promise<void>) => action.catch((e: unknown) => setError(errorCode(e)));
  const state = snapshot.outbound.state;

  return (
    <main className="min-h-screen space-y-4 bg-slate-900 p-4 text-slate-100">
      <h1 className="text-lg font-semibold">{t("bridge.title")}</h1>

      <section className="flex items-center justify-between">
        <span className="flex gap-2">
          <span>{t("bridge.translation")}</span>
          <strong data-testid="translation">{snapshot.translationEnabled ? t("bridge.on") : t("bridge.off")}</strong>
        </span>
        <button className="rounded bg-sky-600 px-3 py-1" onClick={() => void run(toggleTranslation())}>
          {t("bridge.toggle")}
        </button>
      </section>

      <dl className="grid grid-cols-2 gap-1 text-sm">
        <dt className="text-slate-400">{t("bridge.outboundState")}</dt>
        <dd data-testid="state">{state.name}{state.blockCause ? ` (${state.blockCause})` : ""}</dd>
        <dt className="text-slate-400">{t("bridge.output")}</dt>
        <dd>{snapshot.outbound.output}</dd>
        <dt className="text-slate-400">{t("bridge.apiKey")}</dt>
        <dd data-testid="api-key">{snapshot.apiKeyPresent ? t("bridge.present") : t("bridge.absent")}</dd>
        <dt className="text-slate-400">{t("bridge.events")}</dt>
        <dd data-testid="events">{eventsReceived}</dd>
        <dt className="text-slate-400">{t("bridge.droppedEvents")}</dt>
        <dd>{snapshot.droppedEvents}</dd>
        <dt className="text-slate-400">{t("bridge.lastError")}</dt>
        <dd data-testid="error">{lastError ? t(`errors.${lastError}`, { defaultValue: t("errors.unknown") }) : t("bridge.none")}</dd>
      </dl>

      <LevelMeter label={t("bridge.levels")} />

      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          const typed = key;
          setKey("");
          void run(setApiKey(typed));
        }}
      >
        <input
          type="password"
          autoComplete="off"
          className="min-w-0 flex-1 rounded bg-slate-800 px-2 py-1"
          placeholder={t("bridge.keyPlaceholder")}
          value={key}
          onChange={(e) => setKey(e.target.value)}
        />
        <button type="submit" className="rounded bg-slate-700 px-3 py-1">
          {t("bridge.saveKey")}
        </button>
      </form>
      <button className="rounded bg-slate-700 px-3 py-1" onClick={() => void run(clearApiKey())}>
        {t("bridge.clearKey")}
      </button>
    </main>
  );
}
