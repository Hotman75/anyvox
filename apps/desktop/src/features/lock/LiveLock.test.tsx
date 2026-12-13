import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { LiveLock } from "./LiveLock";

describe("LiveLock", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("says to stop to change, and can be pointed to", () => {
    render(<LiveLock id="why" />);
    expect(screen.getByText("Stop to change").id).toBe("why");
  });

  it("speaks French", async () => {
    await i18n.changeLanguage("fr");
    render(<LiveLock />);
    expect(screen.getByText("Arrête pour changer")).toBeTruthy();
  });
});
