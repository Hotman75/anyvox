import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { Segmented } from "./Segmented";

type Choice = "a" | "b" | "c" | "d";

function Harness({ role = "radiogroup" }: { role?: "radiogroup" | "tablist" }) {
  const [value, setValue] = useState<Choice>("a");
  return (
    <Segmented<Choice>
      role={role}
      label="Choice"
      value={value}
      onChange={setValue}
      options={[
        { value: "a", label: "A" },
        { value: "b", label: "B" },
        { value: "c", label: "C", soon: true },
        { value: "d", label: "D" },
      ]}
    />
  );
}

const checked = () => screen.getByRole("radio", { checked: true }).textContent;

describe("Segmented", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("moves with the arrows, Home and End, skipping options not ready", async () => {
    render(<Harness />);
    await userEvent.tab();
    expect(document.activeElement?.textContent).toBe("A");
    await userEvent.keyboard("{ArrowRight}");
    expect(checked()).toBe("B");
    await userEvent.keyboard("{ArrowRight}");
    expect(checked()).toBe("D");
    expect(document.activeElement?.textContent).toBe("D");
    await userEvent.keyboard("{ArrowRight}");
    expect(checked()).toBe("A");
    await userEvent.keyboard("{ArrowLeft}");
    expect(checked()).toBe("D");
    await userEvent.keyboard("{Home}");
    expect(checked()).toBe("A");
    await userEvent.keyboard("{End}");
    expect(checked()).toBe("D");
  });

  it("only moves the focus between tabs: Enter opens one", async () => {
    render(<Harness role="tablist" />);
    const open = () => screen.getByRole("tab", { selected: true }).textContent;
    await userEvent.tab();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(document.activeElement?.textContent).toBe("D");
    expect(open()).toBe("A");
    await userEvent.keyboard("{Enter}");
    expect(open()).toBe("D");
  });

  it("is a single stop in the tab order", async () => {
    render(<Harness />);
    const tabbable = screen.getAllByRole("radio").filter((b) => b.tabIndex === 0);
    expect(tabbable.map((b) => b.textContent)).toEqual(["A"]);
  });
});
