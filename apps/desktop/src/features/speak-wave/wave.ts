// "I speak" wave, drawn like the logo's wave packet (see the mock-ups):
// each time the microphone goes above a threshold a packet is sent from the
// left and travels right. Its height is the measured peak, so the wave only
// moves when the user really speaks.

const SHAPE = { width: 28, freq: 2.3, speed: 64, stroke: 2 } as const;
/** Minimum gap between two packets, in seconds (a syllable). */
const PACKET_GAP_S = 0.26;
/** Input peak (0..1) under which the microphone counts as silent. */
const SPEECH_THRESHOLD = 0.04;
const EDGE_FADE_PX = 18;

interface Packet {
  /** Time it was sent, in seconds. */
  t: number;
  amplitude: number;
}

/** Bell envelope times a sine: a crest then a trough. */
export function packet(u: number, freq: number): number {
  return Math.exp(-u * u * 2.2) * -Math.sin(Math.PI * freq * u);
}

function smooth(a: number, b: number, x: number): number {
  const k = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return k * k * (3 - 2 * k);
}

export class SpeakWave {
  private packets: Packet[] = [];
  private lastPacket = -Infinity;
  private ctx: CanvasRenderingContext2D | null = null;
  private w = 1;
  private h = 1;
  private colour = "";
  private rest = "";

  constructor(private readonly canvas: HTMLCanvasElement) {
    this.measure();
  }

  /** Reads size and colours again (resize, theme change). */
  measure(): void {
    const dpr = window.devicePixelRatio || 1;
    const r = this.canvas.getBoundingClientRect();
    this.w = Math.max(1, r.width);
    this.h = Math.max(1, r.height);
    this.canvas.width = Math.round(this.w * dpr);
    this.canvas.height = Math.round(this.h * dpr);
    this.ctx = this.canvas.getContext("2d");
    this.ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
    const style = getComputedStyle(this.canvas);
    this.colour = style.getPropertyValue("--parle").trim();
    this.rest = style.getPropertyValue("--stroke-hi").trim();
  }

  /** Feeds one measured input peak at time `t` (seconds). */
  feed(peak: number, t: number): void {
    if (peak < SPEECH_THRESHOLD || t - this.lastPacket < PACKET_GAP_S) return;
    this.lastPacket = t;
    this.packets.push({ t, amplitude: Math.min(1, peak * 1.6) });
  }

  private signal(x: number, t: number): number {
    let y = 0;
    const reach = SHAPE.width * 2.2;
    for (const p of this.packets) {
      const centre = (t - p.t) * SHAPE.speed;
      if (centre - x > reach || x - centre > reach) continue;
      y += p.amplitude * packet((x - centre) / SHAPE.width, SHAPE.freq);
    }
    return y;
  }

  draw(t: number): void {
    const ctx = this.ctx;
    if (!ctx) return;
    const { w, h } = this;
    // Packets that left the canvas are forgotten.
    const gone = (w + SHAPE.width * 3) / SHAPE.speed;
    this.packets = this.packets.filter((p) => t - p.t < gone);

    const mid = h / 2;
    const amp = h * 0.4;
    ctx.clearRect(0, 0, w, h);
    ctx.strokeStyle = this.rest;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, mid);
    ctx.lineTo(w, mid);
    ctx.stroke();
    if (this.packets.length === 0) return;

    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let x = 0; x <= w; x += 1.5) {
      const v = this.signal(x, t) * smooth(0, EDGE_FADE_PX, x) * smooth(w, w - EDGE_FADE_PX, x);
      const y = mid - Math.max(-1.1, Math.min(1.1, v)) * amp;
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = this.colour;
    ctx.lineWidth = SHAPE.stroke;
    ctx.stroke();
  }
}
