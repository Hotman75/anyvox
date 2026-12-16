import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Snapshot, UpdateStatus } from "../../ipc/types";
import { resetUpdateStatus, useUpdateStore } from "../../state/updates";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { updateStatus } from "../../test/update";
import { UpdateNote } from "./UpdateNote";

const onError = vi.fn();
const show = (change: Partial<UpdateStatus> = {}, engine?: (s: Snapshot) => void) => {
  useUpdateStore.setState({ status: updateStatus(change) });
  return render(<UpdateNote snapshot={snapshot(engine)} onError={onError} />);
};
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });

describe("UpdateNote", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    resetUpdateStatus();
    invokeMock.mockResolvedValue(undefined);
  });

  it("offers the version, installed or put off only when asked", async () => {
    show();
    expect(screen.getByText("Anyvox 0.2.0 is available")).toBeTruthy();
    expect(calls("install_update")).toEqual([]);
    await userEvent.click(button("Update"));
    expect(calls("install_update")).toHaveLength(1);
    await userEvent.click(button("Later"));
    expect(calls("postpone_update")).toHaveLength(1);
  });

  it.each<[string, Partial<UpdateStatus>, ((s: Snapshot) => void)?]>([
    ["nothing is offered", { stage: "none", version: null }],
    ["it was put off", { postponed: true }],
    ["translating", {}, (s) => void (s.translationEnabled = true)],
  ])("shows nothing when %s", (_name, change, engine) => {
    expect(show(change, engine).container.innerHTML).toBe("");
  });

  it("waits for a recording not saved, and says so", () => {
    show({}, (s) => void (s.recording.state = "ready"));
    const update = button("Update");
    expect(update.disabled).toBe(true);
    expect(document.getElementById(update.getAttribute("aria-describedby") ?? "")?.textContent).toBe(
      "Save or delete your recording to update.",
    );
    expect(button("Later").disabled).toBe(false);
  });

  it("shows the download, even while translating, then the installation", () => {
    show({ stage: "downloading", progress: 42 }, (s) => void (s.translationEnabled = true));
    const bar = () => screen.getByRole<HTMLProgressElement>("progressbar");
    expect(bar().value).toBe(42);
    expect(screen.getByText("42%")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
    act(() => useUpdateStore.setState({ status: updateStatus({ stage: "downloading" }) }));
    expect(bar().hasAttribute("value")).toBe(false);
    act(() => useUpdateStore.setState({ status: updateStatus({ stage: "installing" }) }));
    expect(screen.getByText("Installing: Anyvox will close, then open again.")).toBeTruthy();
  });

  it("keeps the keyboard where the button was", async () => {
    show();
    await userEvent.click(button("Update"));
    act(() => useUpdateStore.setState({ status: updateStatus({ stage: "downloading" }) }));
    expect(document.activeElement?.contains(screen.getByRole("progressbar"))).toBe(true);
    expect(document.activeElement).not.toBe(document.body);
  });

  it("tells why it failed and tries again", async () => {
    show({ error: "update_untrusted" });
    expect(screen.getByText(/does not come from Anyvox/)).toBeTruthy();
    await userEvent.click(button("Try again"));
    expect(calls("install_update")).toHaveLength(1);
  });

  it("reports a refusal", async () => {
    invokeMock.mockRejectedValue("update_blocked");
    show();
    await userEvent.click(button("Update"));
    await waitFor(() => expect(onError).toHaveBeenCalledWith("update_blocked"));
  });
});
