import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { isWeak, unavailableCause, weakCause, worseLive, worstConnection } from "./connection";

describe("connection", () => {
  it("maps every engine cause code", () => {
    expect(unavailableCause("no_internet")).toBe("internet");
    expect(unavailableCause("service_unreachable")).toBe("service");
    expect(unavailableCause("key_missing")).toBe("noKey");
    expect(unavailableCause("key_rejected")).toBe("key");
    expect(unavailableCause("verification_required")).toBe("verification");
    expect(unavailableCause("billing_stopped")).toBe("billing");
    expect(unavailableCause("quota")).toBe("quota");
    expect(unavailableCause("budget")).toBe("budget");
    expect(unavailableCause("region_unsupported")).toBe("region");
    expect(unavailableCause("model_unavailable")).toBe("model");
    expect(unavailableCause("language_unsupported")).toBe("language");
  });

  it("maps the weak causes, slow when unknown", () => {
    expect(weakCause("network")).toBe("network");
    expect(weakCause("overloaded")).toBe("overloaded");
    expect(weakCause("slow")).toBe("slow");
    expect(weakCause("something_new")).toBe("slow");
    expect(weakCause(null)).toBe("slow");
  });

  it("keeps the worse live connection, and warns only about weak ones", () => {
    expect(worseLive("ok", "slow")).toBe("slow");
    expect(worseLive("original", "network")).toBe("original");
    expect(isWeak("connecting")).toBe(false);
    expect(isWeak("overloaded")).toBe(true);
  });

  it("reads an unknown or missing code as an unreachable service", () => {
    expect(unavailableCause("something_new")).toBe("service");
    expect(unavailableCause(null)).toBe("service");
  });

  it("keeps the worse of both directions, outbound first when equal", () => {
    expect(worstConnection(snapshot())).toEqual({ quality: "normal", cause: null });
    const inboundWeak = snapshot((s) => (s.inbound.connection = { quality: "weak", cause: null }));
    expect(worstConnection(inboundWeak).quality).toBe("weak");
    const both = snapshot((s) => {
      s.outbound.connection = { quality: "unavailable", cause: "quota" };
      s.inbound.connection = { quality: "unavailable", cause: "no_internet" };
    });
    expect(worstConnection(both).cause).toBe("quota");
  });
});
