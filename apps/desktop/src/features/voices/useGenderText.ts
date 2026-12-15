import { useTranslation } from "react-i18next";
import { namedGender } from "../../lib/voices";

/** Gender in words, or as the service says it without one. */
export function useGenderText(): (gender: string) => string {
  const { t } = useTranslation();
  return (gender) => {
    const named = namedGender(gender);
    return named ? t(`voices.gender.${named}`) : gender;
  };
}
