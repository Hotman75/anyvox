import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { currentError } from "./currentError";

const missing = (translationEnabled: boolean) =>
  snapshot((s) => {
    s.translationEnabled = translationEnabled;
    s.inbound.appMissing = true;
  });
const state = { snapshot: missing(true), lastError: null, appMissingDismissed: false };

describe("currentError", () => {
  it("tells a missing application only while translating", () => {
    expect(currentError({ ...state, snapshot: missing(false) })).toBeNull();
    expect(currentError({ ...state, snapshot: null })).toBeNull();
    expect(currentError(state)).toBe("app_not_found");
    const found = snapshot((s) => void (s.translationEnabled = true));
    expect(currentError({ ...state, snapshot: found })).toBeNull();
  });

  it("stays closed once dismissed", () => {
    expect(currentError({ ...state, appMissingDismissed: true })).toBeNull();
  });

  it("shows another error first", () => {
    expect(currentError({ ...state, lastError: "network" })).toBe("network");
    expect(currentError({ ...state, snapshot: null, lastError: "idle_stopped" })).toBe(
      "idle_stopped",
    );
  });
});
