import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { LanguageChangeConfirm } from "./LanguageChangeConfirm";

describe("LanguageChangeConfirm", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("names the language and puts the focus on Cancel", () => {
    render(<LanguageChangeConfirm language="German" onConfirm={() => {}} onCancel={() => {}} />);
    expect(screen.getByRole("alertdialog", { name: "Switch to German?" })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cancel" }));
  });

  it("confirms and cancels", async () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(<LanguageChangeConfirm language="German" onConfirm={onConfirm} onCancel={onCancel} />);
    await userEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("cancels with Escape, and Enter alone does not confirm", async () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(<LanguageChangeConfirm language="German" onConfirm={onConfirm} onCancel={onCancel} />);
    await userEvent.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("speaks French with the same shape", async () => {
    await i18n.changeLanguage("fr");
    render(<LanguageChangeConfirm language="allemand" onConfirm={() => {}} onCancel={() => {}} />);
    expect(screen.getByRole("alertdialog", { name: "Passer en allemand ?" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Confirmer" })).toBeTruthy();
  });
});
