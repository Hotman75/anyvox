import { setReceivedAs, setTextPanelOpen } from "../../ipc/text";
import type { ReceivedAs, Settings } from "../../ipc/types";

type Current = Pick<Settings, "receivedAs" | "textPanelOpen">;

/**
 * Shows or hides the panel. Shown, it has something to say: the others'
 * text comes with their voice. Hidden, the voice comes back: with text
 * alone, nothing of the others would be left.
 */
export async function toggleTextPanel({ receivedAs, textPanelOpen }: Current): Promise<void> {
  const open = !textPanelOpen;
  if (receivedAs === (open ? "voice" : "text")) await setReceivedAs("voiceAndText");
  await setTextPanelOpen(open);
}

/** Changes how the others are received; the panel shows whenever text is asked for. */
export async function chooseReceivedAs(received: ReceivedAs, current: Current): Promise<void> {
  // The panel first: with text alone, the voice stops once there is one.
  if (received !== "voice" && !current.textPanelOpen) await setTextPanelOpen(true);
  await setReceivedAs(received);
}
