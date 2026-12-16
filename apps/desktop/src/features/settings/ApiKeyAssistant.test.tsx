import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { ApiKeys } from "../../ipc/types";
import { calls, invokeMock } from "../../test/tauri";
import { ApiKeyAssistant } from "./ApiKeyAssistant";
import { ApiKeySection } from "./ApiKeySection";

const KEY = "AIza-test-key-that-must-never-show";

const keys = (free: boolean, paid = false): ApiKeys => ({ free, paid, active: "free" });

const keyIsNowhere = () => {
  expect(document.body.innerHTML).not.toContain(KEY);
  for (const input of document.querySelectorAll("input")) expect(input.value).not.toContain(KEY);
};

describe("Gemini key", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("is sent once, then the field is emptied and nothing shows it", async () => {
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    const field = screen.getByLabelText("Gemini key") as HTMLInputElement;
    expect(field.type).toBe("password");
    await userEvent.type(field, KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    expect(calls("verify_and_store_api_key")).toEqual([{ slot: "free", key: KEY }]);
    await screen.findByText("Key accepted.");
    keyIsNowhere();
  });

  it("explains a refused key without showing it", async () => {
    invokeMock.mockImplementation((command) =>
      command === "verify_and_store_api_key"
        ? Promise.reject("api_key_rejected")
        : Promise.resolve(),
    );
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    await screen.findByText("Google refused this key.");
    keyIsNowhere();
  });

  it.each([
    ["key_verification_required", "Google wants to verify this key's project first."],
    ["billing_stopped", "Google has stopped this key's project."],
  ])("sends to Google AI Studio for %s, with the key shown nowhere", async (code, title) => {
    invokeMock.mockImplementation((command) =>
      command === "verify_and_store_api_key" ? Promise.reject(code) : Promise.resolve(),
    );
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    await screen.findByText(title);
    expect(screen.queryByText("Key accepted.")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Google AI Studio" }));
    expect(calls("open_api_key_page")).toEqual([undefined]);
    keyIsNowhere();
  });

  it("translates other failures", async () => {
    invokeMock.mockImplementation((command) =>
      command === "verify_and_store_api_key" ? Promise.reject("network") : Promise.resolve(),
    );
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    await screen.findByText(/The service cannot be reached/);
    keyIsNowhere();
  });

  it("does not confirm a key the vault refused, and says the old one is kept", async () => {
    invokeMock.mockImplementation((command) =>
      command === "verify_and_store_api_key"
        ? Promise.reject("secret_store_unavailable")
        : Promise.resolve(),
    );
    render(<ApiKeyAssistant hadKey onStart={() => {}} onDone={() => {}} onCancel={() => {}} />);
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    await screen.findByText("Your key was accepted but could not be saved.");
    expect(screen.getByRole("alert").textContent).toContain("Your previous key is kept.");
    expect(screen.queryByText("Key accepted.")).toBeNull();
    keyIsNowhere();
  });

  it("keeps \"Key accepted\" shown once the first key is present, until Done", async () => {
    let answer: () => void = () => {};
    invokeMock.mockImplementation((command) =>
      command === "verify_and_store_api_key"
        ? new Promise<void>((resolve) => (answer = resolve))
        : Promise.resolve(),
    );
    const { rerender } = render(<ApiKeySection keys={keys(false)} busy={false} />);
    await userEvent.type(screen.getByLabelText("Gemini key", { selector: "input" }), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    // The key shows as present before the command answers.
    rerender(<ApiKeySection keys={keys(true)} busy={false} />);
    answer();
    await screen.findByText("Key accepted.");
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.getByText("Key saved")).toBeTruthy();
  });

  it("opens Google's key page in the browser, with no address sent", async () => {
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "aistudio.google.com/apikey" }));
    expect(calls("open_api_key_page")).toEqual([undefined]);
    expect(screen.getByText(/and sign in\./)).toBeTruthy();
  });

  it("says when the browser could not be opened", async () => {
    invokeMock.mockImplementation((command) =>
      command === "open_api_key_page" ? Promise.reject("browser_unavailable") : Promise.resolve(),
    );
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "aistudio.google.com/apikey" }));
    expect((await screen.findByRole("alert")).textContent).toBe("The browser could not be opened.");
  });

  it("sends one key at a time", async () => {
    invokeMock.mockImplementation(() => new Promise(() => {}));
    render(<ApiKeyAssistant hadKey={false} onStart={() => {}} onDone={() => {}} />);
    const field = screen.getByLabelText("Gemini key") as HTMLInputElement;
    await userEvent.type(field, KEY);
    const form = field.closest("form")!;
    form.requestSubmit();
    // A second key arrives while the first is still checked.
    field.value = "another-key";
    form.requestSubmit();
    expect(calls("verify_and_store_api_key")).toHaveLength(1);
  });

  it("shows only that a key is stored, and asks twice before deleting it", async () => {
    invokeMock.mockImplementation(() => Promise.resolve());
    render(<ApiKeySection keys={keys(true)} busy={false} />);
    expect(screen.getByText("Key saved")).toBeTruthy();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(document.querySelector("input")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(calls("clear_api_key")).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Click again to delete" }));
    await waitFor(() => expect(calls("clear_api_key")).toEqual([{ slot: "free" }]));
  });

  it("stores the key in the paid slot once chosen, with the paid guide", async () => {
    render(<ApiKeyAssistant hadKey={false} chooseSlot onStart={() => {}} onDone={() => {}} />);
    const free = screen.getByRole("radio", { name: "Free" });
    expect(free.getAttribute("aria-checked")).toBe("true");
    expect(screen.getByRole("button", { name: "How do I get one?" })).toBeTruthy();
    await userEvent.click(screen.getByRole("radio", { name: "Paid" }));
    expect(screen.getByRole("button", { name: "How do I get a paid key?" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "How do I get one?" })).toBeNull();
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    expect(calls("verify_and_store_api_key")).toEqual([{ slot: "paid", key: KEY }]);
    await screen.findByText("Key accepted.");
    keyIsNowhere();
  });

  it("offers no slot choice unless asked, and uses the slot it is given", async () => {
    render(<ApiKeyAssistant hadKey slot="paid" onStart={() => {}} onDone={() => {}} />);
    expect(screen.queryByRole("radiogroup")).toBeNull();
    await userEvent.type(screen.getByLabelText("Gemini key"), KEY);
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    expect(calls("verify_and_store_api_key")).toEqual([{ slot: "paid", key: KEY }]);
  });
});
