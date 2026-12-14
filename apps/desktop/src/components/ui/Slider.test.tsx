import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Slider } from "./Slider";

const setup = (value = 50) => {
  const onCommit = vi.fn();
  const view = render(
    <>
      <span id="lbl">Volume</span>
      <Slider labelledBy="lbl" value={value} valueText={(v) => `${v}%`} onCommit={onCommit} />
    </>,
  );
  return { onCommit, view, input: screen.getByRole("slider", { name: "Volume" }) };
};

describe("Slider", () => {
  it("follows the move and sends the value only when it ends", () => {
    const { onCommit, input } = setup();
    fireEvent.change(input, { target: { value: "70" } });
    expect(onCommit).not.toHaveBeenCalled();
    expect(input.getAttribute("aria-valuetext")).toBe("70%");
    fireEvent.pointerUp(input);
    expect(onCommit).toHaveBeenCalledWith(70);
  });

  it("sends nothing when the value did not change", () => {
    const { onCommit, input } = setup();
    fireEvent.keyUp(input, { key: "Tab" });
    fireEvent.blur(input);
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("hands the share of the track to the CSS, from 0 at the floor to 1 at the top", () => {
    const onCommit = vi.fn();
    const view = render(
      <>
        <span id="lbl">Volume</span>
        <Slider labelledBy="lbl" value={5} min={5} valueText={(v) => `${v}%`} onCommit={onCommit} />
      </>,
    );
    const input = screen.getByRole("slider", { name: "Volume" });
    expect(input.style.getPropertyValue("--ratio")).toBe("0");
    fireEvent.change(input, { target: { value: "100" } });
    expect(input.style.getPropertyValue("--ratio")).toBe("1");
    view.unmount();
  });

  it("takes a new saved value", () => {
    const { view, input } = setup(50);
    view.rerender(
      <>
        <span id="lbl">Volume</span>
        <Slider labelledBy="lbl" value={20} valueText={(v) => `${v}%`} onCommit={() => {}} />
      </>,
    );
    expect((input as HTMLInputElement).value).toBe("20");
  });
});
