import { act, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { MainWindow } from "./MainWindow";
import { useEngine } from "./state/engine";
import { snapshot } from "./test/snapshot";
import { calls, invokeMock } from "./test/tauri";

describe("MainWindow", () => {
  afterEach(() => useEngine.setState({ snapshot: null, lastError: null }));

  it("shows why a start asked outside the windows was refused", async () => {
    invokeMock.mockImplementation((command) =>
      Promise.resolve(command === "take_start_refusal" ? "recording_pending" : undefined),
    );
    useEngine.setState({ snapshot: null, lastError: null });
    render(<MainWindow />);
    expect(calls("take_start_refusal")).toEqual([]);
    act(() => useEngine.setState({ snapshot: snapshot() }));
    await waitFor(() => expect(useEngine.getState().lastError).toBe("recording_pending"));
    expect(calls("take_start_refusal")).toHaveLength(1);
  });

  it("says nothing when no start was refused", async () => {
    invokeMock.mockImplementation(() => Promise.resolve(null));
    useEngine.setState({ snapshot: snapshot(), lastError: null });
    render(<MainWindow />);
    await act(async () => {});
    expect(calls("take_start_refusal")).toHaveLength(1);
    expect(useEngine.getState().lastError).toBeNull();
  });

  it("takes the shortcut back when it loads", async () => {
    useEngine.setState({ snapshot: snapshot(), lastError: null });
    render(<MainWindow />);
    await waitFor(() => expect(calls("suspend_toggle_shortcut")).toEqual([{ suspended: false }]));
  });
});
