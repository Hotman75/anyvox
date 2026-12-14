import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useRef, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { stopMouseDownOnDragRegions } from "../../test/dragRegion";
import { type DismissReason, useDismiss } from "./useDismiss";

function Probe({
  onDismiss,
  windowBlur,
  handlesEscape = false,
}: {
  onDismiss: (reason: DismissReason) => void;
  windowBlur?: boolean;
  handlesEscape?: boolean;
}) {
  const [open, setOpen] = useState(true);
  const root = useRef<HTMLDivElement>(null);
  useDismiss(
    open,
    (target) => root.current?.contains(target) ?? false,
    (reason) => {
      onDismiss(reason);
      setOpen(false);
    },
    { windowBlur },
  );
  return (
    <div>
      <div ref={root}>
        <button type="button" onClick={() => setOpen(true)}>
          inside
        </button>
        {open && (
          <input
            aria-label="list"
            onKeyDown={(e) => {
              if (handlesEscape && e.key === "Escape") e.preventDefault();
            }}
          />
        )}
      </div>
      <p>elsewhere</p>
      <header data-tauri-drag-region>title</header>
    </div>
  );
}

describe("useDismiss", () => {
  let restore: () => void;
  beforeEach(() => {
    restore = stopMouseDownOnDragRegions();
  });
  afterEach(() => restore());

  it("closes on a press outside, not inside", async () => {
    const onDismiss = vi.fn();
    render(<Probe onDismiss={onDismiss} />);
    await userEvent.click(screen.getByRole("button", { name: "inside" }));
    expect(onDismiss).not.toHaveBeenCalled();
    await userEvent.click(screen.getByText("elsewhere"));
    expect(onDismiss).toHaveBeenCalledWith("outside");
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("closes on a press in a drag region, whose mousedown never reaches the page", async () => {
    const onDismiss = vi.fn();
    render(<Probe onDismiss={onDismiss} />);
    await userEvent.click(screen.getByText("title"));
    expect(onDismiss).toHaveBeenCalledWith("outside");
  });

  it("closes on a press stopped by the page before the document", () => {
    const onDismiss = vi.fn();
    render(<Probe onDismiss={onDismiss} />);
    const elsewhere = screen.getByText("elsewhere");
    elsewhere.addEventListener("pointerdown", (e) => e.stopPropagation());
    fireEvent.pointerDown(elsewhere);
    expect(onDismiss).toHaveBeenCalledWith("outside");
  });

  it("closes on Escape, once only when the list handles it", async () => {
    const onDismiss = vi.fn();
    const { unmount } = render(<Probe onDismiss={onDismiss} />);
    await userEvent.click(screen.getByText("elsewhere"));
    onDismiss.mockClear();
    unmount();

    render(<Probe onDismiss={onDismiss} />);
    act(() => void fireEvent.keyDown(document.body, { key: "Escape" }));
    expect(onDismiss).toHaveBeenCalledWith("escape");

    onDismiss.mockClear();
    render(<Probe onDismiss={onDismiss} handlesEscape />);
    fireEvent.keyDown(screen.getAllByRole("textbox").at(-1)!, { key: "Escape" });
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("closes on leaving the window only when asked", () => {
    const onDismiss = vi.fn();
    const { unmount } = render(<Probe onDismiss={onDismiss} />);
    act(() => void window.dispatchEvent(new Event("blur")));
    expect(onDismiss).not.toHaveBeenCalled();
    unmount();

    render(<Probe onDismiss={onDismiss} windowBlur />);
    act(() => void window.dispatchEvent(new Event("blur")));
    expect(onDismiss).toHaveBeenCalledWith("windowBlur");
  });

  it("stops listening once closed", async () => {
    const onDismiss = vi.fn();
    render(<Probe onDismiss={onDismiss} />);
    await userEvent.click(screen.getByText("elsewhere"));
    await userEvent.click(screen.getByText("elsewhere"));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});
