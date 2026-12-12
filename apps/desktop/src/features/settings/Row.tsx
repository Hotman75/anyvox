import type { ReactNode } from "react";

interface RowProps {
  /** Id of the title, to label the control. */
  id?: string;
  title: ReactNode;
  hint?: ReactNode;
  icon?: ReactNode;
  children?: ReactNode;
}

/** One line of a settings group: title, hint, then the control. */
export function Row({ id, title, hint, icon, children }: RowProps) {
  return (
    <div className="ligne">
      {icon}
      <span className="tx">
        <b id={id}>{title}</b>
        {hint && <small>{hint}</small>}
      </span>
      {children}
    </div>
  );
}
