import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { calls } from "../../test/tauri";
import { TitleBar } from "./TitleBar";

describe("TitleBar", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("switches the main window to the floating bubble", async () => {
    render(<TitleBar variant="main" />);
    const button = screen.getByRole("button", { name: "Floating mode" });
    expect(button.getAttribute("title")).toBe("Floating mode");
    await userEvent.click(button);
    expect(calls("show_bubble_window")).toEqual([undefined]);
  });

  it("has no floating mode in the settings window", () => {
    render(<TitleBar variant="settings" />);
    expect(screen.queryByRole("button", { name: "Floating mode" })).toBeNull();
  });
});
