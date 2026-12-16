import { describe, expect, it } from "vitest";
import { blockedCause, causeShowsError, retryCause, retryShowsError } from "./viewCauses";

describe("viewCauses", () => {
  it("maps each block cause, settings when none is given", () => {
    expect(blockedCause("keyMissing")).toBe("noKey");
    expect(blockedCause("keyRejected")).toBe("key");
    expect(blockedCause("keyVerification")).toBe("verification");
    expect(blockedCause("billingStopped")).toBe("billing");
    expect(blockedCause("quota")).toBe("quota");
    expect(blockedCause("budget")).toBe("budget");
    expect(blockedCause("configuration")).toBe("settings");
    expect(blockedCause(null)).toBe("settings");
  });

  it("tells a retry only for the network and the service", () => {
    expect(retryCause("network")).toBe("internet");
    expect(retryCause("protocol")).toBe("google");
    expect(retryCause("device_lost")).toBeNull();
    expect(retryCause(null)).toBeNull();
  });

  it("does not show twice what a card or a retry line already says", () => {
    expect(causeShowsError("key", "api_key_rejected")).toBe(true);
    expect(causeShowsError("key", "device_lost")).toBe(false);
    expect(causeShowsError("verification", "key_verification_required")).toBe(true);
    expect(causeShowsError("billing", "billing_stopped")).toBe(true);
    expect(retryShowsError("internet", "network")).toBe(true);
    expect(retryShowsError("google", "network")).toBe(false);
  });
});
