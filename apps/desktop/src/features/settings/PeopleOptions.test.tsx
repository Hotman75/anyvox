import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { SeparationSetup } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import { AudioSection } from "./AudioSection";

const audio = (available: boolean, voicePerPerson: boolean) => (
  <AudioSection
    snapshot={snapshot((s) => {
      s.people.available = available;
      s.settings.voicePerPerson = voicePerPerson;
    })}
  />
);
const option = () => screen.queryByRole("switch", { name: "One voice per person" });

describe("PeopleOptions", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("is not offered where it cannot work", () => {
    render(audio(false, false));
    expect(option()).toBeNull();
  });

  it("tells the delay and the cost before it is turned on", async () => {
    render(audio(true, false));
    expect(screen.getByText(/half a second.*cost and limits of your key/)).toBeTruthy();
    await userEvent.click(option()!);
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
  });

  it("can still be turned off once its files are gone", async () => {
    render(audio(false, true));
    expect(screen.getByText(/files this option needs are missing/)).toBeTruthy();
    await userEvent.click(option()!);
    expect(calls("set_voice_per_person")).toEqual([{ enabled: false }]);
  });

  describe("with files to download", () => {
    const OFFERED: SeparationSetup = { downloadBytes: 45_534_893, progress: null, error: null };
    let handler: ((event: { payload: SeparationSetup }) => void) | null = null;
    const tell = (change: Partial<SeparationSetup>) =>
      act(() => handler!({ payload: { ...OFFERED, ...change } }));
    const show = async (change: Partial<SeparationSetup> = {}) => {
      listenMock.mockImplementation((channel, h) => {
        if (channel === "separation:setup") handler = h as never;
        return Promise.resolve(() => {});
      });
      invokeMock.mockImplementation((command) =>
        Promise.resolve(
          command === "separation_setup_status" ? { ...OFFERED, ...change } : undefined,
        ),
      );
      const view = render(audio(false, false));
      await screen.findByRole("heading", { name: "Several people" });
      return view;
    };
    const button = (name: string) => screen.getByRole("button", { name });

    it("tells their size and the cost, then downloads only for a click", async () => {
      await show();
      expect(screen.getByText(/only once: 46 MB/)).toBeTruthy();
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
