import { useTranslation } from "react-i18next";
import { Icon } from "../../components/ui/Icon";
import { Row } from "./Row";

/** Tells that the free tier is in use and that nothing is billed. */
export function FreeTierCard() {
  const { t } = useTranslation();
  return (
    <div className="group first">
      <Row
        title={t("usage.free.title")}
        hint={t("usage.free.text")}
        icon={
          <span className="ico">
            <Icon name="shield" />
          </span>
        }
      >
        <span className="badge ok">{t("usage.free.badge")}</span>
      </Row>
    </div>
  );
}
