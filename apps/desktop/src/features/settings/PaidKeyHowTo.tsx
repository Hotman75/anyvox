import { KeyGuide, type KeyGuideProps } from "./KeyGuide";

/**
 * Steps to turn on billing for a key's project, in order. Texts live in
 * `apiKey.paidHowTo`; no amount is given there, Google sets them.
 */
const STEPS = ["open", "billing", "account", "payment", "key", "paste"] as const;

const NOTES = [
  "apiKey.paidHowTo.project",
  "apiKey.paidHowTo.prepaid",
  "apiKey.paidHowTo.budget",
  "apiKey.paidHowTo.estimates",
] as const;

/** "How do I get a paid key?": a link that opens the billing guide. */
export function PaidKeyHowTo({ onOpenKeyPage }: KeyGuideProps) {
  return (
    <KeyGuide prefix="apiKey.paidHowTo" steps={STEPS} notes={NOTES} onOpenKeyPage={onOpenKeyPage} />
  );
}
