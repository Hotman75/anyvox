import { KeyGuide, type KeyGuideProps } from "./KeyGuide";

/** Steps of Google's key page, in order. Texts live in `apiKey.howTo`. */
const STEPS = ["open", "signIn", "terms", "create", "copy", "paste"] as const;

const NOTES = ["apiKey.howTo.free", "apiKey.howTo.secret", "apiKey.howTo.existingCloud"] as const;

/** "How do I get one?": a link that opens a detailed, step-by-step guide. */
export function KeyHowTo({ onOpenKeyPage }: KeyGuideProps) {
  return <KeyGuide prefix="apiKey.howTo" steps={STEPS} notes={NOTES} onOpenKeyPage={onOpenKeyPage} />;
}
