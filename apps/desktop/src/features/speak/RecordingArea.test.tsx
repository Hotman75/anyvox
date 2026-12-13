import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { Recording } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { useEngine } from "../../state/engine";
import { RecordingArea } from "./RecordingArea";

const READY: Recording = { state: "ready", durationMs: 65_000 };

/** `save_recording` answers `result()`; the snapshot is a ready engine's. */
const saveAnswers = (result: () => Promise<unknown>) =>
  invokeMock.mockImplementation((command) => {
    if (command === "save_recording") return result();
    return Promise.resolve(command === "get_snapshot" ? snapshot() : undefined);
  });

describe("RecordingArea", () => {
  beforeEach(() => {
    void i18n.changeLanguage("en");
    saveAnswers(() => Promise.resolve({ outcome: "cancelled" }));
  });
  afterEach(() => {
    vi.useRealTimers();
    useEngine.setState({ snapshot: null, lastError: null });
  });

  it("shows the duration while recording", () => {
    render(<RecordingArea recording={{ state: "recording", durationMs: 12_000 }} onError={() => {}} />);
    expect(screen.getByText("Recording: 0:12")).toBeTruthy();
  });

  it("reads the duration again every second while recording", () => {
    vi.useFakeTimers();
    const { unmount } = render(
      <RecordingArea recording={{ state: "recording", durationMs: 0 }} onError={() => {}} />,
    );
    act(() => void vi.advanceTimersByTime(2100));
    // The store reads the snapshot in a microtask.
    return Promise.resolve().then(() => {
      expect(calls("get_snapshot").length).toBeGreaterThanOrEqual(1);
      unmount();
    });
  });

  it("saves, then says where and opens the folder", async () => {
    saveAnswers(() => Promise.resolve({ outcome: "saved", fileName: "Anyvox 2026-12-13.wav" }));
    const view = render(<RecordingArea recording={READY} onError={() => {}} />);
    expect(screen.getByText("Recording ready")).toBeTruthy();
    expect(screen.getByText("Duration: 1:05")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect(calls("save_recording")).toEqual([undefined]);
    // The engine lets the recording go once saved.
    view.rerender(<RecordingArea recording={{ state: "empty", durationMs: 0 }} onError={() => {}} />);
    await waitFor(() => expect(screen.getByText(/Saved as Anyvox 2026-12-13.wav/)).toBeTruthy());
    await userEvent.click(screen.getByRole("button", { name: "Open the folder" }));
    expect(calls("open_recording_folder")).toEqual([undefined]);
  });

  it("keeps the recording when the save is cancelled", async () => {
    saveAnswers(() => Promise.resolve({ outcome: "cancelled" }));
    render(<RecordingArea recording={READY} onError={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect(screen.getByText("Recording ready")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("tells a failed write and keeps the recording", async () => {
    saveAnswers(() => Promise.reject("recording_disk_full"));
    render(<RecordingArea recording={READY} onError={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("The disk is full");
    expect(alert.textContent).toContain("The recording is kept");
  });

  it("deletes only once confirmed", async () => {
    render(<RecordingArea recording={READY} onError={() => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(document.activeElement?.textContent).toBe("Keep it");
    await userEvent.click(screen.getByRole("button", { name: "Keep it" }));
    expect(calls("discard_recording")).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    await userEvent.click(screen.getByRole("button", { name: "Delete the recording" }));
    expect(calls("discard_recording")).toEqual([undefined]);
  });
});
