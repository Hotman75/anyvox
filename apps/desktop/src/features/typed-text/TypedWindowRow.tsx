import { useTranslation } from "react-i18next";
import { Switch } from "../../components/ui/Switch";
import { toggleTypedWindow } from "../../ipc/window";
import { Row } from "../settings/Row";
import { useTypedOpen } from "./useTypedOpen";

/** Settings row: the floating typed translation, open or not. */
export function TypedWindowRow({ run }: { run: (change: Promise<void>) => void }) {
  const { t } = useTranslation();
  const open = useTypedOpen();
  return (
    <Row id="a-typed" title={t("typed.window")} hint={t("typed.windowHint")}>
      <Switch labelledBy="a-typed" checked={open} onChange={() => run(toggleTypedWindow())} />
    </Row>
  );
}
