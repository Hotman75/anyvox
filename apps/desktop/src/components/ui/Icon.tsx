import { ICONS, type IconName } from "./icons";

interface IconProps {
  name: IconName;
  className?: string;
}

/** Decorative icon; the surrounding control carries the accessible name. */
export function Icon({ name, className }: IconProps) {
  return (
    <svg
      className={className ? `i ${className}` : "i"}
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
      dangerouslySetInnerHTML={{ __html: ICONS[name] }}
    />
  );
}
