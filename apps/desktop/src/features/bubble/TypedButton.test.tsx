import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { calls, invokeMock, listenMock } from "../../test/tauri";
import { TypedButton } from "./TypedButton";

const button = () => screen.getByRole("button", { name: "Translate a word or a sentence" });
const pressed = () => button().getAttribute("aria-pressed");

describe("TypedButton", () => {
  let tell: (open: boolean) => void = () => {};

  beforeEach(() => {
    void i18n.changeLanguage("en");
    listenMock.mockImplementation((_name, handler) => {
      tell = (open) => act(() => handler({ payload: open } as never));
      return Promise.resolve(() => {});
    });
  });

  it("shows whether the window is open, from the start and as it changes", async () => {
    invokeMock.mockImplementation((command) => Promise.resolve(command === "typed_window_open"));
    render(<TypedButton />);
    await waitFor(() => expect(pressed()).toBe("true"));
    tell(false);
    expect(pressed()).toBe("false");
    tell(true);
    expect(pressed()).toBe("true");
  });

  it("opens or closes the window", async () => {
    invokeMock.mockImplementation(() => Promise.resolve(undefined));
    render(<TypedButton />);
    await userEvent.click(button());
    expect(calls("toggle_typed_window")).toHaveLength(1);
  });
});
