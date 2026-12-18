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

describe("PeopleOptions", () => {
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
    expect(screen.getByText(/files this option needs are missing/)).toBeTruthy();
    await userEvent.click(option()!);
    expect(calls("set_separate_voices")).toEqual([{ enabled: false }]);
  });

  it("offers a voice per person beside it, with its own cost", async () => {
    render(
      <AudioSection
        snapshot={snapshot((s) => {
          s.separation.available = true;
          s.people.available = true;
        })}
      />,
    );
    expect(screen.getByText(/Turning one on turns the other off/)).toBeTruthy();
    expect(screen.getByText(/Each change of speaker adds a few seconds/)).toBeTruthy();
    await userEvent.click(screen.getByRole("switch", { name: "One voice per person" }));
    expect(calls("set_voice_per_person")).toEqual([{ enabled: true }]);
    expect(calls("set_separate_voices")).toEqual([]);
  });

  describe("with files to download", () => {
    const OFFERED: SeparationSetup = {
      option: "separateVoices",
      downloadBytes: 37_404_858,
      progress: null,
      error: null,
    };
    let handlers: ((event: { payload: SeparationSetup }) => void)[] = [];
    // Both options listen to the same channel.
    const tell = (change: Partial<SeparationSetup>) =>
      act(() => handlers.forEach((handler) => handler({ payload: { ...OFFERED, ...change } })));
    const show = async (change: Partial<SeparationSetup> = {}, available = false) => {
      handlers = [];
      listenMock.mockImplementation((channel, handler) => {
        if (channel === "separation:setup") handlers.push(handler as never);
        return Promise.resolve(() => {});
      });
      invokeMock.mockImplementation((command, args) =>
        Promise.resolve(
          command === "separation_setup_status" &&
            (args as { option: string }).option === "separateVoices"
            ? { ...OFFERED, ...change }
            : undefined,
        ),
      );
      const view = render(audio(available, false));
      await screen.findByRole("heading", { name: "Several people" });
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
      expect(calls("install_separation")).toEqual([{ option: "separateVoices" }]);
    });

    it("shows the download, which can be given up", async () => {
      await show();
      tell({ progress: 42 });
      expect(screen.getByRole("progressbar").getAttribute("value")).toBe("42");
      await userEvent.click(button("Cancel"));
      expect(calls("cancel_separation_install")).toEqual([{ option: "separateVoices" }]);
      expect(button("Cancel").hasAttribute("disabled")).toBe(true);
      tell({});
      expect(button("Download and turn on")).toBeTruthy();
    });

    it("ignores the download of the other option, and waits for its end", async () => {
      await show();
      tell({ option: "voicePerPerson", downloadBytes: 45_000_000, progress: 10 });
      const separate = button("Download and turn on");
      expect(separate.hasAttribute("disabled")).toBe(true);
      expect(screen.getAllByRole("progressbar")).toHaveLength(1);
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
