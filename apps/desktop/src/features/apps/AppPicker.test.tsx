import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { App } from "../../ipc/types";
import { AppPicker } from "./AppPicker";

const app = (id: string): App => ({
  id,
  displayName: id,
  isBrowser: false,
});

describe("AppPicker", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("is one stop in the tab order, the arrows ticking an application", async () => {
    const onLaunch = vi.fn();
    const apps = [app("one"), app("two")];
    render(
      <AppPicker
        title="Which app?"
        apps={apps}
        value={null}
        emptyText=""
        onLaunch={onLaunch}
        onCancel={() => {}}
      />,
    );
    const radios = screen.getAllByRole("radio");
    expect(radios.map((r) => r.tabIndex)).toEqual(radios.map((_, i) => (i === 0 ? 0 : -1)));
    radios[0]!.focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(radios[1]);
    expect(radios[1]!.getAttribute("aria-checked")).toBe("true");
    await userEvent.click(screen.getByRole("button", { name: "Start" }));
    expect(onLaunch).toHaveBeenCalledWith(apps[1]!.id);
  });
});
