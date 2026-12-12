import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { vi } from "vitest";

/** The mocked `invoke` (see setup.ts). */
export const invokeMock = vi.mocked(invoke);
/** The mocked `listen` (see setup.ts). */
export const listenMock = vi.mocked(listen);

/** Commands sent so far, with their arguments. */
export const calls = (command: string) =>
  invokeMock.mock.calls.filter(([name]) => name === command).map(([, args]) => args);
