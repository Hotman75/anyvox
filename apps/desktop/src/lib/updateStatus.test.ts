import { describe, expect, it } from "vitest";
import type { Snapshot } from "../ipc/types";
import { snapshot } from "../test/snapshot";
import { updateStatus } from "../test/update";
import { asUpdateStatus, updateBlock } from "./updateStatus";

describe("asUpdateStatus", () => {
  it("reads a status, and nothing else", () => {
    const status = updateStatus();
    expect(asUpdateStatus(status)).toBe(status);
    for (const value of [undefined, null, "available", {}, { supported: true, stage: "later" }]) {
      expect(asUpdateStatus(value)).toBeNull();
    }
  });
});

describe("updateBlock", () => {
  it.each<[string, (s: Snapshot) => void, ReturnType<typeof updateBlock>]>([
    ["nothing", () => {}, null],
    ["a translation", (s) => void (s.translationEnabled = true), "translation"],
    ["a voice try", (s) => void (s.mode = "tryVoice"), "translation"],
    ["a recording not saved", (s) => void (s.recording.state = "ready"), "recording"],
    ["a recording being saved", (s) => void (s.recording.saving = true), "recording"],
  ])("tells what %s holds back", (_name, change, expected) => {
    expect(updateBlock(snapshot(change))).toBe(expected);
  });
});
