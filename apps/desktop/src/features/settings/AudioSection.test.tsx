import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { Device, Snapshot } from "../../ipc/types";
import { snapshot } from "../../test/snapshot";
import { calls, invokeMock } from "../../test/tauri";
import { AudioSection } from "./AudioSection";

const render_ = (id: string, name: string, kind: Device["kind"] = "physical"): Device => ({
  id,
  name,
  flow: "render",
  kind,
  isDefault: false,
});

const withDevices = (s: Snapshot) => {
  s.devices.render = [render_("hp-1", "USB headset"), render_("cable", "CABLE Input", "virtual")];
  s.devices.apps = [
    { id: "app-1", displayName: "Call app one", isBrowser: false },
    { id: "app-2", displayName: "Music player", isBrowser: false },
  ];
};

const option = (name: string) => screen.getByRole("option", { name });

const WITHOUT_HEADPHONES =
  "Without headphones: mute the microphone while the translation plays";

describe("AudioSection", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("offers to install the cable only while it is missing", async () => {
    invokeMock.mockImplementation((command) =>
      Promise.resolve(
        command === "cable_setup_status" ? { shipped: true, presence: "absent" } : undefined,
      ),
    );
    const view = render(<AudioSection snapshot={snapshot()} />);
    expect(await screen.findByRole("button", { name: "Install VB-CABLE" })).toBeTruthy();
    const ready = snapshot((s) => {
      s.devices.virtualMic = { status: "ready", renderDevice: "cable-in", isDefaultMicrophone: false };
    });
    view.rerender(<AudioSection snapshot={ready} />);
    expect(screen.queryByRole("button", { name: "Install VB-CABLE" })).toBeNull();
  });

  it("chooses the headphones among physical outputs, Windows' by default", async () => {
    render(<AudioSection snapshot={snapshot(withDevices)} />);
    await userEvent.click(screen.getByRole("button", { name: /^Headphones/ }));
    expect(screen.queryByRole("option", { name: "CABLE Input" })).toBeNull();
    await userEvent.click(option("USB headset"));
    expect(calls("select_headphones")).toEqual([{ id: "hp-1" }]);
  });

  it("tells when the saved headphones are not connected", () => {
    render(<AudioSection snapshot={snapshot((s) => (s.settings.headphones = "gone"))} />);
    expect(screen.getByRole("button", { name: /^Headphones/ }).textContent).toContain(
      "Saved headphones not connected",
    );
  });

  it("lists the apps playing sound, in the engine's order, and chooses one", async () => {
    render(<AudioSection snapshot={snapshot(withDevices)} />);
    await userEvent.click(screen.getByRole("button", { name: /^Call app/ }));
    const names = screen.getAllByRole("option").map((o) => o.textContent);
    expect(names).toEqual(["None", "Call app one", "Music player"]);
    await userEvent.click(option("Call app one"));
    expect(calls("select_call_app")).toEqual([{ id: "app-1" }]);
  });

  it("follows the list when an app starts playing sound", () => {
    const view = render(<AudioSection snapshot={snapshot()} />);
    expect(screen.getByText("Start your call: apps playing sound show up here")).toBeTruthy();
    view.rerender(<AudioSection snapshot={snapshot(withDevices)} />);
    expect(screen.getByText("The one whose sound Anyvox translates")).toBeTruthy();
  });

  it("stops capturing any app with None", async () => {
    render(
      <AudioSection
        snapshot={snapshot((s) => {
          withDevices(s);
          s.settings.callApp = "app-1";
        })}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: /^Call app/ }));
    await userEvent.click(option("None"));
    expect(calls("select_call_app")).toEqual([{ id: null }]);
  });

  it("tells when the chosen app plays no sound for now", () => {
    render(<AudioSection snapshot={snapshot((s) => (s.settings.callApp = "closed"))} />);
    expect(screen.getByRole("button", { name: /^Call app/ }).textContent).toContain(
      "Chosen app, silent for now",
    );
  });

  it("asks not to turn the call app down in the Windows mixer", () => {
    render(<AudioSection snapshot={snapshot()} />);
    expect(
      screen.getByText(/Don't turn down your call app in the Windows volume mixer/),
    ).toBeTruthy();
  });

  it("explains that Windows 11 is needed to translate the other person", () => {
    render(<AudioSection snapshot={snapshot((s) => (s.devices.appCaptureSupported = false))} />);
    expect(screen.getByText(/translating the other person's voice needs Windows 11/)).toBeTruthy();
    expect(screen.getByText("Not supported")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Call app/ })).toBeNull();
    expect(screen.queryByText(/Don't turn down your call app/)).toBeNull();
  });

  it("has no switch for the sides of a call: the main window chooses them", () => {
    render(<AudioSection snapshot={snapshot()} />);
    expect(screen.getAllByRole("switch").map((e) => e.getAttribute("aria-labelledby"))).toEqual([
      "a-band",
      "a-typed",
      "a-hp",
      "a-speak-echo",
    ]);
  });

  describe("Speak mode", () => {
    const speakingLive = (s: Snapshot) => {
      s.mode = "speak";
      s.translationEnabled = true;
    };

    it("chooses a file, the cable only once installed", async () => {
      render(<AudioSection snapshot={snapshot()} />);
      expect(screen.getByRole("heading", { name: "Speak mode" })).toBeTruthy();
      const output = screen.getByRole("radiogroup", { name: "Output" });
      expect((within(output).getByRole("radio", { name: "Cable" }) as HTMLButtonElement).disabled).toBe(
        true,
      );
      await userEvent.click(within(output).getByRole("radio", { name: "File" }));
      expect(calls("set_speak_output")).toEqual([{ output: { kind: "file" } }]);
    });

    it("locks the output and the playback while Speak translates", () => {
      render(<AudioSection snapshot={snapshot(speakingLive)} />);
      const output = screen.getByRole("radiogroup", { name: "Output" });
      for (const r of within(output).getAllByRole("radio")) {
        expect((r as HTMLButtonElement).disabled).toBe(true);
      }
      expect(screen.getAllByText(/cannot change while translating/).length).toBeGreaterThan(0);
      // The echo guard stays changeable.
      expect(
        (screen.getByRole("switch", { name: WITHOUT_HEADPHONES }) as HTMLButtonElement)
          .disabled,
      ).toBeFalsy();
    });

    it("keeps the output changeable while another mode translates", () => {
      render(<AudioSection snapshot={snapshot((s) => (s.translationEnabled = true))} />);
      const output = screen.getByRole("radiogroup", { name: "Output" });
      expect((within(output).getByRole("radio", { name: "File" }) as HTMLButtonElement).disabled).toBe(
        false,
      );
    });

    it("turns the echo guard off with headphones", async () => {
      render(<AudioSection snapshot={snapshot()} />);
      const sw = screen.getByRole("switch", { name: WITHOUT_HEADPHONES });
      expect(sw.getAttribute("aria-checked")).toBe("true");
      await userEvent.click(sw);
      expect(calls("set_speak_echo_guard")).toEqual([{ enabled: false }]);
    });
  });

  it("names the devices behind the Windows default", () => {
    render(
      <AudioSection
        snapshot={snapshot((s) => {
          withDevices(s);
          s.devices.inUse.microphone = { id: "mic-1", name: "Realtek mic" };
          s.devices.render[0]!.isDefault = true;
        })}
      />,
    );
    expect(screen.getByRole("button", { name: /^Microphone/ }).textContent).toContain(
      "Windows default · Realtek mic",
    );
    expect(screen.getByRole("button", { name: /^Headphones/ }).textContent).toContain(
      "Windows default · USB headset",
    );
  });

  it("sets the volume of the original once the move ends", () => {
    render(<AudioSection snapshot={snapshot()} />);
    const volume = screen.getByRole("slider", { name: "Original volume during the translation" });
    fireEvent.change(volume, { target: { value: "40" } });
    fireEvent.pointerUp(volume);
    expect(calls("set_original_volume")).toEqual([{ percent: 40 }]);
  });

  it("sets the translation volume once the move ends", () => {
    render(<AudioSection snapshot={snapshot()} />);
    const volume = screen.getByRole("slider", { name: "Translation volume" });
    expect(volume.getAttribute("aria-valuetext")).toBe("100%");
    fireEvent.change(volume, { target: { value: "60" } });
    fireEvent.pointerUp(volume);
    expect(calls("set_translation_volume")).toEqual([{ percent: 60 }]);
  });

  it("switches the speaker mode", async () => {
    render(<AudioSection snapshot={snapshot()} />);
    await userEvent.click(screen.getByRole("switch", { name: /^Call without headphones/ }));
    expect(calls("set_speaker_mode")).toEqual([{ enabled: true }]);
  });

  it("is written in French too", () => {
    void i18n.changeLanguage("fr");
    render(<AudioSection snapshot={snapshot()} />);
    expect(screen.getByText("Casque")).toBeTruthy();
    expect(screen.getByText("Application d'appel")).toBeTruthy();
    expect(screen.getByRole("slider", { name: "Volume de la traduction" }).getAttribute("aria-valuetext")).toBe("100 %");
    expect(screen.getByText("Appel sans casque : couper le micro pendant la traduction")).toBeTruthy();
  });
});
