import { setReceivedAs, setSubtitlesShown, setTextPanelOpen } from "../../ipc/text";
import type { ReceivedAs, Settings, Snapshot } from "../../ipc/types";

type Current = Pick<Settings, "receivedAs" | "textPanelOpen" | "subtitlesShown">;

/** The subtitle band is on screen: asked for, and there is text to show in it. */
export const bandActive = ({
  receivedAs,
  subtitlesShown,
}: Pick<Settings, "receivedAs" | "subtitlesShown">) => subtitlesShown && receivedAs !== "voice";

/**
 * Shows or hides the panel. Shown, it has something to say: the others'
 * text comes with their voice. Hidden, the voice comes back unless the
 * subtitle band shows: with text alone, nothing of the others would be left.
 */
export async function toggleTextPanel(current: Current): Promise<void> {
  const { receivedAs, textPanelOpen } = current;
  const open = !textPanelOpen;
  const change = open ? receivedAs === "voice" : receivedAs === "text" && !bandActive(current);
  if (change) await setReceivedAs("voiceAndText");
  await setTextPanelOpen(open);
}

/** Shows or hides the subtitle band, on the same terms as the panel. */
export async function toggleSubtitles(current: Current): Promise<void> {
  const { receivedAs, textPanelOpen } = current;
  const shown = !bandActive(current);
  const change = shown ? receivedAs === "voice" : receivedAs === "text" && !textPanelOpen;
  if (change) await setReceivedAs("voiceAndText");
  await setSubtitlesShown(shown);
}

/**
 * Changes how the others are received. When text is asked for with nowhere
 * to read it, the panel opens.
 */
export async function chooseReceivedAs(received: ReceivedAs, current: Current): Promise<void> {
  const nowhere = !current.textPanelOpen && !current.subtitlesShown;
  // The panel first: with text alone, the voice stops once there is one.
  if (received !== "voice" && nowhere) await setTextPanelOpen(true);
  await setReceivedAs(received);
}

/** Whether the current mode translates someone else than the user. */
export const othersTranslated = ({ mode, assembly, settings }: Snapshot) =>
  assembly.listen !== null && !(mode === "call" && settings.callScope === "mine");

/** Silences the others' translated voice, leaving their text, or brings it back. */
export const toggleVoice = (current: Current): Promise<void> =>
  chooseReceivedAs(current.receivedAs === "text" ? "voiceAndText" : "text", current);
