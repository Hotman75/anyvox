import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { stopMouseDownOnDragRegions } from "../../test/dragRegion";
import { Select } from "./Select";

const OPTIONS = [
  { value: "a", label: "Speakers" },
  { value: "b", label: "Headphones" },
];

function Page({ onChange = () => {} }: { onChange?: (v: string) => void }) {
  return (
    <div>
      <header data-tauri-drag-region>title bar</header>
      <span id="device">Output</span>
      <Select options={OPTIONS} value="a" onChange={onChange} labelledBy="device" />
      <p>elsewhere</p>
    </div>
  );
}

describe("Select", () => {
  let restore: () => void;
  beforeEach(() => {
    restore = stopMouseDownOnDragRegions();
  });
  afterEach(() => restore());

  const button = () => screen.getByRole("button", { name: "Output Speakers" });

  it("closes on a click elsewhere in the window", async () => {
    render(<Page />);
    await userEvent.click(button());
    expect(screen.getByRole("listbox")).toBeTruthy();
    await userEvent.click(screen.getByText("elsewhere"));
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("closes on a click in the title bar, which moves no focus", async () => {
    render(<Page />);
    await userEvent.click(button());
    await userEvent.click(screen.getByText("title bar"));
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("closes on Escape, the focus back on its button", async () => {
    render(<Page />);
    await userEvent.click(button());
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(document.activeElement).toBe(button());
  });

  it("keeps choosing with the mouse", async () => {
    const onChange = vi.fn();
    render(<Page onChange={onChange} />);
    await userEvent.click(button());
    await userEvent.click(screen.getByRole("option", { name: "Headphones" }));
    expect(onChange).toHaveBeenCalledWith("b");
    expect(screen.queryByRole("listbox")).toBeNull();
  });
});
