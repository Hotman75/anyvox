import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { stopMouseDownOnDragRegions } from "../../test/dragRegion";
import { calls } from "../../test/tauri";
import { LanguagePicker } from "./LanguagePicker";

// jsdom does not scroll: the menu keeps its active line in view.
Element.prototype.scrollIntoView = () => {};

function Page() {
  return (
    <div>
      <header data-tauri-drag-region>title bar</header>
      <LanguagePicker pair={{ mine: "fr", theirs: "en" }} recent={[]} favorites={[]} />
      <p>elsewhere</p>
    </div>
  );
}

describe("LanguagePicker menus", () => {
  let restore: () => void;
  beforeEach(() => {
    void i18n.changeLanguage("en");
    restore = stopMouseDownOnDragRegions();
  });
  afterEach(() => restore());

  const mine = () => screen.getByRole("button", { name: /^My language/ });

  it("closes on a click elsewhere and in the title bar, choosing nothing", async () => {
    render(<Page />);
    await userEvent.click(mine());
    expect(screen.getByRole("listbox")).toBeTruthy();
    await userEvent.click(screen.getByText("elsewhere"));
    expect(screen.queryByRole("listbox")).toBeNull();

    await userEvent.click(mine());
    await userEvent.click(screen.getByText("title bar"));
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(calls("set_languages")).toEqual([]);
  });

  it("closes on Escape, the focus back on its button", async () => {
    render(<Page />);
    await userEvent.click(mine());
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(document.activeElement).toBe(mine());
  });
});
