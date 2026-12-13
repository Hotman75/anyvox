import type { ReactNode } from "react";

interface RowProps {
  /** Id of the title, to label the control. */
  id?: string;
  title: ReactNode;
  hint?: ReactNode;
  /** Id of the hint, to describe the control. */
  hintId?: string;
  icon?: ReactNode;
  children?: ReactNode;
}

/** One line of a settings group: title, hint, then the control. */
export function Row({ id, title, hint, hintId, icon, children }: RowProps) {
  return (
    <div className="ligne">
      {icon}
      <span className="tx">
        <b id={id}>{title}</b>
        {hint && <small id={hintId}>{hint}</small>}
      </span>
      {children}
    </div>
  );
}
