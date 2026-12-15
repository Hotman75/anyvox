/** Why a key press gives no shortcut. */
export type KeyRefusal = "altGr" | "needsModifier" | "unsupported";

/** What a key press means while a shortcut is being captured. */
export type KeyReading =
  | { kind: "shortcut"; text: string }
  | { kind: "refused"; reason: KeyRefusal }
  /** Modifiers alone: the rest is still to come. */
  | { kind: "waiting" };

/** The fields of a keyboard event the reading needs. */
export interface KeyPress {
  key: string;
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  getModifierState(name: "AltGraph"): boolean;
}

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta", "OS", "AltGraph"]);
const FUNCTION_KEY = /^F([1-9]|1\d|2[0-4])$/;

/**
 * Name of the main key, as the settings keep it; `null`: not usable.
 *
 * Letters go by the character printed on the key: Windows registers a
 * shortcut by the letter of the current layout, so the "A" of an AZERTY
 * keyboard is an A although it sits where QWERTY has its Q. Digits go by
 * the physical key, whose character is "&" or "é" on AZERTY. Punctuation
 * changes keys from one layout to the next: not offered.
 */
function mainKey({ key, code }: KeyPress): string | null {
  if (FUNCTION_KEY.test(code)) return code;
  if (/^Digit\d$/.test(code)) return code;
  // Without Num Lock the numeric pad moves the cursor instead.
  if (/^Numpad\d$/.test(code)) return /^\d$/.test(key) ? code : null;
  if (/^[a-z]$/i.test(key)) return key.toUpperCase();
  // A layout without Latin letters: Windows names the key as QWERTY does.
  const physical = /^Key([A-Z])$/.exec(code)?.[1];
  return physical && /^\p{L}$/u.test(key) && key > "ɏ" ? physical : null;
}

/** Reads a key press as a shortcut such as `Ctrl+Alt+T`. */
export function readKeyPress(press: KeyPress): KeyReading {
  if (press.getModifierState("AltGraph") || press.key === "AltGraph") {
    // Windows reports AltGr as Ctrl+Alt: the keys shown would not be the
    // keys pressed, and the character AltGr types would be lost.
    return { kind: "refused", reason: "altGr" };
  }
  if (MODIFIER_KEYS.has(press.key)) return { kind: "waiting" };
  const main = mainKey(press);
  // Alt+F4 closes windows everywhere.
  if (main === null || (main === "F4" && press.altKey)) {
    return { kind: "refused", reason: "unsupported" };
  }
  if (!press.ctrlKey && !press.altKey && !press.metaKey && !FUNCTION_KEY.test(main)) {
    return { kind: "refused", reason: "needsModifier" };
  }
  const parts = [
    press.ctrlKey && "Ctrl",
    press.altKey && "Alt",
    press.shiftKey && "Shift",
    press.metaKey && "Super",
    main,
  ];
  return { kind: "shortcut", text: parts.filter(Boolean).join("+") };
}

/** Translated names of the keys whose name changes with the language. */
export interface KeyNames {
  shift: string;
  windows: string;
  numpad: (digit: string) => string;
}

/** The shortcut as shown to the user: `Ctrl + Alt + T`. */
export function shortcutLabel(text: string, names: KeyNames): string {
  return text
    .split("+")
    .map((part) => {
      if (part === "Shift") return names.shift;
      if (part === "Super") return names.windows;
      const numpad = /^Numpad(\d)$/.exec(part)?.[1];
      if (numpad) return names.numpad(numpad);
      return part.replace(/^(Digit|Key)(?=.$)/, "");
    })
    .join(" + ");
}
