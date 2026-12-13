import { describe, expect, it } from "vitest";
import { snapshot } from "../test/snapshot";
import { unavailableCause, worstConnection } from "./connection";

describe("connection", () => {
  it("maps every engine cause code", () => {
    expect(unavailableCause("no_internet")).toBe("internet");
    expect(unavailableCause("service_unreachable")).toBe("service");
    expect(unavailableCause("key_missing")).toBe("noKey");
    expect(unavailableCause("key_rejected")).toBe("key");
    expect(unavailableCause("quota")).toBe("quota");
    expect(unavailableCause("budget")).toBe("budget");
    expect(unavailableCause("region_unsupported")).toBe("region");
    expect(unavailableCause("language_unsupported")).toBe("language");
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
