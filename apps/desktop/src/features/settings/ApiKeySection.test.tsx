import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { ApiKeys } from "../../ipc/types";
import { calls, invokeMock } from "../../test/tauri";
import { ApiKeySection } from "./ApiKeySection";

const radio = (name: string) => screen.getByRole("radio", { name }) as HTMLButtonElement;

describe("Free and paid keys", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    invokeMock.mockImplementation(() => Promise.resolve());
  });

  it("cannot choose a slot that holds no key", () => {
    const keys: ApiKeys = { free: true, paid: false, active: "free" };
    render(<ApiKeySection keys={keys} busy={false} />);
    expect(radio("Free").disabled).toBe(false);
    expect(radio("Free").getAttribute("aria-checked")).toBe("true");
    expect(radio("Paid").disabled).toBe(true);
    expect(screen.getByText("Applies from the next connection")).toBeTruthy();
    // The paid group offers to add one.
    expect(screen.getByRole("button", { name: "Add" })).toBeTruthy();
  });

  it("switches to the paid key on demand", async () => {
    const keys: ApiKeys = { free: true, paid: true, active: "free" };
    render(<ApiKeySection keys={keys} busy={false} />);
    await userEvent.click(radio("Paid"));
    expect(calls("select_api_key")).toEqual([{ slot: "paid" }]);
  });

  it("locks the choice while translating or trying the voice", async () => {
    const keys: ApiKeys = { free: true, paid: true, active: "paid" };
    render(<ApiKeySection keys={keys} busy />);
    expect(radio("Free").disabled).toBe(true);
    expect(radio("Paid").disabled).toBe(true);
    // On the choice, then on Replace and Delete of the key in use.
    expect(screen.getAllByText("Stop translating or trying your voice first")).toHaveLength(3);
    await userEvent.click(radio("Free"));
    expect(calls("select_api_key")).toEqual([]);
  });

  it("locks Replace and Delete of the key in use only, while busy", () => {
    const keys: ApiKeys = { free: true, paid: true, active: "paid" };
    render(<ApiKeySection keys={keys} busy />);
    const paid = screen.getByRole("group", { name: "Paid key" });
    const free = screen.getByRole("group", { name: "Free key" });
    for (const name of ["Replace", "Delete"]) {
      expect((within(paid).getByRole("button", { name }) as HTMLButtonElement).disabled).toBe(true);
      expect((within(free).getByRole("button", { name }) as HTMLButtonElement).disabled).toBe(
        false,
      );
    }
    expect(within(paid).getAllByText("Stop translating or trying your voice first")).toHaveLength(
      2,
    );
  });

  it("leaves the assistant once a key shows up after a failed check", async () => {
    invokeMock.mockImplementation((command: string) =>
      command === "verify_and_store_api_key" ? Promise.reject("network") : Promise.resolve(),
    );
    const none: ApiKeys = { free: false, paid: false, active: "free" };
    const { rerender } = render(<ApiKeySection keys={none} busy={false} />);
    await userEvent.type(screen.getByLabelText("Gemini key", { selector: "input" }), "a-key");
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    await screen.findByRole("alert");
    rerender(<ApiKeySection keys={{ free: true, paid: false, active: "free" }} busy={false} />);
    expect(screen.queryByLabelText("Gemini key", { selector: "input" })).toBeNull();
    expect(screen.getByRole("button", { name: "Replace" })).toBeTruthy();
  });

  it("adds a paid key in its own slot, and can cancel", async () => {
    const keys: ApiKeys = { free: true, paid: false, active: "free" };
    render(<ApiKeySection keys={keys} busy={false} />);
    await userEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(screen.getByRole("heading", { name: "Paid key" })).toBeTruthy();
    expect(screen.queryByRole("radiogroup")).toBeNull();
    await userEvent.type(screen.getByLabelText("Gemini key", { selector: "input" }), "a-paid-key");
    await userEvent.click(screen.getByRole("button", { name: "Check and save" }));
    expect(calls("verify_and_store_api_key")).toEqual([{ slot: "paid", key: "a-paid-key" }]);
    await userEvent.click(await screen.findByRole("button", { name: "Done" }));
    expect(screen.getByRole("radiogroup")).toBeTruthy();
  });

  it("deletes the key of the right slot, asking twice", async () => {
    const keys: ApiKeys = { free: false, paid: true, active: "paid" };
    render(<ApiKeySection keys={keys} busy={false} />);
    const paid = screen.getByRole("group", { name: "Paid key" });
    expect(paid.textContent).toContain("Key saved");
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    await userEvent.click(screen.getByRole("button", { name: "Click again to delete" }));
    await waitFor(() => expect(calls("clear_api_key")).toEqual([{ slot: "paid" }]));
  });

  it("shows the assistant with a free or paid choice when no key is stored", () => {
    const keys: ApiKeys = { free: false, paid: false, active: "free" };
    render(<ApiKeySection keys={keys} busy={false} />);
    expect(screen.getByLabelText("Gemini key", { selector: "input" })).toBeTruthy();
    expect(radio("Free").getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText("Free or paid?")).toBeTruthy();
  });

  it("opens the paid key guide from the paid group", async () => {
    const keys: ApiKeys = { free: true, paid: false, active: "free" };
    render(<ApiKeySection keys={keys} busy={false} />);
    await userEvent.click(screen.getByRole("button", { name: "How do I get a paid key?" }));
    const dialog = screen.getByRole("dialog", { name: "Get a paid Gemini key" });
    expect(dialog.querySelectorAll("ol.tuto > li")).toHaveLength(6);
  });
});
