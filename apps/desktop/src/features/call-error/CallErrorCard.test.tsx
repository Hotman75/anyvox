import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { CallErrorCard } from "./CallErrorCard";

describe("CallErrorCard", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("offers to try again without Internet", async () => {
    const onAction = vi.fn();
    render(<CallErrorCard cause="internet" onAction={onAction} />);
    const card = screen.getByRole("alert");
    expect(card.textContent).toContain("Translation impossible");
    expect(card.textContent).toContain("No Internet connection");
    expect(card.textContent).toContain("Check your Wi-Fi or your cable, then try again.");
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onAction).toHaveBeenCalledWith({ kind: "retry" });
  });

  it("offers to try again when Google does not answer", async () => {
    const onAction = vi.fn();
    render(<CallErrorCard cause="service" onAction={onAction} />);
    expect(screen.getByRole("alert").textContent).toContain("Google's service is not answering");
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onAction).toHaveBeenCalledWith({ kind: "retry" });
  });

  it.each([
    ["verification", "Google wants to verify your key's project first"],
    ["billing", "Google has stopped your key's project"],
  ] as const)("leads to Google AI Studio, then to a new try (%s)", async (cause, text) => {
    const onAction = vi.fn();
    render(<CallErrorCard cause={cause} onAction={onAction} />);
    const card = screen.getByRole("alert");
    expect(card.textContent).toContain(text);
    expect(card.textContent).toContain("Google AI Studio");
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onAction).toHaveBeenCalledWith({ kind: "retry" });
  });

  it("has no button when nothing can be done in Anyvox (region)", () => {
    render(<CallErrorCard cause="region" onAction={() => {}} />);
    expect(screen.getByRole("alert").textContent).toContain(
      "The translation service is not offered in your region",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("leads to the languages when one is not supported", async () => {
    const onAction = vi.fn();
    render(<CallErrorCard cause="language" onAction={onAction} />);
    await userEvent.click(screen.getByRole("button", { name: "Change languages" }));
    expect(onAction).toHaveBeenCalledWith({ kind: "languages" });
  });

  it("is written in French too", () => {
    void i18n.changeLanguage("fr");
    render(<CallErrorCard cause="internet" onAction={() => {}} />);
    expect(screen.getByRole("alert").textContent).toContain("Pas de connexion à Internet");
    expect(screen.getByRole("button", { name: "Réessayer" })).toBeTruthy();
  });
});
