import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
import { GeneralSection } from "./GeneralSection";

describe("GeneralSection", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("chooses the look of the floating bubble", async () => {
    render(<GeneralSection settings={snapshot().settings} />);
    const looks = within(screen.getByRole("radiogroup", { name: "Floating bubble" }));
    expect(looks.getByRole("radio", { name: "Normal" }).getAttribute("aria-checked")).toBe("true");
    await userEvent.click(looks.getByRole("radio", { name: "Compact" }));
    expect(calls("set_bubble_style")).toEqual([{ style: "compact" }]);
  });
});
