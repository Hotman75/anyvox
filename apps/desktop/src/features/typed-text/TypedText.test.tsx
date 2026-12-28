import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import { useEngine } from "../../state/engine";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { TypedTranslator } from "./translator";
import { TypedText } from "./TypedText";

const FR_EN = { mine: "fr", theirs: "en" };

describe("TypedText", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("translates with Enter, then copies", async () => {
    invokeMock.mockResolvedValue({ status: "translated", text: "scaffolding" });
    const user = userEvent.setup();
    const copy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
    render(<TypedText languages={FR_EN} activeKey="free" translator={new TypedTranslator()} />);
    const field = screen.getByLabelText("Translate a word or a sentence");
    await user.type(field, "échafaudage{Enter}");
    expect(await screen.findByText("scaffolding")).toBeTruthy();
    expect(calls("translate_typed_text")).toContainEqual({ text: "échafaudage" });
    expect((field as HTMLTextAreaElement).value).toBe("échafaudage");
    await user.click(screen.getByRole("button", { name: "Copy the translation" }));
    expect(copy).toHaveBeenCalledWith("scaffolding");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("says when the copy failed", async () => {
    invokeMock.mockResolvedValue({ status: "translated", text: "word" });
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("denied"));
    render(<TypedText languages={FR_EN} activeKey="free" translator={new TypedTranslator()} />);
    await user.type(screen.getByRole("textbox"), "mot{Enter}");
    await user.click(await screen.findByRole("button", { name: "Copy the translation" }));
    expect(await screen.findByRole("button", { name: "Could not copy" })).toBeTruthy();
  });

  it("says why there is no translation", async () => {
    invokeMock.mockResolvedValue({ status: "refused", code: "text_refused", retryAfterMs: null });
    render(<TypedText languages={FR_EN} activeKey="free" translator={new TypedTranslator()} />);
    await userEvent.type(screen.getByRole("textbox"), "mot{Enter}");
    expect(await screen.findByText(i18n.t("errors.text_refused"))).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("asks for the consent on the spot, then translates what was typed", async () => {
    let accepted = false;
    const consent = (consentAccepted: boolean) =>
      useEngine.setState({ snapshot: snapshot((s) => void (s.settings.consentAccepted = consentAccepted)) });
    consent(false);
    invokeMock.mockImplementation((command) => {
      if (command === "set_consent_accepted") {
        accepted = true;
        consent(true);
      }
      if (command !== "translate_typed_text") return Promise.resolve(undefined);
      return accepted
        ? Promise.resolve({ status: "translated", text: "word" })
        : Promise.reject("consent_missing");
    });
    render(<TypedText languages={FR_EN} activeKey="free" translator={new TypedTranslator()} />);
    await userEvent.type(screen.getByRole("textbox"), "mot{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "I agree" }));
    expect(await screen.findByText("word")).toBeTruthy();
    expect(calls("set_consent_accepted")).toEqual([{ accepted: true }]);
    expect(screen.queryByRole("button", { name: "I agree" })).toBeNull();
  });

  it("waits for the languages", () => {
    render(<TypedText languages={null} activeKey="free" translator={new TypedTranslator()} />);
    const field = screen.getByRole<HTMLTextAreaElement>("textbox");
    expect(field.disabled).toBe(true);
    expect(field.placeholder).toBe("Choose both languages first");
  });
});
