import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { calls } from "../../test/tauri";
import { PauseButton } from "./PauseButton";

describe("PauseButton", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("pauses while translating", async () => {
    render(<PauseButton paused={false} className="pause-btn" />);
    await userEvent.click(screen.getByRole("button", { name: "Pause translation" }));
    expect(calls("set_translation_paused")).toEqual([{ paused: true }]);
  });

  it("resumes while paused, its name saying so", async () => {
    render(<PauseButton paused className="pause-btn" />);
    const button = screen.getByRole("button", { name: "Resume translation" });
    expect(button.classList.contains("paused")).toBe(true);
    await userEvent.click(button);
    expect(calls("set_translation_paused")).toEqual([{ paused: false }]);
  });

  it("is named in French too", () => {
    void i18n.changeLanguage("fr");
    render(<PauseButton paused={false} className="pause-btn" />);
    expect(screen.getByRole("button", { name: "Mettre la traduction en pause" })).toBeTruthy();
  });
});
