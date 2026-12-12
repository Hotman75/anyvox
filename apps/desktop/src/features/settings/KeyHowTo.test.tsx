import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { KeyHowTo } from "./KeyHowTo";

describe("How to get a key", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("opens a step-by-step guide and closes it with Escape, giving the focus back", async () => {
    render(<KeyHowTo onOpenKeyPage={() => {}} />);
    const link = screen.getByRole("button", { name: "How do I get one?" });
    await userEvent.click(link);
    const dialog = screen.getByRole("dialog", { name: "Get your free Gemini key" });
    expect(dialog.querySelectorAll("ol.tuto > li")).toHaveLength(6);
    expect(dialog.textContent).toContain("Create API key");
    expect(dialog.textContent).toContain("click the Gemini key field");
    expect(dialog.textContent).toContain("then Check and save");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close" }));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(link);
  });

  it("opens Google's key page from the guide", async () => {
    const open = vi.fn();
    render(<KeyHowTo onOpenKeyPage={open} />);
    await userEvent.click(screen.getByRole("button", { name: "How do I get one?" }));
    await userEvent.click(screen.getByRole("button", { name: "aistudio.google.com/apikey" }));
    expect(open).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the focus inside the guide", async () => {
    render(<KeyHowTo onOpenKeyPage={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "How do I get one?" }));
    const dialog = screen.getByRole("dialog");
    for (let i = 0; i < 6; i++) {
      await userEvent.tab();
      expect(dialog.contains(document.activeElement)).toBe(true);
    }
    await userEvent.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("still closes with Escape after a click on its text", async () => {
    render(<KeyHowTo onOpenKeyPage={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "How do I get one?" }));
    await userEvent.click(screen.getByText("Sign in with Google"));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("has every text in French too", async () => {
    await i18n.changeLanguage("fr");
    render(<KeyHowTo onOpenKeyPage={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Comment faire ?" }));
    const dialog = screen.getByRole("dialog", { name: "Obtenir ta clé Gemini gratuite" });
    expect(dialog.textContent).not.toMatch(/apiKey\.|\{\{/);
    expect(dialog.textContent).toContain("Vérifier et enregistrer");
  });
});
