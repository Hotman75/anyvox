import { describe, expect, it } from "vitest";
import { type KeyPress, readKeyPress, shortcutLabel } from "./shortcutKeys";

const press = (over: Partial<KeyPress> & { altGr?: boolean }): KeyPress => ({
  key: "t",
  code: "KeyT",
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  getModifierState: () => over.altGr === true,
  ...over,
});
const text = (over: Parameters<typeof press>[0]) => {
  const reading = readKeyPress(press(over));
  return reading.kind === "shortcut" ? reading.text : reading;
};

describe("readKeyPress", () => {
  it("reads modifiers in a fixed order", () => {
    expect(text({ ctrlKey: true, altKey: true })).toBe("Ctrl+Alt+T");
    expect(text({ key: "T", shiftKey: true, metaKey: true, ctrlKey: true })).toBe(
      "Ctrl+Shift+Super+T",
    );
  });

  it("keeps the letter printed on an AZERTY key, not its place", () => {
    expect(text({ key: "a", code: "KeyQ", ctrlKey: true })).toBe("Ctrl+A");
    expect(text({ key: "m", code: "Semicolon", ctrlKey: true })).toBe("Ctrl+M");
  });

  it("keeps the digit of an AZERTY key, whatever it types", () => {
    expect(text({ key: "&", code: "Digit1", ctrlKey: true })).toBe("Ctrl+Digit1");
    expect(text({ key: "é", code: "Digit2", altKey: true })).toBe("Alt+Digit2");
  });

  it("falls back on the place of the key for a layout without Latin letters", () => {
    expect(text({ key: "е", code: "KeyT", ctrlKey: true })).toBe("Ctrl+T");
  });

  it("accepts function keys alone, but no key used for typing", () => {
    expect(text({ key: "F9", code: "F9" })).toBe("F9");
    const needsModifier = { kind: "refused", reason: "needsModifier" };
    expect(text({})).toEqual(needsModifier);
    expect(text({ key: "T", shiftKey: true })).toEqual(needsModifier);
  });

  it("refuses AltGr, which Windows reports as Ctrl+Alt", () => {
    const altGr = { kind: "refused", reason: "altGr" };
    expect(text({ key: "€", code: "KeyE", altGr: true })).toEqual(altGr);
    expect(text({ key: "AltGraph", code: "AltRight", altGr: true })).toEqual(altGr);
  });

  it("refuses punctuation, the numeric pad without Num Lock and Alt+F4", () => {
    const unsupported = { kind: "refused", reason: "unsupported" };
    expect(text({ key: ",", code: "KeyM", ctrlKey: true })).toEqual(unsupported);
    expect(text({ key: "End", code: "Numpad1", ctrlKey: true })).toEqual(unsupported);
    expect(text({ key: "F4", code: "F4", altKey: true })).toEqual(unsupported);
    expect(text({ key: "1", code: "Numpad1", ctrlKey: true })).toBe("Ctrl+Numpad1");
  });

  it("waits while only modifiers are down", () => {
    expect(text({ key: "Control", code: "ControlLeft", ctrlKey: true })).toEqual({
      kind: "waiting",
    });
  });
});

describe("shortcutLabel", () => {
  const names = { shift: "Maj", windows: "Windows", numpad: (d: string) => `Pavé ${d}` };

  it("names the keys as they are printed", () => {
    expect(shortcutLabel("Ctrl+Alt+T", names)).toBe("Ctrl + Alt + T");
    expect(shortcutLabel("Shift+Super+Digit1", names)).toBe("Maj + Windows + 1");
    expect(shortcutLabel("Ctrl+Numpad4", names)).toBe("Ctrl + Pavé 4");
    expect(shortcutLabel("F9", names)).toBe("F9");
  });
});
