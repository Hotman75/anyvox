import { type ReactNode, useId } from "react";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import "./panel.css";

interface PanelProps {
  title: string;
  icon: IconName;
  children: ReactNode;
  className?: string;
}

/** Titled section of the main window ("My voice", "The other person"…). */
export function Panel({ title, icon, children, className }: PanelProps) {
  const titleId = useId();
  return (
    <section className={className ? `panel ${className}` : "panel"} aria-labelledby={titleId}>
      <h2 className="panel-t" id={titleId}>
        <Icon name={icon} />
        {title}
      </h2>
      <div className="panel-b">{children}</div>
    </section>
  );
}
