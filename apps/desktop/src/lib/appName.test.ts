import { describe, expect, it } from "vitest";
import { appNameFromId } from "./appName";

describe("appNameFromId", () => {
  it("keeps the executable's name without its extension", () => {
    expect(appNameFromId("c:\\users\\me\\apps\\chat\\chat.exe")).toBe("chat");
    expect(appNameFromId("d:/tools/player.exe")).toBe("player");
  });

  it("keeps a name with no extension, and falls back to the identifier", () => {
    expect(appNameFromId("c:\\bin\\tool")).toBe("tool");
    expect(appNameFromId("player")).toBe("player");
    expect(appNameFromId(".hidden")).toBe(".hidden");
  });
});
