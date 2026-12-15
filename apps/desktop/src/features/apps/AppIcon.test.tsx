import { render, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { calls, invokeMock } from "../../test/tauri";
import { AppIcon } from "./AppIcon";

const APP = { id: "c:\\apps\\player.exe", displayName: "Player", isBrowser: false };

describe("AppIcon", () => {
  it("shows the application's own icon", async () => {
    invokeMock.mockResolvedValue("data:image/png;base64,AAAA");
    const { container } = render(<AppIcon app={APP} />);
    await waitFor(() =>
      expect(container.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA"),
    );
    expect(calls("app_icon")).toEqual([{ id: APP.id }]);
  });

  it("keeps the generic icon without one, or when it cannot be read", async () => {
    invokeMock.mockResolvedValueOnce(null).mockRejectedValueOnce("internal");
    const none = render(<AppIcon app={APP} />);
    const failed = render(<AppIcon app={{ ...APP, isBrowser: true }} />);
    await waitFor(() => expect(calls("app_icon")).toHaveLength(2));
    expect(none.container.querySelector("img")).toBeNull();
    expect(none.container.querySelector(".ico .i")).toBeTruthy();
    expect(failed.container.querySelector("img")).toBeNull();
    expect(failed.container.querySelector(".ico.web")).toBeTruthy();
  });
});
