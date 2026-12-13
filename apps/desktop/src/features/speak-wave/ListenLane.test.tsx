import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { calls } from "../../test/tauri";
import { ListenLane } from "./ListenLane";

describe("ListenLane", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("shows I listen, from the other language to mine, and asks for levels", () => {
    render(<ListenLane pair={{ mine: "fr", theirs: "en" }} />);
    expect(screen.getByText("I listen")).toBeTruthy();
    expect(screen.getByText("Translation: English to French")).toBeTruthy();
    expect(calls("set_levels_subscribed")).toEqual([{ subscribed: true }]);
  });
});
