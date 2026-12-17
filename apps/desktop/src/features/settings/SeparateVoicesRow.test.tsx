import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { snapshot } from "../../test/snapshot";
import type { SeparationSetup } from "../../ipc/types";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import { AudioSection } from "./AudioSection";

const audio = (available: boolean, separateVoices: boolean) => (
  <AudioSection
    snapshot={snapshot((s) => {
      s.separation.available = available;
      s.settings.separateVoices = separateVoices;
    })}
  />
);
const option = () => screen.queryByRole("switch", { name: "Separate the voices" });

describe("SeparateVoicesRow", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("is not offered where it cannot work", () => {
    render(audio(false, false));
    expect(option()).toBeNull();
  });

  it("tells the delay and the cost before it is turned on", async () => {
    render(audio(true, false));
    expect(screen.getByText(/half a second later.*cost and limits of your key/)).toBeTruthy();
    await userEvent.click(option()!);
    expect(calls("set_separate_voices")).toEqual([{ enabled: true }]);
  });

  it("can still be turned off once its files are gone", async () => {
    render(audio(false, true));
    expect(screen.getByText(/files needed to separate voices are missing/)).toBeTruthy();
    await userEvent.click(option()!);
    expect(calls("set_separate_voices")).toEqual([{ enabled: false }]);
  });

  describe("with files to download", () => {
    const OFFERED: SeparationSetup = { downloadBytes: 37_404_858, progress: null, error: null };
    let tell: (change: Partial<SeparationSetup>) => void = () => {};
    const show = async (change: Partial<SeparationSetup> = {}, available = false) => {
      listenMock.mockImplementation((channel, handler) => {
        if (channel === "separation:setup") {
          tell = (next) =>
            act(() => handler({ event: channel, id: 1, payload: { ...OFFERED, ...next } } as never));
        }
        return Promise.resolve(() => {});
      });
      invokeMock.mockImplementation((command) =>
        Promise.resolve(command === "separation_setup_status" ? { ...OFFERED, ...change } : undefined),
      );
      const view = render(audio(available, false));
      await screen.findByRole("heading", { name: "Two people at once" });
      return view;
    };
    const button = (name: string) => screen.getByRole("button", { name });

    it("tells their size and the cost, then downloads only for a click", async () => {
      await show();
      expect(screen.getByText(/only once: 37 MB/)).toBeTruthy();
      expect(screen.getByText(/cost and limits of your key/)).toBeTruthy();
      expect(option()).toBeNull();
      expect(calls("install_separation")).toHaveLength(0);
      await userEvent.click(button("Download and turn on"));
      expect(calls("install_separation")).toHaveLength(1);
    });

    it("shows the download, which can be given up", async () => {
      await show();
      tell({ progress: 42 });
      expect(screen.getByRole("progressbar").getAttribute("value")).toBe("42");
      await userEvent.click(button("Cancel"));
      expect(calls("cancel_separation_install")).toHaveLength(1);
      expect(button("Cancel").hasAttribute("disabled")).toBe(true);
      tell({});
      expect(button("Download and turn on")).toBeTruthy();
    });

    it("says why it failed, and where Microsoft's component is", async () => {
      await show({ error: "separation_unreachable" });
      expect(screen.getByRole("alert").textContent).toMatch(/internet connection/);
      expect(button("Try again")).toBeTruthy();
      tell({ error: "separation_needs_visual_cpp" });
      await userEvent.click(button("Open Microsoft's page"));
      expect(calls("open_visual_cpp_page")).toHaveLength(1);
    });

    it("leaves only the option once they are there", async () => {
      const view = await show();
      view.rerender(audio(true, true));
      expect(option()).toBeTruthy();
      expect(screen.queryByText(/only once/)).toBeNull();
    });
  });
});
