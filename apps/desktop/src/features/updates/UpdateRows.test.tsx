import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { UpdateStatus } from "../../ipc/types";
import type { UpdateBlock } from "../../lib/updateStatus";
import { resetUpdateStatus, useUpdateStore } from "../../state/updates";
import { calls, invokeMock } from "../../test/tauri";
import { updateStatus } from "../../test/update";
import { UpdateRows } from "./UpdateRows";

const show = (status: UpdateStatus | null, block: UpdateBlock | null = null, enabled = true) => {
  useUpdateStore.setState({ status });
  return render(<UpdateRows enabled={enabled} block={block} run={vi.fn()} />);
};
const check = () => screen.getByRole<HTMLButtonElement>("switch", { name: "Look for updates" });

describe("UpdateRows", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    resetUpdateStatus();
    invokeMock.mockResolvedValue(undefined);
  });

  it("turns the search off and on", async () => {
    const { unmount } = show(null);
    await userEvent.click(check());
    unmount();
    show(null, null, false);
    await userEvent.click(check());
    expect(calls("set_check_updates")).toEqual([{ enabled: false }, { enabled: true }]);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  });

  it("has nothing to look for in a copy that was not installed", () => {
    show(updateStatus({ supported: false, stage: "none", version: null }));
    expect(check().disabled).toBe(true);
    expect(check().getAttribute("aria-checked")).toBe("false");
    expect(screen.getByText("Only for Anyvox set up with its installer.")).toBeTruthy();
  });

  it("still installs a version put off", async () => {
    show(updateStatus({ postponed: true }));
    expect(screen.getByText("Anyvox 0.2.0 is available")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(calls("install_update")).toHaveLength(1);
  });

  it("waits for the end of the translation", () => {
    show(updateStatus(), "translation");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Update" }).disabled).toBe(true);
    expect(screen.getByText("Stop translating or trying your voice to update.")).toBeTruthy();
  });

  it("reads a failure out", () => {
    show(updateStatus({ error: "update_failed" }));
    expect(screen.getByRole("status").textContent).toBe(
      "The update could not be installed. Try again.",
    );
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("shows the download", () => {
    show(updateStatus({ stage: "downloading", progress: 7 }));
    expect(screen.getByRole<HTMLProgressElement>("progressbar").value).toBe(7);
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  });
});
