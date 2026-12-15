import { useEffect, useState } from "react";
import { Icon } from "../../components/ui/Icon";
import { getAppIcon } from "../../ipc/appIcon";
import type { App } from "../../ipc/types";

/**
 * Icon of an application, as Windows shows it; until it is read, or when
 * the application has none, a globe (web browser) or a speaker.
 */
export function AppIcon({ app }: { app: App }) {
  const [image, setImage] = useState<string | null>(null);

  useEffect(() => {
    let gone = false;
    const read = async () => {
      const icon = await getAppIcon(app.id);
      if (!gone) setImage(icon ?? null);
    };
    // Without its icon the application is still named: nothing to report.
    read().catch(() => {});
    return () => {
      gone = true;
    };
  }, [app.id]);

  if (image) return <img className="ico own" src={image} alt="" />;
  return (
    <span className={app.isBrowser ? "ico web" : "ico"} aria-hidden="true">
      <Icon name={app.isBrowser ? "globe" : "speaker"} />
    </span>
  );
}
