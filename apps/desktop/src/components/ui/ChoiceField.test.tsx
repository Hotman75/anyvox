import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { ChoiceField } from "./ChoiceField";

type Scope = "both" | "mine" | "other";

function Harness({ disabled = false, reason }: { disabled?: boolean; reason?: string }) {
  const [value, setValue] = useState<Scope>("both");
  return (
    <ChoiceField<Scope>
      label="Who is translated?"
      hint="A hint"
      value={value}
      onChange={setValue}
      disabled={disabled}
      disabledReason={reason}
      options={[
        { value: "both", label: "Both" },
        { value: "mine", label: "My voice" },
        { value: "other", label: "The other" },
      ]}
    />
  );
}

describe("ChoiceField", () => {
  beforeEach(() => void i18n.changeLanguage("en"));

  it("is a named radio group moved by the arrows", async () => {
    render(<Harness />);
    expect(screen.getByRole("radiogroup", { name: "Who is translated?" })).toBeTruthy();
    await userEvent.tab();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { checked: true }).textContent).toBe("My voice");
    await userEvent.click(screen.getByRole("radio", { name: "The other" }));
    expect(screen.getByRole("radio", { checked: true }).textContent).toBe("The other");
  });

  it("describes the group by its hint", () => {
    render(<Harness />);
    const group = screen.getByRole("radiogroup");
    expect(group.getAttribute("aria-describedby")).toBe(screen.getByText("A hint").id);
  });

  it("turns off with its reason, which replaces the hint", async () => {
    render(<Harness disabled reason="Stop to change" />);
    const radios = screen.getAllByRole("radio") as HTMLButtonElement[];
    expect(radios.every((r) => r.disabled)).toBe(true);
    expect(screen.queryByText("A hint")).toBeNull();
    const group = screen.getByRole("radiogroup");
    expect(group.getAttribute("aria-describedby")).toBe(screen.getByText("Stop to change").id);
    await userEvent.click(radios[1]!);
    expect(screen.getByRole("radio", { checked: true }).textContent).toBe("Both");
  });

  it("sizes the segments to the number of options", () => {
    const { container } = render(<Harness />);
    expect((container.firstChild as HTMLElement).style.getPropertyValue("--choices")).toBe("3");
  });
});
