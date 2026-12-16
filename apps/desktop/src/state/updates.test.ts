import { beforeEach, describe, expect, it } from "vitest";
import { invokeMock, listenMock } from "../test/tauri";
import { updateStatus } from "../test/update";
import { loadUpdateStatus, resetUpdateStatus, useUpdateStore } from "./updates";

const status = () => useUpdateStore.getState().status;

describe("update status", () => {
  let tell: (payload: unknown) => void = () => {};
  beforeEach(() => {
    resetUpdateStatus();
    listenMock.mockImplementation((_channel, handler) => {
      tell = (payload) => handler({ event: "updates:status", id: 1, payload } as never);
      return Promise.resolve(() => {});
    });
  });

  it("is asked once, then follows the changes", async () => {
    invokeMock.mockResolvedValue(updateStatus({ stage: "none", version: null }));
    await Promise.all([loadUpdateStatus(), loadUpdateStatus()]);
    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(status()?.stage).toBe("none");
    tell(updateStatus());
    expect(status()?.stage).toBe("available");
  });

  it("keeps a change told before the first answer", async () => {
    invokeMock.mockImplementation(() => {
      tell(updateStatus({ stage: "downloading" }));
      return Promise.resolve(updateStatus());
    });
    await loadUpdateStatus();
    expect(status()?.stage).toBe("downloading");
  });

  it("stays unknown when the shell does not answer", async () => {
    listenMock.mockRejectedValue("no");
    invokeMock.mockRejectedValue("no");
    await loadUpdateStatus();
    expect(status()).toBeNull();
  });
});
