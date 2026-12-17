import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Separation } from "../../ipc/types";
import { SeparationNote } from "./SeparationNote";

const ON: Separation = { available: true, state: "on", fallback: null };
const SLOW: Separation = { available: true, state: "fellBack", fallback: "tooSlow" };
const note = (separation: Separation, hidden = false) => (
  <SeparationNote separation={separation} hidden={hidden} />
);
const shown = () => screen.queryByRole("status")?.textContent ?? null;

describe("SeparationNote", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("tells why the voices are no longer separated", () => {
    const view = render(note(ON));
    expect(shown()).toBeNull();
    view.rerender(note(SLOW));
    expect(shown()).toContain("your computer can't keep up");
    view.rerender(note({ ...SLOW, fallback: "secondSessionRefused" }));
    expect(shown()).toContain("Google refused a second connection");
    view.rerender(note({ ...SLOW, fallback: "unavailable" }));
    expect(shown()).toContain("could not start");
  });

  it("stays closed, another tab looked at meanwhile, until it gives up anew", async () => {
    const view = render(note(SLOW));
    await userEvent.click(screen.getByRole("button"));
    expect(shown()).toBeNull();
    view.rerender(note(SLOW, true));
    view.rerender(note(SLOW));
    expect(shown()).toBeNull();
    view.rerender(note(ON));
    view.rerender(note(SLOW));
    expect(shown()).toContain("can't keep up");
  });
});
