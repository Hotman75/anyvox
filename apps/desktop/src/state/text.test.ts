import { afterEach, describe, expect, it } from "vitest";
import type { TextLine } from "../ipc/types";
import { invokeMock, listenMock } from "../test/tauri";
import { mergeLine, useText } from "./text";

const line = (id: number, translated: string): TextLine => ({
  id,
  direction: "inbound",
  translated,
  spoken: "",
});

/** Connects to a fake bridge; returns what emits on each channel. */
function connect(readLines: () => Promise<TextLine[]>) {
  const handlers = new Map<string, (payload: unknown) => void>();
  listenMock.mockImplementation((channel, handler) => {
    handlers.set(channel, (payload) => handler({ event: channel, id: 0, payload } as never));
    return Promise.resolve(() => {});
  });
  invokeMock.mockImplementation((command) =>
    command === "text_lines" ? readLines() : Promise.resolve(undefined),
  );
  const stop = useText.getState().connect();
  return { emit: (channel: string, payload: unknown) => handlers.get(channel)?.(payload), stop };
}
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const texts = () => useText.getState().lines.map((l) => l.translated);

describe("text of the conversation", () => {
  afterEach(() => useText.setState({ lines: [] }));

  it("grows a line, never shrinks it, and keeps the order", () => {
    let lines = mergeLine([], line(2, "Hello"));
    lines = mergeLine(lines, line(2, "Hello there"));
    lines = mergeLine(lines, line(2, "Hello"));
    lines = mergeLine(lines, line(1, "First"));
    expect(lines.map((l) => l.translated)).toEqual(["First", "Hello there"]);
  });

  it("reads the lines so far, then follows", async () => {
    const { emit, stop } = connect(() => Promise.resolve([line(1, "Before")]));
    await settle();
    emit("engine:text", line(2, "After"));
    expect(texts()).toEqual(["Before", "After"]);
    stop();
    expect(texts()).toEqual([]);
  });

  it("starts afresh with the next translation, even while reading", async () => {
    let answer: (lines: TextLine[]) => void = () => {};
    const { emit } = connect(() => new Promise((resolve) => (answer = resolve)));
    await settle();
    emit("engine:event", { type: "translationEnabledChanged", data: true });
    answer([line(1, "Old call")]);
    await settle();
    expect(texts()).toEqual([]);
  });
});
