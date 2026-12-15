import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "../../i18n";
import type { LanguageOption } from "../../lib/languages";
import { LanguageMenu } from "./LanguageMenu";

// jsdom does not scroll: the menu keeps its active line in view.
Element.prototype.scrollIntoView = () => {};

const opt = (code: string, name: string): LanguageOption => ({
  code,
  badge: code.toUpperCase(),
  name,
  region: null,
});
const OPTIONS = [opt("de", "German"), opt("en", "English"), opt("fr", "French"), opt("ja", "Japanese")];

function menu(props: { favorites?: string[]; recent?: string[]; toggle?: (code: string) => void; selected?: string }) {
  const onChoose = vi.fn();
  const onClose = vi.fn();
  render(
    <LanguageMenu
      id="m"
      label="My language"
      options={OPTIONS}
      recent={props.recent ?? []}
      favorites={props.favorites}
      onToggleFavorite={props.toggle}
      selected={props.selected ?? null}
      onChoose={onChoose}
      onClose={onClose}
    />,
  );
  return { onChoose, onClose };
}

const group = (name: string) => screen.getByRole("group", { name });
/** The star of a line: for the mouse only, hidden from screen readers. */
const starOf = (option: HTMLElement) => option.querySelector<HTMLButtonElement>("button.star")!;
const line = (name: RegExp | string) => screen.getAllByRole("option", { name })[0]!;
const names = (el: HTMLElement) =>
  within(el)
    .getAllByRole("option")
    .map((o) => o.textContent?.replace(/^[A-Z]{2}/, ""));

describe("LanguageMenu", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("opens on the chosen language, and on the first match when searching", async () => {
    const { onChoose } = menu({ selected: "fr" });
    const input = screen.getByRole("combobox");
    const active = () =>
      document.getElementById(input.getAttribute("aria-activedescendant")!)?.textContent;
    expect(active()).toContain("French");
    await userEvent.type(input, "an");
    expect(active()).toContain("German");
    await userEvent.clear(input);
    expect(active()).toContain("French");
    await userEvent.keyboard("{ArrowDown}{Enter}");
    expect(onChoose).toHaveBeenCalledWith("ja");
  });
});

describe("LanguageMenu favorites", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("lists the favorites first, then the recent ones that are not favorites", () => {
    menu({ favorites: ["ja"], recent: ["ja", "fr"], toggle: () => {} });
    const groups = screen.getAllByRole("group").map((g) => g.getAttribute("aria-labelledby"));
    expect(groups).toEqual(["m-favorites", "m-recent", "m-all"]);
    expect(names(group("Favorites"))).toEqual(["Japanese"]);
    expect(names(group("Recent"))).toEqual(["French"]);
  });

  it("shows no favorites group without favorites", () => {
    menu({ recent: ["fr"], toggle: () => {} });
    expect(screen.queryByRole("group", { name: "Favorites" })).toBeNull();
  });

  it("stars a language without choosing it nor closing", async () => {
    const toggle = vi.fn();
    const { onChoose, onClose } = menu({ favorites: ["ja"], toggle });
    const french = line(/French/);
    expect(starOf(french).classList.contains("on")).toBe(false);
    const japanese = within(group("Favorites")).getByRole("option", { name: "Japanese, favorite" });
    expect(starOf(japanese).classList.contains("on")).toBe(true);
    await userEvent.click(starOf(french));
    expect(toggle).toHaveBeenCalledWith("fr");
    expect(onChoose).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("keeps the star while searching", async () => {
    menu({ toggle: () => {} });
    await userEvent.type(screen.getByRole("combobox"), "fren");
    expect(starOf(line(/French/))).toBeTruthy();
  });

  it("stars the active line with * from the search field", async () => {
    const toggle = vi.fn();
    const { onChoose } = menu({ toggle });
    await userEvent.type(screen.getByRole("combobox"), "jap");
    await userEvent.keyboard("*");
    expect(toggle).toHaveBeenCalledWith("ja");
    expect((screen.getByRole("combobox") as HTMLInputElement).value).toBe("jap");
    expect(onChoose).not.toHaveBeenCalled();
  });

  it.each([
    { where: "recent", recent: ["en", "fr"] },
    { where: "all", recent: [] },
  ])("stays on the language starred with * ($where group)", async ({ recent }) => {
    const onChoose = vi.fn();
    function Starring() {
      const [favorites, setFavorites] = useState<string[]>([]);
      return (
        <LanguageMenu
          id="m"
          label="My language"
          options={OPTIONS}
          recent={recent}
          favorites={favorites}
          onToggleFavorite={(c) =>
            setFavorites((f) => (f.includes(c) ? f.filter((x) => x !== c) : [...f, c]))
          }
          selected="fr"
          onChoose={onChoose}
          onClose={() => {}}
        />
      );
    }
    render(<Starring />);
    await userEvent.keyboard("*");
    expect(names(group("Favorites"))).toEqual(["French"]);
    await userEvent.keyboard("{Enter}");
    expect(onChoose).toHaveBeenLastCalledWith("fr");
    await userEvent.keyboard("*");
    expect(screen.queryByRole("group", { name: "Favorites" })).toBeNull();
    await userEvent.keyboard("{Enter}");
    expect(onChoose).toHaveBeenLastCalledWith("fr");
  });

  it("has no star when favorites cannot change", () => {
    menu({ favorites: ["fr"] });
    expect(document.querySelector("button.star")).toBeNull();
    expect(screen.queryByText(/add to or remove from favorites/)).toBeNull();
    expect(names(group("Favorites"))).toEqual(["French"]);
  });

  it("tells a favorite in the line's name, the star staying out of reach", () => {
    menu({ favorites: ["ja"], toggle: () => {} });
    expect(screen.getAllByRole("option", { name: "Japanese, favorite" })).toHaveLength(2);
    expect(screen.queryByRole("button")).toBeNull();
    const star = starOf(line(/French/));
    expect(star.getAttribute("aria-hidden")).toBe("true");
    expect(star.tabIndex).toBe(-1);
  });

  it("shows how to star once the arrows are used, and always says it", async () => {
    menu({ toggle: () => {} });
    const hint = screen.getByText("* key: add to or remove from favorites");
    expect(hint.className).toBe("sr-only-text");
    await userEvent.keyboard("{ArrowDown}");
    expect(hint.className).toBe("menu-hint");
    expect(screen.getByRole("combobox").getAttribute("aria-describedby")).toBe(hint.id);
  });
});
