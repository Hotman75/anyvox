import { useTranslation } from "react-i18next";

interface ConsentNoticeProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/** Telling the people in the call: accepted once, remembered afterwards. */
export function ConsentNotice({ checked, onChange }: ConsentNoticeProps) {
  const { t } = useTranslation();
  return (
    <div className="accord">
      <h3>{t("onboarding.consent.title")}</h3>
      <label className="chk">
        <input
          type="checkbox"
          checked={checked}
          onChange={(e) => onChange(e.currentTarget.checked)}
        />
        <span>{t("onboarding.consent.accept")}</span>
      </label>
    </div>
  );
}
