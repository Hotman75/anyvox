import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { snapshot } from "../../test/snapshot";
import { calls } from "../../test/tauri";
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
});
