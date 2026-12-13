import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { PaidKeyHowTo } from "./PaidKeyHowTo";

describe("How to get a paid key", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("lists the six billing steps, with no amount, and gives the focus back", async () => {
    render(<PaidKeyHowTo onOpenKeyPage={() => {}} />);
    const link = screen.getByRole("button", { name: "How do I get a paid key?" });
    await userEvent.click(link);
    const dialog = screen.getByRole("dialog", { name: "Get a paid Gemini key" });
    expect(dialog.querySelectorAll("ol.tuto > li")).toHaveLength(6);
    expect(dialog.textContent).toContain("Set up billing");
    expect(dialog.textContent).toContain("Prepay");
    expect(dialog.textContent).toContain("Postpay");
    expect(dialog.textContent).toContain("then click Check and save");
    expect(dialog.textContent).not.toMatch(/[$€£]|\d+(\.\d+)?\s?(USD|EUR)/);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close" }));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(link);
  });

  it("opens Google's key page from the guide, with no address sent", async () => {
    const open = vi.fn();
    render(<PaidKeyHowTo onOpenKeyPage={open} />);
    await userEvent.click(screen.getByRole("button", { name: "How do I get a paid key?" }));
    await userEvent.click(screen.getByRole("button", { name: "aistudio.google.com/apikey" }));
    expect(open).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("has every text in French too", async () => {
    await i18n.changeLanguage("fr");
    render(<PaidKeyHowTo onOpenKeyPage={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Comment obtenir une clé payante ?" }));
    const dialog = screen.getByRole("dialog", { name: "Obtenir une clé Gemini payante" });
    expect(dialog.textContent).not.toMatch(/apiKey\.|\{\{/);
    expect(dialog.textContent).toContain("Vérifier et enregistrer");
  });
});
