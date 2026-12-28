/** Texts translated on their own in a row, before they have to be spaced. */
const BURST = 5;
/**
 * Then one every six seconds. With the burst, at most 15 in a minute: what a
 * free key was seen to accept.
 */
const REFILL_MS = 6_000;

/** Spaces the translations that nobody asked for with the Enter key. */
export class Pace {
  private left = BURST;
  private since = Date.now();

  /** How long to wait before the next one, in milliseconds. */
  wait(): number {
    this.refill();
    return this.left >= 1 ? 0 : Math.ceil((1 - this.left) * REFILL_MS);
  }

  /** One was sent. */
  spend(): void {
    this.refill();
    this.left = Math.max(0, this.left - 1);
  }

  private refill(): void {
    const now = Date.now();
    this.left = Math.min(BURST, this.left + Math.max(0, now - this.since) / REFILL_MS);
    this.since = now;
  }
}
